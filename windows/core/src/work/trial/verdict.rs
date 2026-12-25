//! 돌려 본 AI 의 글을 판정으로 읽는다(server/verify.py 의 parse·assess·settle·tail).
use crate::result::lines;
use crate::util::*;
use crate::work::{handoff, review};

/// 검토가 남는 것을 쉬운 말로 적지 않았을 때
pub const LEFT: &str = "확인해 보니 아직 맞지 않는 곳이 있어요.";
const GO_ON: &str = "마저 고치기 | 확인에서 맞지 않다고 한 곳을 마저 고치고, 같은 잘못이 더 없는지 전체를 다시 확인해 주세요.";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Found {
    Pass,
    Bad,
    Unsure,
}

impl Found {
    fn word(self) -> &'static str {
        match self {
            Found::Pass => "통과",
            Found::Bad => "안 됨",
            Found::Unsure => "확인 못 함",
        }
    }
}

/// 기준 하나를 본 것.
pub struct Check {
    pub found: Found,
    pub what: String,
    pub how: String,
}

#[derive(Default)]
pub struct Verdict {
    /// 통과인가. 확인하지 못한 것이 남았으면 None
    pub ok: Option<bool>,
    /// 고칠 것. 고치는 AI 에게 하는 말이라 사람에게 보이지 않는다
    pub notes: String,
    /// 그대로 두면 사용자에게 무엇이 어떻게 되는지
    left: String,
    pub checks: Vec<Check>,
    /// 기준은 모두 넘었는데 그 밖에서 짚은 것
    more: String,
}

/// wanted 는 시작 전에 정한 통과 기준. 말로는 통과라 해도 근거가 비었거나 빠진 기준이 있으면 통과로 치지 않는다.
pub fn read(text: &str, wanted: &[String]) -> Verdict {
    let (ok, notes) = review::verdict(text);
    let left = lines::all(text, r"남는\s*것").pop().unwrap_or_default();
    let mut v = Verdict { ok, notes, left, ..Verdict::default() };
    v.checks = lines::all(text, "확인").iter().map(|l| check(l)).collect();
    for w in wanted {
        if !v.checks.iter().any(|c| same(&c.what, w)) {
            v.checks.push(Check { found: Found::Unsure, what: w.clone(), how: "확인한 결과가 적히지 않았어요".into() });
        }
    }
    let bad: Vec<String> = v.of(Found::Bad).map(|c| format!("- {}: {}", c.what, c.how)).collect();
    let all = !v.checks.is_empty() && v.checks.iter().all(|c| c.found == Found::Pass);
    if !bad.is_empty() {
        v.ok = Some(false);
        if v.notes.is_empty() {
            v.notes = bad.join("\n");
        }
    } else if all && v.ok == Some(false) {
        // 기준 밖에서 짚은 것으로는 돌려보내지 않는다. 알려만 준다
        (v.ok, v.more) = (Some(true), std::mem::take(&mut v.notes));
    } else if !all && !v.checks.is_empty() && v.ok == Some(true) {
        v.ok = None;
    }
    v
}

fn check(line: &str) -> Check {
    let mut parts = line.splitn(3, '|').map(one_line);
    let mut next = || parts.next().unwrap_or_default();
    let (said, what, how) = (next(), next(), next());
    let found = [Found::Pass, Found::Bad].into_iter().find(|f| f.word() == said).unwrap_or(Found::Unsure);
    if found == Found::Pass && (how.is_empty() || how == "-" || handoff::nothing(&how)) {
        return Check { found: Found::Unsure, what, how: "확인한 근거가 비어 있어요".into() };
    }
    Check { found, what, how }
}

/// 문장 부호와 빈칸만 다르게 옮긴 것은 같은 기준이다.
fn same(a: &str, b: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    bare(a) == bare(b)
}

impl Verdict {
    /// 기준마다의 판정을 모은 것.
    pub fn of_checks(checks: Vec<Check>) -> Verdict {
        let mut v = Verdict { checks, ..Verdict::default() };
        v.notes = v.of(Found::Bad).map(|c| format!("{}: {}", c.what, c.how)).collect::<Vec<_>>().join("\n");
        let all = v.checks.iter().all(|c| c.found == Found::Pass);
        v.ok = if v.notes.is_empty() { all.then_some(true) } else { Some(false) };
        v
    }

    fn of(&self, found: Found) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(move |c| c.found == found)
    }

    /// "통과 (기준 3개 중 통과 2, 확인 못 함 1)"
    pub fn line(&self) -> String {
        let word = match self.ok {
            Some(true) => "통과",
            Some(false) => "고칠 것이 남았어요",
            None => "모두 확인하지는 못했어요",
        };
        if self.checks.is_empty() {
            return word.into();
        }
        let of = |f: Found| Some(self.of(f).count()).filter(|n| *n > 0).map(|n| format!(", {} {n}", f.word())).unwrap_or_default();
        format!("{word} (기준 {}개 중 통과 {}{}{})", self.checks.len(), self.of(Found::Pass).count(), of(Found::Bad), of(Found::Unsure))
    }

    /// 기준마다의 판정을 적은 줄들.
    pub fn rows(&self, who: &str, fixed: bool) -> String {
        let mut out = format!("\n검토: {who} 직접 돌려 봄 · {}{}", self.line(), if fixed { " · 고친 뒤 다시 돌려 봄" } else { "" });
        for c in &self.checks {
            out += &format!("\n검토 확인: {} · {} ({})", c.found.word(), c.what, c.how);
        }
        out
    }

    /// 결과 글 끝에 붙일 줄들.
    pub fn tail(&self, who: &str, fixed: bool) -> String {
        let mut out = self.rows(who, fixed);
        let first = |s: &str| head(s.lines().next().unwrap_or("").trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | ' ')), 120);
        if !self.more.is_empty() {
            out += &format!("\n더 알아둘 것: 검토가 기준 밖에서 짚은 것이 있어요 - {}", first(&self.more));
        }
        if self.ok == Some(false) {
            let left = match (self.left.as_str(), fixed) {
                ("", false) => LEFT.into(),
                ("", true) => format!("{LEFT} 고쳐 봤지만 다 바로잡지 못했어요."),
                (left, _) => left.to_string(),
            };
            out += &format!("\n못 한 것: {left}\n다음: {GO_ON}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str, wanted: &[&str]) -> (Option<bool>, String) {
        let v = read(text, &wanted.iter().map(|w| w.to_string()).collect::<Vec<_>>());
        (v.ok, v.line())
    }

    #[test]
    fn a_pass_needs_every_agreed_point_with_what_was_seen() {
        let good = "확인: 통과 | 단추가 보인다. | 화면을 찍어 봤어요\n**확인: 통과 | 두 번 눌러도 하나만 생긴다 | 시험 3개 통과**\n판정: 통과";
        assert_eq!(seen(good, &["단추가 보인다", "두 번 눌러도 하나만 생긴다"]), (Some(true), "통과 (기준 2개 중 통과 2)".into()));
        assert_eq!(seen(good, &["단추가 보인다", "소리가 난다"]).0, None, "빠진 기준");
        assert_eq!(seen("확인: 통과 | 단추가 보인다 | 없음\n판정: 통과", &[]).0, None, "빈 근거");
        assert_eq!(seen("판정: 통과", &[]).0, Some(true));
    }

    #[test]
    fn what_is_left_is_told_in_plain_words() {
        let text = "확인: 안 됨 | 단추가 보인다 | 4절 884번이 틀려요\n판정: 고칠 것 있음\n고칠 것:\n1. 4절 884번을 고친다\n남는 것: 단추가 글에 가려 눌리지 않아요.\n요약: 하나가 안 돼요";
        let v = read(text, &[]);
        assert_eq!(v.notes, "1. 4절 884번을 고친다");
        assert!(v.tail("Claude", true).contains("\n못 한 것: 단추가 글에 가려 눌리지 않아요.\n"));
    }

    #[test]
    fn what_failed_is_sent_back_and_taste_is_only_told() {
        let v = read("확인: 안 됨 | 단추가 보인다 | 글에 가려요\n판정: 통과\n고칠 것: 없음", &[]);
        assert_eq!((v.ok, v.notes.as_str()), (Some(false), "- 단추가 보인다: 글에 가려요"));
        assert!(v.tail("Claude", false).contains("\n못 한 것: 확인해 보니 아직 맞지 않는 곳이 있어요.\n다음: 마저 고치기 | "));
        assert!(v.tail("Claude", true).contains("\n못 한 것: 확인해 보니 아직 맞지 않는 곳이 있어요. 고쳐 봤지만 다 바로잡지 못했어요.\n"));
        let v = read("확인: 통과 | 단추가 보인다 | 찍어 봤어요\n판정: 고칠 것 있음\n고칠 것:\n1. 색이 조금 옅어요", &[]);
        assert_eq!((v.ok, v.notes.as_str()), (Some(true), ""));
        assert!(v.tail("Claude", true).ends_with("더 알아둘 것: 검토가 기준 밖에서 짚은 것이 있어요 - 색이 조금 옅어요"));
    }
}

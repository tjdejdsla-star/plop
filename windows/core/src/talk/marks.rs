//! 대화 AI 가 답 끝에 적는 표시 줄(server/worker.py): `[일로 넘김] …` 같은 줄을 알아보고, 화면에 보일 글과 가른다.
use fancy_regex::Regex;
use std::sync::LazyLock;

pub const TASK: &str = "[일로 넘김]";
pub const FEEDBACK: &str = "[플롭 피드백]";
pub const KEEP: &str = "[적어 두기]";
pub const WHEN: &str = "[예약]";
/// 기다리는 질문에 대한 판단(answered.rs)
pub const ANSWER: &str = "[답]";
/// 답 아래에 띄울 파일과 사진(shown.rs)
const SHOW: &str = "[보여주기]";
const MARKS: [&str; 5] = [TASK, FEEDBACK, KEEP, WHEN, ANSWER];
/// 기억해 둘 것(memory). 뒤에 번호나 "프로젝트"가 붙기도 한다: `[기억 3] …`
const REMEMBER: &str = "[기억";
/// 답 끝에 붙어 오지만 화면에는 글로 보이지 않는 줄(기억, 링크 메모, 제안, 보여 주기).
const QUIET: [&str; 5] = ["[기억]", "[기억 ", "[링크메모]", "[적용제안]", SHOW];

static LEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*)(?:[-*+•>]\s+)?(`+|\*\*|__)?\s*").unwrap());
static EMPTY_FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[ \t]*(```|~~~)[\w-]*[ \t]*\n[ \t]*\1[ \t]*$\n?").unwrap());
static ACK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[^\n.!?]{0,20}[.!] ?)?(?:[^\n.!?]{0,160}게요[.!]* ?){1,3}$").unwrap());

/// 답에서 뗀 표시 줄 하나. 표시만 있는 줄은 body 가 빈 글(받은 말 그대로 맡긴다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    pub mark: &'static str,
    pub body: String,
}

/// 줄 전체를 감싼 꾸밈(`…`, **…**, "- ")을 벗긴다. 표시를 말하는 줄("`[일로 넘김]` 줄이 보여요")은 그대로.
/// growing 이면 글자가 늘어나는 중이라 마지막 줄은 표시의 앞부분만 와도 벗긴다.
fn unwrap(text: &str, growing: bool) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    lines.iter().enumerate().map(|(i, l)| unwrap_line(l, growing && i == last).unwrap_or(l.to_string())).collect::<Vec<_>>().join("\n")
}

fn unwrap_line(line: &str, last: bool) -> Option<String> {
    let c = LEAD.captures(line).ok()??;
    let all = c.get(0)?.end();
    let wrap = c.get(2).map(|m| m.as_str()).unwrap_or("");
    let rest = line[all..].trim_end();
    if all == c.get(1)?.end() || !rest.starts_with('[') {
        return None;
    }
    let bold = matches!(wrap, "**" | "__").then(|| MARKS.iter().chain(&QUIET).find(|k| rest.strip_prefix(**k).is_some_and(|r| r.starts_with(wrap)))).flatten();
    let out = if !wrap.is_empty() && rest.ends_with(wrap) && !rest[..rest.len() - wrap.len()].contains(wrap) {
        rest[..rest.len() - wrap.len()].trim_end().to_string()
    } else if let Some(k) = bold {
        format!("{k}{}", &rest[k.len() + wrap.len()..])
    } else if !wrap.is_empty() && !last {
        return None;
    } else {
        rest.to_string()
    };
    let mut all = MARKS.iter().chain(&QUIET);
    let hit = all.any(|k| out.starts_with(k) || (last && k.starts_with(&out)));
    hit.then_some(out)
}

/// (보일 답, 표시 줄들).
pub fn cut(text: &str) -> (String, Vec<Cut>) {
    let (mut keep, mut cuts) = (vec![], vec![]);
    let whole = unwrap(text, false);
    for line in whole.split('\n') {
        let s = line.trim();
        match MARKS.iter().find_map(|m| s.strip_prefix(*m).map(|b| (*m, b))) {
            Some((mark, b)) => cuts.push(Cut { mark, body: b.trim_matches([' ', ':', '·', '-']).to_string() }),
            None if QUIET.iter().any(|q| s.starts_with(q)) => {}
            None => keep.push(line),
        }
    }
    let mut ans = keep.join("\n");
    if !cuts.is_empty() {
        // 넘김 줄만 들어 있던 코드 칸
        ans = EMPTY_FENCE.try_replacen(&ans, 0, "").map(|a| a.into_owned()).unwrap_or(ans);
    }
    (ans.trim().to_string(), cuts)
}

/// 답 아래에 띄워 달라고 적은 줄들의 속.
pub fn shows(text: &str) -> Vec<String> {
    unwrap(text, false).split('\n').filter_map(|l| l.trim().strip_prefix(SHOW)).map(|r| r.trim().to_string()).collect()
}

/// 기억하거나 잊으라고 적은 줄들. 표시까지 그대로 준다.
pub fn remembers(text: &str) -> Vec<String> {
    let of = |l: &str| l.starts_with(REMEMBER) && QUIET.iter().any(|q| l.starts_with(q));
    unwrap(text, false).split('\n').map(str::trim).filter(|l| of(l)).map(String::from).collect()
}

/// 늘어나는 답이 표시 줄로 시작했나.
pub fn starts_with_mark(shown: &str) -> bool {
    let head = unwrap(shown.trim_start(), true);
    MARKS.iter().any(|m| head.starts_with(m))
}

/// 표시가 되다 만 글("[일로")뿐이라 조금 더 봐야 하나.
pub fn maybe_mark(shown: &str) -> bool {
    MARKS.iter().any(|m| m.starts_with(shown))
}

/// 늘어나며 보이는 답에서 표시 줄과, 그 줄이 될 앞부분을 가린다.
pub fn hide(growing: &str) -> String {
    let mut t = unwrap(growing.trim_start(), true);
    while MARKS.iter().any(|m| t.starts_with(m)) {
        t = t.split_once('\n').map(|(_, rest)| rest.trim_start().to_string()).unwrap_or_default();
    }
    let whole = t.len();
    let end = MARKS.iter().chain(&QUIET).filter_map(|m| t.find(&format!("\n{m}"))).min().unwrap_or(whole);
    let mut shown = &t[..end];
    if let Some((head, tail)) = shown.rsplit_once('\n') {
        let tail = tail.trim();
        if !tail.is_empty() && MARKS.iter().chain(&QUIET).any(|m| m.starts_with(tail)) {
            shown = head;
        }
    }
    // 표시 줄을 감싸려고 연 코드 칸도 함께 가린다
    if shown.len() < whole {
        if let Some((head, tail)) = shown.rsplit_once('\n') {
            let fence = tail.trim();
            let open = ["```", "~~~"].iter().find(|f| fence.starts_with(**f));
            if open.is_some_and(|f| shown.matches(f).count() % 2 == 1) {
                shown = head;
            }
        }
    }
    shown.trim_end().to_string()
}

/// 넘긴다고 받아 말하는 말인가("네, 표지를 다시 만들게요."). 부탁이 여럿이면 세 문장까지 이어진다.
pub fn is_ack(ans: &str) -> bool {
    ACK.is_match(ans).unwrap_or(false)
}

/// 여기까지 온 글이 받아 말하는 말이거나 그 앞부분인가.
pub fn acking(shown: &str) -> bool {
    is_ack(shown) || is_ack(&format!("{shown}게요"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_leave_the_answer() {
        let (ans, cuts) = cut("둘째 줄이에요.\n[일로 넘김] 표지 다시 만들기\n- **[적어 두기]** 우유 사기\n`[예약]`\n[기억] 우유를 좋아함");
        assert_eq!(ans, "둘째 줄이에요.");
        let got: Vec<(&str, &str)> = cuts.iter().map(|c| (c.mark, c.body.as_str())).collect();
        assert_eq!(got, [(TASK, "표지 다시 만들기"), (KEEP, "우유 사기"), (WHEN, "")]);
        assert_eq!(cut("`[일로 넘김]` 줄이 보여요").0, "`[일로 넘김]` 줄이 보여요");
        assert_eq!(cut("네.\n```\n[일로 넘김] 표\n```").0, "네.");
    }

    #[test]
    fn a_growing_answer_hides_marks() {
        assert_eq!(hide("답이에요.\n[일로"), "답이에요.");
        assert_eq!(hide("답이에요.\n[일로 넘김] 표"), "답이에요.");
        assert_eq!(hide("[일로 넘김] 표\n이어서 할게요."), "이어서 할게요.");
        assert!(maybe_mark("[일로") && !maybe_mark("일로"));
        assert!(starts_with_mark("`[일로 넘김] 표") && acking("표지를 다시 만들") && !acking("표예요.\n둘째 줄"));
    }
}

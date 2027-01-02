//! 코드(파이썬, 자바스크립트 …) 속의 지우기가 무엇을 지우는지 가린다. 돌리지 않고 글로만 따라가며, 끝까지 모르면 원본을 지우는 것으로 친다.
use super::words::{DEL_CODE, VEIL};
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// 이름에 든 것.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    /// 방금 만든 임시 자리
    Temp,
    /// 적힌 길들
    Paths(Vec<String>),
    Other,
}

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#""([^"\n]*)"|'([^'\n]*)'|`([^`\n]*)`"#));
static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z_]\w*"));
static MADE: LazyLock<Regex> = LazyLock::new(|| re(r#"tempfile|mk[ds]temp|gettempdir|\btmpdir\(|TemporaryDirectory|temporaryDirectory"#));
/// 임시 자리라고 이름 붙인 것
static NAMED: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^te?mp"));

/// 한 줄이 지우는가: 언어의 지우기거나, 셸을 불러 rm 을 돌리는 것.
pub fn rubs(line: &str) -> bool {
    static CALLS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)system|exec|spawn|popen|subprocess|\b(?:run|call|check_call|check_output|sh)\s*\(|\$`"));
    DEL_CODE.is_match(line) || CALLS.is_match(line) && VEIL.is_match(line)
}

pub(super) fn quoted(s: &str) -> impl Iterator<Item = &str> {
    QUOTED.captures_iter(s).filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3))).map(|m| m.as_str())
}

/// 따옴표 밖의 이름들.
fn names(s: &str) -> Vec<String> {
    WORD.find_iter(&QUOTED.replace_all(s, " ")).map(|m| m.as_str().to_string()).collect()
}

/// 오른쪽에 적힌 것이 무엇인가. 아는 자리에 이름을 이어 붙인 것까지 푼다.
fn value(rhs: &str, held: &BTreeMap<String, Held>, temp_at: &impl Fn(&str) -> bool) -> Held {
    const JOINS: &[&str] =
        &["Path", "os", "path", "join", "str", "pathlib", "resolve", "f", "r", "glob", "iterdir", "sorted", "list", "rglob", "URL", "fileURLWithPath"];
    if MADE.is_match(rhs) || quoted(rhs).next().is_some_and(|p| temp_at(&format!("{p}x"))) {
        return Held::Temp;
    }
    let (mut base, mut temp) = (vec![String::new()], false);
    for n in names(rhs) {
        match held.get(&n) {
            Some(Held::Temp) => temp = true,
            Some(Held::Paths(p)) if base == [""] => base = p.clone(),
            None if JOINS.contains(&n.as_str()) => {}
            _ => return Held::Other,
        }
    }
    let parts: Vec<&str> = quoted(rhs).filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| p.contains("..") || p.contains(['{', '$', '%', '\n'])) {
        return Held::Other;
    }
    if temp {
        return if parts.iter().all(|p| !p.starts_with(['/', '~'])) { Held::Temp } else { Held::Other };
    }
    let known: Vec<String> =
        base.iter().map(|b| [&[b.as_str()][..], &parts].concat().iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/")).collect();
    if known.iter().any(String::is_empty) {
        return Held::Other;
    }
    Held::Paths(known)
}

/// 코드가 이름에 담는 것들. 두 번 담으면 둘 다인 것으로 본다.
fn hold(code: &str, temp_at: &impl Fn(&str) -> bool) -> BTreeMap<String, Held> {
    static SET: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:const |let |var |my )?\$?(\w+)\s*(?::\s*[\w.\[\], |]+)?=\s*([^=].*)$"));
    static EACH: LazyLock<Regex> = LazyLock::new(|| re(r"\bfor\s*\(?\s*(?:const |let |var )?(\w+)\s+(?:in|of)\s+(.+?)(?:\)\s*\{?|:)\s*$"));
    static WITH: LazyLock<Regex> = LazyLock::new(|| re(r"\bwith\s+(.+?)\s+as\s+(\w+)"));
    let mut out: BTreeMap<String, Held> = BTreeMap::new();
    for l in code.lines() {
        let one = |r: &Regex, name: usize, val: usize| r.captures(l).map(|c| (c[name].to_string(), c[val].to_string()));
        let Some((name, rhs)) = one(&SET, 1, 2).or_else(|| one(&EACH, 1, 2)).or_else(|| one(&WITH, 2, 1)) else { continue };
        if matches!(rhs.trim().trim_end_matches(';'), "None" | "null" | "\"\"" | "''") {
            continue;
        }
        let now = value(&rhs, &out, temp_at);
        let both = match (out.get(&name), now) {
            (None, now) => now,
            (Some(Held::Temp), Held::Temp) => Held::Temp,
            (Some(Held::Temp), Held::Paths(p)) => Held::Paths(p),
            (Some(Held::Paths(p)), Held::Temp) => Held::Paths(p.clone()),
            (Some(Held::Paths(a)), Held::Paths(b)) => Held::Paths([&a[..], &b].concat()),
            _ => Held::Other,
        };
        out.insert(name, both);
    }
    out
}

/// rmtree(…) 의 첫 인자.
fn target(line: &str) -> Option<&str> {
    static CALL: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:rmtree|remove|unlink|rmdir|removedirs|rmSync|unlinkSync|rmdirSync|rm)\s*\("));
    let rest = &line[CALL.find(line)?.end()..];
    let mut deep = 0;
    let end = rest.char_indices().find(|(_, c)| match c {
        '(' | '[' => {
            deep += 1;
            false
        }
        ')' | ']' if deep > 0 => {
            deep -= 1;
            false
        }
        c => deep == 0 && matches!(c, ')' | ','),
    });
    Some(rest[..end.map_or(rest.len(), |(i, _)| i)].trim()).filter(|t| !t.is_empty())
}

/// 지우는 줄이 모두 지워도 되는 자리만 지우는가. spare 는 적힌 길 하나가 그런 자리인지, temp_at 은 임시 자리 안인지 답한다.
pub fn clears(code: &str, spare: impl Fn(&str) -> bool, temp_at: impl Fn(&str) -> bool) -> bool {
    static SHELL: LazyLock<Regex> = LazyLock::new(|| re(r"\s([~/][^\s]*)"));
    let lines: Vec<&str> = code.lines().filter(|l| rubs(l)).collect();
    if lines.is_empty() {
        return true;
    }
    let held = hold(code, &temp_at);
    let fine = |h: &Held| match h {
        Held::Temp => true,
        Held::Paths(p) => p.iter().all(|p| spare(p)),
        Held::Other => false,
    };
    lines.iter().all(|l| {
        if target(l).map(|t| value(t, &held, &temp_at)).is_some_and(|h| fine(&h)) {
            return true;
        }
        // 길로 적은 글과, 셸에 넘긴 글 속의 길
        let bare = |q: &str| DEL_CODE.is_match(l) && !DEL_CODE.is_match(q) && !q.contains(' ') && q.len() > 1;
        let mut said: Vec<&str> = quoted(l).filter(|q| q.starts_with(['/', '~']) || bare(q)).collect();
        said.extend(quoted(l).flat_map(|q| SHELL.captures_iter(q).filter_map(|c| c.get(1))).map(|m| m.as_str()));
        let used: Vec<Held> = names(l).iter().filter_map(|n| held.get(n).cloned().or_else(|| NAMED.is_match(n).then_some(Held::Temp))).collect();
        if used.is_empty() {
            !said.is_empty() && said.iter().all(|p| spare(p))
        } else {
            // 이름에 이어 붙인 짧은 이름은 그 자리의 속이다
            used.iter().all(fine) && said.iter().filter(|p| p.starts_with(['/', '~'])).all(|p| spare(p))
        }
    })
}

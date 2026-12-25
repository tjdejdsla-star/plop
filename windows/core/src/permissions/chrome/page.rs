//! 찾기와 읽기가 돌려준 글에서, 어느 자리(ref)가 무슨 이름인지와 탭의 주소를 읽는다.
use super::name::{has, rx};
use std::collections::{HashMap, HashSet};

/// 찾은 것 하나.
#[derive(Clone, Default, Debug)]
pub struct Found {
    pub role: String,
    pub name: String,
    /// 이름 뒤에 붙은 것(href, type, 어느 틀 속인지)
    pub tail: String,
}

const FIELD: [&str; 8] = ["textbox", "searchbox", "combobox", "textarea", "spinbutton", "select", "listbox", "slider"];
/// 켜는 순간 설정이 바뀌는 switch 는 여기 들지 않고 단추로 본다
const PICK: [&str; 2] = ["checkbox", "radio"];

rx! {
    FOUND = r#"^\s*(?:[-•]\s*)?(ref_\d+)\s+([\w-]+)(?:(?:\s+(?!in\b)[a-z]+)?\s+"(.*?)")?(?=\s*$|\s+(?:in\s+"|\(|\w+=))(.*)$"#;
    READ = r#"^\s*(?:[-•]\s*)?([\w-]+)(?:\s+"(.*)")?\s+\[(ref_\d+)\](.*)$"#;
    FRAME = r"(?i)^\s*(?:[-•]\s*)?i?frame\b";
    REF = r"\bref_\d+";
    TAB = r#"(?m)^\s*•\s*tabId\s+(\d+):(?:.*[ \t]\("?([^\s"]+)"?\)(?=[ \t]*(?:$|<)))?"#;
    HREF = r#"href="([^"]*)""#;
    KIND = r#"type="(submit|button|image|reset)""#;
}

impl Found {
    /// 글을 적거나 고르는 칸인가. 칸이라고 적혔어도 type 이 단추면 아니다.
    pub fn field(&self) -> bool {
        FIELD.contains(&self.role.as_str()) && !has(&KIND, &self.tail.to_lowercase())
    }

    pub fn pick(&self) -> bool {
        PICK.contains(&self.role.as_str())
    }

    /// 적거나 고르는 자리로 적혀 있나(카드 번호 칸을 찾을 때).
    pub fn input(&self) -> bool {
        FIELD.contains(&self.role.as_str()) || self.pick()
    }

    pub fn href(&self) -> Option<String> {
        HREF.captures(&self.tail).ok().flatten()?.get(1).map(|m| m.as_str().to_string())
    }

    /// 다른 틀이나 다른 창(in "의견 보내기") 속의 것이 아닌가.
    pub fn here(&self) -> bool {
        static INSIDE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"(?:^|\s)in\s+""#).unwrap());
        !self.tail.to_lowercase().contains("frame") && !INSIDE.is_match(&self.tail)
    }
}

fn breaks(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// 이 글에 적힌 모든 자리.
pub fn named(text: &str) -> Vec<String> {
    REF.find_iter(text).filter_map(Result::ok).map(|m| m.as_str().to_string()).collect()
}

/// 찾은 것들. 같은 자리가 서로 다른 이름으로 두 번 나오면 믿지 않는다.
pub fn found(by_find: bool, text: &str) -> HashMap<String, Found> {
    let mut out: HashMap<String, Found> = HashMap::new();
    let mut bad = HashSet::new();
    let mut frame: Option<usize> = None;
    for line in text.split(breaks) {
        let deep = line.chars().take_while(|c| c.is_whitespace()).count();
        if !line.trim().is_empty() && frame.is_some_and(|f| deep <= f) {
            frame = None;
        }
        if has(&FRAME, line) {
            frame = Some(deep);
        }
        let Some(m) = if by_find { &FOUND } else { &READ }.captures(line).ok().flatten() else { continue };
        let at = |i: usize| m.get(i).map_or("", |x| x.as_str());
        let (key, role, name, tail) = if by_find { (at(1), at(2), at(3), at(4)) } else { (at(3), at(1), at(2), at(4)) };
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let tail = format!("{tail}{}", if frame.is_some() { " (iframe)" } else { "" });
        let got = Found { role: role.to_lowercase(), name, tail };
        let first = out.entry(key.into()).or_insert_with(|| got.clone());
        if (&first.role, &first.name) != (&got.role, &got.name) {
            bad.insert(key.to_string());
        }
    }
    out.retain(|k, _| !bad.contains(k));
    out
}

/// 탭들의 지금 주소. 주소에는 빈칸이 없으니 줄의 마지막 괄호가 진짜 주소다.
pub fn tabs(text: &str) -> Vec<(String, String)> {
    let at = |c: &fancy_regex::Captures<'_, str>, i: usize| c.get(i).map_or("", |m| m.as_str()).to_string();
    TAB.captures_iter(text).filter_map(Result::ok).map(|c| (at(&c, 1), at(&c, 2))).collect()
}

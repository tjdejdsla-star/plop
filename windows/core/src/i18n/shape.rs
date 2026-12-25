//! 글의 생김새를 재는 작은 도구. 사전 맞추기가 쓴다.
use regex::Regex;
use std::sync::LazyLock;

pub fn hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

pub fn has_hangul(s: &str) -> bool {
    s.chars().any(hangul)
}

pub fn count(s: &str) -> usize {
    s.chars().filter(|c| hangul(*c)).count()
}

/// 따옴표와 「」 밖에 남은 한글 수. 따옴표 안은 사용자의 말이나 이름이라 남아도 된다.
pub fn left(s: &str) -> usize {
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"「[^」]*」|『[^』]*』|'[^'\n]{1,60}'|"[^"\n]{1,60}"|“[^”\n]{1,60}”|`[^`\n]*`"#).unwrap());
    count(&QUOTED.replace_all(s, ""))
}

/// (앞 꾸밈, 알맹이, 뒤 꾸밈): "- 1. 설정…" → ("- 1. ", "설정", "…")
pub fn trim(s: &str) -> (&str, &str, &str) {
    let mut at = 0;
    while let Some(c) = s[at..].chars().next() {
        if c.is_whitespace() || "-•·*>#])".contains(c) {
            at += c.len_utf8();
            continue;
        }
        // "3. " 처럼 차례를 적은 숫자
        let digits = s[at..].bytes().take_while(u8::is_ascii_digit).count();
        let mark = s[at + digits..].starts_with(['.', ')']);
        if digits == 0 || !mark || !s[at + digits + 1..].starts_with(char::is_whitespace) {
            break;
        }
        at += digits + 1;
    }
    let core = s[at..].trim_end_matches(|c: char| c.is_whitespace() || ".。:：…!?".contains(c));
    (&s[..at], core, &s[at + core.len()..])
}

/// 이어 붙인 글을 나누는 네 가지 자리. 큰 것부터. (조각, 이음새)를 번갈아 준다.
pub fn split(s: &str, level: usize) -> Vec<&str> {
    static CUTS: LazyLock<[Regex; 4]> = LazyLock::new(|| [r"\n", r"\s+·\s+|\s+—\s+|\s+-\s+", r"[요다.?!](\s+)", r":\s+|,\s+"].map(|p| Regex::new(p).unwrap()));
    let mut out = vec![];
    let mut from = 0;
    for m in CUTS[level].captures_iter(s) {
        let gap = m.get(1).or(m.get(0)).unwrap();
        out.push(&s[from..gap.start()]);
        out.push(gap.as_str());
        from = gap.end();
    }
    out.push(&s[from..]);
    out
}

pub const LEVELS: usize = 4;
/// 문장 끝에서 나누는 차례
pub const SENTENCES: usize = 2;

/// 자리 하나가 " · " 나 줄바꿈을 넘으면 틀이 아니라 이어 붙인 글이다.
pub fn across(s: &str) -> bool {
    static JOIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n|\s·\s").unwrap());
    JOIN.is_match(s)
}

/// 이름 뒤에 붙은 조사를 뗀다: "Gemini가" → "Gemini"
pub fn bare(s: &str) -> &str {
    static TAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?s)^(.*[A-Za-z0-9)\]」』"'])\s?(?:이|가|은|는|을|를|에게|에게서|에|에서|로|으로|와|과|의|랑|이랑|도|만|께|한테|이에요|예요|이야|야|이고|고)$"#,
        )
        .unwrap()
    });
    TAIL.captures(s).map(|c| c.get(1).unwrap().as_str()).unwrap_or(s)
}

/// 문장 가운데서도 크게 쓰는 이름으로 시작하나.
pub fn proper(s: &str) -> bool {
    const NAMES: [&str; 16] =
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun", pc!("PC"), pc!("Windows"), "Google", "Claude", "Gemini", "Codex", "Super", "Settings", "Studio"];
    let first: String = s.chars().take_while(char::is_ascii_alphanumeric).collect();
    NAMES.contains(&first.as_str())
}

/// "월·수·금(요일)" → ["월", "수", "금"]
pub fn weekdays(s: &str) -> Option<Vec<&str>> {
    let days: Vec<&str> = s.strip_suffix("요일").unwrap_or(s).split('·').collect();
    (days.len() > 1 && days.iter().all(|d| d.chars().count() == 1 && "월화수목금토일".contains(d))).then_some(days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dressing_comes_off() {
        assert_eq!(trim("- 1. 설정을 열어요…"), ("- 1. ", "설정을 열어요", "…"));
        assert_eq!(trim("3.5초"), ("", "3.5초", ""));
    }

    #[test]
    fn sentences_split_after_their_end() {
        assert_eq!(split("했어요. 다음은 이거예요", 2), ["했어요.", " ", "다음은 이거예요"]);
        assert_eq!(split("하나 · 둘", 1), ["하나", " · ", "둘"]);
        assert_eq!(bare("Gemini가"), "Gemini");
        assert_eq!(weekdays("월·수·금요일"), Some(vec!["월", "수", "금"]));
    }
}

//! 보이는 글의 "Mac" 을 "PC" 로. 화면과 사전은 Mac 판과 한 벌이라 담을 때 바꾼다.
//! 앞뒤 조사도 함께 맞춘다: Mac 을 → PC 를, Mac이 → PC가.

const JOSA: [(&str, &str); 12] = [
    ("이에요", "예요"),
    ("이었", "였"),
    ("이라", "라"),
    ("이랑", "랑"),
    ("이나", "나"),
    ("이면", "면"),
    ("으로", "로"),
    ("을", "를"),
    ("은", "는"),
    ("이", "가"),
    ("과", "와"),
    ("아", "야"),
];

fn hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

/// 한글 글월 한 토막의 Mac 을 바꾼다.
pub fn text(s: &str) -> String {
    let s = s.replace("macOS", "Windows").replace("Mac mini", "Mac");
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(at) = rest.find("Mac") {
        let (before, after) = (&rest[..at], &rest[at + 3..]);
        out.push_str(before);
        let glued = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if glued(before.chars().next_back()) || glued(after.chars().next()) {
            out.push_str("Mac"); // MacBook, isMac 같은 다른 낱말
            rest = after;
            continue;
        }
        out.push_str("PC");
        rest = after;
        let gap = if rest.starts_with(' ') { 1 } else { 0 };
        for (from, to) in JOSA {
            let Some(tail) = rest[gap..].strip_prefix(from) else { continue };
            // 조사 뒤에 한글이 이어지면 다른 낱말이다: Mac 이름, Mac 은행 (끝말을 품은 것은 빼고)
            let whole = from.chars().count() > 1 || !tail.chars().next().is_some_and(hangul);
            if whole {
                out.push_str(&rest[..gap]);
                out.push_str(to);
                rest = tail;
            }
            break;
        }
    }
    out.push_str(rest);
    out
}

/// 화면 파일(HTML·JS·CSS): 따옴표·꺾쇠·줄로 나눈 토막 가운데 한글이 든 것만 바꾼다. 코드(/Mac/.test)는 그대로 둔다.
pub fn screen(s: &str) -> String {
    let edge = |c: char| matches!(c, '"' | '\'' | '`' | '<' | '>' | '\n');
    let mut out = String::with_capacity(s.len());
    for part in s.split_inclusive(edge) {
        if part.contains("Mac") && part.chars().any(hangul) {
            out.push_str(&text(part));
        } else if part.contains("macOS") && part.chars().any(hangul) {
            out.push_str(&part.replace("macOS", "Windows"));
        } else {
            out.push_str(part);
        }
    }
    out
}

/// 사전({"한국어": "English"}): 열쇠는 화면 글과 똑같이, 풀이는 Mac → PC.
pub fn dictionary(s: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(s).expect("사전이 JSON 이 아니에요");
    walk(v).to_string()
}

fn walk(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value::*;
    match v {
        String(s) => String(text(&s)),
        Array(a) => Array(a.into_iter().map(walk).collect()),
        Object(m) => Object(m.into_iter().map(|(k, v)| (if k.chars().any(hangul) { text(&k) } else { k }, walk(v))).collect()),
        v => v,
    }
}

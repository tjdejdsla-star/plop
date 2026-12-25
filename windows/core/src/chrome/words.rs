//! 페이지에서 읽은 것을 한 줄씩 적는다. 문(permissions/chrome)이 이 줄에서 무엇을 누르는지 읽으므로,
//! 페이지의 글이 줄이나 자리 번호를 흉내 내지 못하게 여기서 모두 바꾼다.
use crate::util::*;
use serde_json::Value;

/// 페이지의 글을 한 줄로. 눈에 안 보이는 제어 글자는 문이 이상한 이름으로 알아보는 글자로 바꾼다.
pub fn flat(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| match c {
            '"' => '\'',
            c if c.is_whitespace() => ' ',
            c if c.is_control() => '\u{fffc}',
            c => c,
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.replace("ref_", "ref-").replace("tabId", "tab-Id")
}

/// 주소 속의 따옴표와 빈칸은 %XX 로.
fn url(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_whitespace() || c.is_control() || c == '"' { "%20".to_string() } else { c.to_string() })
        .collect::<String>()
        .replace("ref_", "ref%5F")
}

/// `역할 "이름" [ref_N] href="…" type="…" in "창"`
pub fn item(t: &Value) -> String {
    let role: String = st(&t["role"]).chars().filter(char::is_ascii_lowercase).collect();
    let mut name = flat(st(&t["name"]));
    let kind = if t["type"] == "password" {
        "비밀번호"
    } else if st(&t["auto"]).split_whitespace().any(|a| a.starts_with("cc-")) {
        "카드 번호"
    } else {
        ""
    };
    name = format!("{kind} {name}").trim().to_string();
    let mut out = format!("{role} \"{name}\" [{}]", st(&t["ref"]));
    for (key, v) in [("href", url(st(&t["href"]))), ("type", flat(st(&t["type"])))] {
        if !v.is_empty() {
            out += &format!(" {key}=\"{v}\"");
        }
    }
    if !st(&t["in"]).is_empty() {
        out += &format!(" in \"{}\"", flat(st(&t["in"])));
    }
    out
}

/// AI 에게만 더 알리는 것: 적힌 값, 고를 수 있는 것, 켜졌나, 쓸 수 없나. 문은 읽지 않는다.
pub fn state(t: &Value) -> String {
    let mut out = String::new();
    if !st(&t["value"]).is_empty() {
        out += &format!(" 값='{}'", flat(st(&t["value"])));
    }
    let list: Vec<String> = t["list"].as_array().into_iter().flatten().map(|o| flat(st(o))).collect();
    if !list.is_empty() {
        out += &format!(" 고를 것=({})", list.join(" / "));
    }
    out += if t["on"] == true { " 켜짐" } else { "" };
    out += if t["off"] == true { " 쓸 수 없음" } else { "" };
    out
}

pub fn tab(t: &Value) -> String {
    format!("• tabId {}: \"{}\" (\"{}\")", int(&t["tab"]), flat(&head(st(&t["title"]), 120)), url(st(&t["url"])))
}

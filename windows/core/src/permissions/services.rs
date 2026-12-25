//! 연결된 바깥 서비스(캘린더, 메일, 드라이브)의 도구가 보는 것인지, 적는 것인지, 다른 사람에게 가는 것인지 이름으로 가린다.
use super::kinds::{Found, Kind};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Read,
    Write,
    Out,
    Remove,
}

macro_rules! pat {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}
pat!(CALENDAR, r"calendar|gcal|caldav|캘린더");
pat!(MAIL, r"gmail|(^|[^a-z])mail([^a-z]|$|_|s\b|box|server)|outlook|inbox|메일");
pat!(DRIVE, r"(^|[^a-z])g?drive([^r]|$)|onedrive|dropbox|google[_ .-]?(docs|sheets|slides)|드라이브");
pat!(REMOVE, r"(^|_)(delete|trash|remove|purge|empty|destroy|erase|unshare|revoke)(_|$)");
pat!(OUT, r"(^|_)(send|forward|reply|respond|rsvp|share|invite|request_access|publish|transfer|accept|decline)(_|$)");
pat!(SEND, r"(^|_)send(_|$)");
pat!(SPEAK, r"(^|_)(reply|respond|dm)(_|$)|(^|_)(send|post|forward|schedule)_([a-z0-9]+_)*(message|msg|e?mail|dm|sms|imessage)s?(_|$)|(^|_)add_message(_|$)");
pat!(READ, r"^(list|get|search|read|find|query|fetch|download|suggest|view|check|count|show|lookup|export|describe|freebusy|whoami)(_|$)");

const PEOPLE: &[&str] = &["attendees", "attendee", "guests", "invitees", "participants", "to", "cc", "bcc", "recipients", "emails", "users"];

/// mcp__서버__도구 → (서버, 도구). sendMessage 도 send_message 로 읽는다.
fn split(tool: &str) -> (String, String) {
    static HUMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z0-9])([A-Z])").unwrap());
    let parts: Vec<&str> = tool.split("__").collect();
    if !tool.starts_with("mcp__") || parts.len() < 3 {
        return (String::new(), tool.to_lowercase());
    }
    let (server, act) = (parts[1].to_lowercase(), HUMP.replace_all(&parts[2..].join("__"), "${1}_$2").to_lowercase());
    if server == "codex_apps" {
        for name in ["gmail", "google_drive", "google_calendar"] {
            for sep in [".", "__", "_"] {
                if let Some(rest) = act.strip_prefix(name).and_then(|t| t.strip_prefix(sep)) {
                    return (name.into(), rest.into());
                }
            }
        }
    }
    (server, act)
}

fn named(word: &str) -> Option<&'static str> {
    [("캘린더", &CALENDAR), ("메일", &MAIL), ("드라이브", &DRIVE)].into_iter().find(|(_, re)| re.is_match(word)).map(|(n, _)| n)
}

/// 이 도구가 캘린더·메일·드라이브의 것이면 그 이름.
pub fn service(tool: &str) -> Option<&'static str> {
    let (server, act) = split(tool);
    [server, act].iter().find_map(|w| named(w))
}

/// 이 도구가 든 연결이 캘린더·메일·드라이브의 것인가. 도구 이름만 비슷한 다른 연결은 아니다.
pub fn of_server(tool: &str) -> Option<&'static str> {
    named(&split(tool).0)
}

/// 보기만 하는 도구인가.
pub fn reads(tool: &str) -> bool {
    level(tool, &Value::Null) == Level::Read
}

/// 내 계정 안에 적기만 하는 도구인가.
pub fn writes(tool: &str) -> bool {
    level(tool, &Value::Null) == Level::Write
}

fn has_people(v: &Value) -> bool {
    PEOPLE.iter().any(|k| crate::util::truthy(&v[*k]))
        || ["event", "resource", "body", "message", "draft"].iter().any(|k| v[*k].is_object() && has_people(&v[*k]))
}

fn level(tool: &str, input: &Value) -> Level {
    let act: String = split(tool).1.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let act = act.trim_matches('_');
    if REMOVE.is_match(act) {
        return Level::Remove;
    }
    if act.contains("draft") && !SEND.is_match(act) {
        return if READ.is_match(act) { Level::Read } else { Level::Write }; // 초안은 내 편지함 안에만 남는다
    }
    if OUT.is_match(act) {
        return Level::Out;
    }
    if READ.is_match(act) {
        return Level::Read;
    }
    // 다른 사람을 넣은 일정은 그 사람에게 초대 메일이 간다
    if service(tool) == Some("캘린더") && has_people(input) {
        Level::Out
    } else {
        Level::Write
    }
}

/// 어느 서비스의 도구이고 무엇을 하는가.
pub fn of(tool: &str, input: &Value) -> Option<(&'static str, Level)> {
    tool.starts_with("mcp__").then(|| service(tool)).flatten().map(|name| (name, level(tool, input)))
}

/// 위 서비스가 아닌 연결(메신저 같은 것)에서 다른 사람에게 말을 보내는 도구인가.
pub fn speaks(tool: &str) -> bool {
    let act = split(tool).1;
    SPEAK.is_match(&act) && !READ.is_match(&act) && !act.ends_with("_draft")
}

/// 연결된 서비스의 도구가 아니면 None.
pub fn classify(tool: &str, input: &Value) -> Option<Found> {
    let Some(name) = service(tool) else { return speaks(tool).then(|| Found::bare(Kind::Outbox)) };
    Some(match level(tool, input) {
        Level::Read => Found::tagged(Kind::Tools, vec![format!("도구:{name} 읽기")]),
        Level::Write => Found::tagged(Kind::Send, vec![format!("보내기:{name}에 적기")]),
        Level::Out => Found::bare(Kind::Outbox),
        Level::Remove => Found::bare(Kind::Delete),
    })
}

/// 카드에 쓸 한 줄.
pub fn describe(tool: &str, input: &Value) -> Option<String> {
    if !tool.starts_with("mcp__") {
        return None;
    }
    let name = service(tool)?;
    let lv = level(tool, input);
    let first = |keys: &[&str]| keys.iter().map(|k| crate::util::st(&input[*k])).find(|s| !s.trim().is_empty()).unwrap_or_default();
    let what: String = first(&["summary", "subject", "title", "name", "query", "q"]).trim().chars().take(60).collect();
    let who = ["to", "attendees", "emails"].into_iter().map(|k| &input[k]).find(|v| crate::util::truthy(v)).cloned().unwrap_or_default();
    let who: String = match who.as_array() {
        Some(a) => a.iter().take(3).map(|x| crate::util::st(if x.is_object() { &x["email"] } else { x })).collect::<Vec<_>>().join(", "),
        None => crate::util::st(&who).to_string(),
    };
    let who: String = who.chars().take(80).collect();
    let mut out = match lv {
        Level::Read => format!("{name} 보기"),
        Level::Write => format!("{name}에 적기"),
        Level::Out => format!("{name}에서 다른 사람에게 보내기"),
        Level::Remove => format!("{name}에서 지우기"),
    };
    if !what.is_empty() {
        out += &format!(": {what}");
    }
    if !who.is_empty() && lv == Level::Out {
        out += &format!(" → {who}");
    }
    Some(out)
}

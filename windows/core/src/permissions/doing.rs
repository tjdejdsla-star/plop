//! 묻지 않고 지나간 동작을 진행 화면의 말로 바꾼다: "웹 페이지 만들려고", "글꼴이 있는지 보려고".
use super::card::{explain, host, plain_say};
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::Kind;
use super::place::Ground;
use crate::util::{cut, one_line, st};
use serde_json::Value;

/// 일의 기록에 남길, 하려는 일. 진행 화면에 그대로 나가므로 파일 주소와 도구 이름은 넣지 않는다. what 은 카드의 글.
pub fn of(g: &Ground, tool: &str, input: &Value, what: &str) -> String {
    let s = |k: &str| input[k].as_str().unwrap_or("").trim();
    let (kind, name) = crate::talk::thing(&path_of(input).replace('\\', "/"));
    match tool {
        "Write" if name.starts_with('‘') || ["문서", "코드"].contains(&name.as_str()) => format!("{name} 쓰려고"),
        "Write" => format!("{name} 만들려고"),
        _ if WRITES.contains(&tool) => format!("{name} 고치려고"),
        "Glob" | "Grep" | "LS" => "파일을 찾으려고".into(),
        _ if READS.contains(&tool) => match kind {
            "photo" | "video" => format!("{name} 보려고"),
            "sound" => format!("{name} 들으려고"),
            _ => format!("{name} 읽으려고"),
        },
        "WebSearch" if s("query").is_empty() => "인터넷에서 찾아보려고".into(),
        "WebSearch" => format!("‘{}’ 찾아보려고", cut(&one_line(s("query")), 40)),
        "WebFetch" => match host(s("url")) {
            h if h.is_empty() => "웹 페이지 읽으려고".into(),
            h => format!("{h} 읽으려고"),
        },
        _ if shell_of(tool, input).is_some() && plain_say(s("description")).is_empty() => {
            let does = explain(g, Kind::Command, tool, input)["does"].as_array().and_then(|d| d.first()).map(|d| st(d).to_string());
            // "파일 쓰기: 어디" 처럼 갈래가 있는 말만. 뒤에는 파일 주소가 온다
            does.and_then(|d| d.split_once(": ").map(|(act, _)| act.to_string())).unwrap_or_else(|| "컴퓨터에서 확인하려고".into())
        }
        _ => what.into(),
    }
}

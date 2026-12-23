//! 허용 카드의 쉬운 말: 동작 하나를 "무엇을 해도 될까요?" 한 문장과, 누르면 생기는 일 한 줄로 바꾼다.
//! 물을지 말지는 여기서 정하지 않는다. 명령 여럿이 함께 돌면 가장 무거운 것 하나를 물음으로 삼는다.
mod cmd;
mod git;
mod progs;

use super::card::{host, short};
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::Kind;
use super::place::Ground;
use super::services::{self, Level};
use crate::app::A;
use crate::store::Row;
use crate::util::*;
use serde_json::{json, Value};

/// 카드에 쓸 말.
#[derive(Clone, Debug, PartialEq)]
pub struct Plain {
    /// 물음 한 문장
    pub text: String,
    /// 누르면 생기는 일 한 줄
    pub line: String,
    /// 접어 둔 원문의 이름: 명령, 주소, 파일, 내용
    pub label: String,
    /// 이 컴퓨터 밖으로 나가 되돌리기 어려운 일인가
    pub out: bool,
    /// 명령이 여럿일 때 무거운 차례
    rank: u8,
}

impl Plain {
    fn new(text: &str, line: impl Into<String>, label: &str) -> Plain {
        Plain { text: text.into(), line: line.into().trim().into(), label: label.into(), out: false, rank: 0 }
    }
    /// 적어 둔 말이 없는 물음을 제목으로 대신한다.
    pub fn told(text: &str, line: &str) -> Plain {
        Plain::new(text, line, "명령")
    }
    /// 명령 하나가 묻는 것.
    fn cmd(rank: u8, text: impl Into<String>, line: impl Into<String>) -> Plain {
        Plain { rank, ..Plain::new(&text.into(), line, "명령") }
    }
    fn out(self) -> Plain {
        Plain { out: true, ..self }
    }
    pub fn json(&self) -> Value {
        json!({"text": self.text, "line": self.line, "label": self.label, "out": self.out})
    }
}

/// 무엇을, 어디서 하려는가.
pub struct Scene<'a> {
    /// 저장소가 공개인지 물어볼 때만 쓴다
    pub app: Option<&'a A>,
    pub g: &'a Ground,
    pub kind: Kind,
    /// 일이 도는 폴더
    pub cwd: &'a str,
    /// AI 가 적은 설명
    pub say: &'a str,
}

/// 동작 하나의 말. 모르는 도구면 None 이고, 부르는 쪽이 원래 제목을 쓴다.
pub fn make(at: &Scene<'_>, tool: &str, input: &Value) -> Option<Plain> {
    let s = |k: &str| input[k].as_str().unwrap_or("");
    if WRITES.contains(&tool) {
        return Some(file(at, tool, path_of(input)));
    }
    if READS.contains(&tool) {
        let path = if path_of(input).is_empty() { s("pattern") } else { path_of(input) };
        return Some(match at.kind {
            Kind::Secret => Plain::new("비밀번호가 든 파일을 봐도 될까요?", format!("{}. 키나 비밀번호가 AI에게 보여요.", name(path)), "파일"),
            _ => Plain::new("작업 폴더 밖의 파일을 읽어도 될까요?", format!("{}. 읽기만 해요.", short(at.g, path)), "파일"),
        });
    }
    match tool {
        "WebFetch" => Some(Plain::new("인터넷에서 읽어 와도 될까요?", format!("{}. 나가는 것은 없어요.", or(host(s("url")), "웹 페이지")), "주소")),
        "WebSearch" => Some(Plain::new("인터넷에서 찾아봐도 될까요?", format!("찾는 말: {}", head(s("query"), 80)), "내용")),
        _ if shell_of(tool, input).is_some() || !s("command").trim().is_empty() => cmd::make(at, tool, input),
        _ if tool.starts_with("mcp__") => Some(linked(at, tool, input)),
        _ => None,
    }
}

/// 카드에 적어 둔 말. 도구 없이 글로만 온 물음이면 None.
pub fn of(more: &Value) -> Option<Plain> {
    let p = &more["plain"];
    (!st(&p["text"]).is_empty()).then(|| Plain {
        text: st(&p["text"]).into(),
        line: st(&p["line"]).into(),
        label: or(st(&p["label"]).into(), "명령"),
        out: p["out"] == true,
        rank: 0,
    })
}

/// 저장된 물음 한 줄의 말.
pub fn of_row(a: &Row) -> Option<Plain> {
    of(&a.json("more"))
}

fn or(s: String, other: &str) -> String {
    if s.trim().is_empty() {
        other.into()
    } else {
        s
    }
}

/// 길의 마지막 이름.
fn name(path: &str) -> String {
    or(path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").into(), "파일")
}

fn list(names: &[String]) -> String {
    let names: Vec<String> = names.iter().filter(|n| !n.is_empty()).map(|n| head(n, 60)).collect();
    let more = if names.len() > 3 { format!(" 밖에 {}개", names.len() - 3) } else { String::new() };
    format!("{}{more}", names.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
}

/// 뒤에 마침표를 붙인다. 빈 글은 그대로.
fn dot(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!("{s}.")
    }
}

/// AI 가 적은 설명을 한 줄로. 이름으로 끝나는 글에는 마침표를 붙이지 않는다.
fn said(say: &str) -> String {
    let s = head(&one_line(say), 120);
    let end = if s.ends_with(['요', '다']) { "." } else { "" };
    format!("{s}{end}")
}

/// 빈 글을 빼고 띄어 잇는다.
fn join(parts: &[String]) -> String {
    parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

fn file(at: &Scene<'_>, tool: &str, path: &str) -> Plain {
    let place = match at.kind {
        Kind::WriteOut => " 작업 폴더 밖에 있어요.",
        Kind::Hub => " plop의 파일이에요.",
        Kind::System => pc!(" PC 설정 파일이에요."),
        _ => "",
    };
    let (is, there) = (short(at.g, path), exists(at, path));
    match tool {
        _ if at.kind == Kind::Secret => Plain::new("비밀번호가 든 파일을 고쳐도 될까요?", format!("{}. 키나 비밀번호가 바뀔 수 있어요.", name(path)), "파일"),
        "Write" if !there => Plain::new("파일을 새로 만들어도 될까요?", format!("{is}.{place}"), "파일"),
        "Write" => Plain::new("파일을 통째로 바꿔 써도 될까요?", format!("{is}.{place} 지금 내용은 사라져요."), "파일"),
        _ => Plain::new("파일을 고쳐도 될까요?", format!("{is}.{place}"), "파일"),
    }
}

/// 알 수 없는 자리는 있는 것으로 친다. 덮어쓰는 것을 새로 만든다고 말하면 안 된다.
fn exists(at: &Scene<'_>, path: &str) -> bool {
    at.g.disk && at.g.spot(Some(&at.g.make(at.cwd.to_string())), path).is_none_or(|p| p.show.starts_with("//") || std::path::Path::new(&p.show).exists())
}

fn people(input: &Value) -> String {
    let Some(v) = ["to", "attendees", "emails", "recipients", "emailAddress", "email"].iter().map(|k| &input[*k]).find(|v| truthy(v)) else {
        return String::new();
    };
    let Some(all) = v.as_array() else { return head(st(v), 120) };
    let who: Vec<&str> = all
        .iter()
        .map(|x| if x.is_object() { st(if truthy(&x["email"]) { &x["email"] } else { &x["name"] }) } else { st(x) })
        .filter(|w| !w.is_empty())
        .collect();
    let more = if who.len() > 3 { format!(" 밖에 {}명", who.len() - 3) } else { String::new() };
    head(&format!("{}{more}", who.iter().take(3).copied().collect::<Vec<_>>().join(", ")), 120)
}

/// 연결해 둔 서비스나 도구 하나.
fn linked(at: &Scene<'_>, tool: &str, input: &Value) -> Plain {
    let what = ["summary", "subject", "title", "name", "query"].iter().map(|k| st(&input[*k])).find(|t| !t.trim().is_empty()).unwrap_or("");
    let (what, who) = (head(&one_line(what), 60), people(input));
    let sent = |what: &str| {
        let who = if who.is_empty() { String::new() } else { format!("받는 사람: {who}.") };
        let what = if what.is_empty() { String::new() } else { format!("제목: {what}.") };
        join(&[who, what, "보낸 것은 되돌릴 수 없어요.".into()])
    };
    if let Some((service, level)) = services::of(tool, input) {
        let pick = |cal: &str, mail: &str, drive: &str| match service {
            "캘린더" => cal.to_string(),
            "메일" => mail.to_string(),
            _ => drive.to_string(),
        };
        return match level {
            Level::Out => Plain::new(&pick("초대를 보내도 될까요?", "메일을 보내도 될까요?", "드라이브 파일을 공유해도 될까요?"), sent(&what), "내용").out(),
            Level::Remove => Plain::new(&pick("일정을 지워도 될까요?", "메일을 지워도 될까요?", "드라이브 파일을 지워도 될까요?"), what, "내용"),
            Level::Read => {
                Plain::new(&pick("일정을 봐도 될까요?", "메일을 읽어도 될까요?", "드라이브 파일을 읽어도 될까요?"), or(what, "읽기만 해요."), "내용")
            }
            Level::Write => {
                let text = pick("일정을 적어도 될까요?", "메일 초안을 써 둬도 될까요?", "드라이브에 파일을 넣어도 될까요?");
                Plain::new(&text, if service == "메일" { or(what, "보내지는 않아요.") } else { what }, "내용")
            }
        };
    }
    if services::speaks(tool) {
        return Plain::new("메시지를 보내도 될까요?", sent(""), "내용").out();
    }
    let bits: Vec<&str> = tool.split("__").collect();
    let (server, act) = (bits.get(1).copied().unwrap_or(tool), bits.get(2).copied().unwrap_or(""));
    let low = server.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if has(&["gemini"]) {
        Plain::new("Gemini에게 물어봐도 될까요?", "내용 일부가 Google로 가요.", "내용")
    } else if has(&["chrome", "browser", "playwright", "devtools"]) {
        Plain::new("브라우저를 다뤄도 될까요?", or(host(st(&input["url"])), "AI가 화면을 누르거나 글자를 넣어요."), "내용")
    } else if has(&["computer", "desktop"]) {
        Plain::new(pc!("PC 화면을 다뤄도 될까요?"), "AI가 화면을 누르거나 글자를 넣어요.", "내용")
    } else if at.kind == Kind::Outbox {
        Plain::new("다른 사람에게 보내도 될까요?", sent(&what), "내용").out()
    } else {
        let act = if act.is_empty() { String::new() } else { format!(" · {}", act.replace('_', " ")) };
        Plain::new("연결한 도구를 써도 될까요?", format!("{server}{act}"), "내용")
    }
}

/// '파일을 지워도 될까요?' → '파일 지우기'. 건너뛴 일의 이름으로 쓴다.
pub fn noun(question: &str) -> String {
    const ENDS: &[(&str, &str)] = &[
        ("되돌려", "되돌리"),
        ("물어봐", "물어보"),
        ("건드려", "건드리"),
        ("다뤄", "다루"),
        ("올려", "올리"),
        ("보내", "보내"),
        ("만들어", "만들"),
        ("지워", "지우"),
        ("돌려", "돌리"),
        ("바꿔", "바꾸"),
        ("합쳐", "합치"),
        ("고쳐", "고치"),
        ("읽어", "읽"),
        ("열어", "열"),
        ("넣어", "넣"),
        ("남겨", "남기"),
        ("옮겨", "옮기"),
        ("맡겨", "맡기"),
        ("적어", "적"),
        ("꺼내", "꺼내"),
        ("와", "오"),
        ("해", "하"),
        ("써", "쓰"),
        ("꺼", "끄"),
        ("켜", "켜"),
        ("봐", "보"),
        ("둬", "두"),
    ];
    let Some(s) = question.trim().trim_end_matches('?').strip_suffix("도 될까요") else { return question.trim().to_string() };
    let Some((stem, end)) = ENDS.iter().find_map(|(a, b)| s.strip_suffix(a).map(|stem| (stem, b))) else { return s.to_string() };
    // 마지막 토씨(을/를)를 떼어 이름꼴로 만든다
    let whole = format!("{stem}{end}기");
    match whole.rsplit_once(' ') {
        Some((front, last)) => format!("{} {last}", front.strip_suffix(['을', '를']).filter(|f| !f.is_empty() && !f.ends_with(' ')).unwrap_or(front)),
        None => whole,
    }
}

#[cfg(test)]
mod tests;

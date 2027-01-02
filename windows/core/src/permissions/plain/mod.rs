//! 허용 카드의 쉬운 말: 동작 하나를 "무엇을 해도 될까요?" 한 문장과, 누르면 생기는 일 한 줄로 바꾼다.
//! 물을지 말지는 여기서 정하지 않는다. 명령 여럿이 함께 돌면 가장 무거운 것 하나를 물음으로 삼는다.
pub(super) mod actions;
mod cmd;
pub(crate) mod detail;
mod git;
pub(super) mod operations;
mod parts;
mod progs;
mod sends;
mod targets;
mod verb;
mod why;

use super::card::{host, passing, short};
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::Kind;
use super::place::Ground;
use super::services::{self, Level};
use crate::app::A;
use crate::store::Row;
use crate::util::*;
pub use git::slug;
pub use parts::{parts, prose, role};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;
pub use verb::{noun, shall, stem, will};
pub use why::{doing, letter, meant, named, purpose, quote, reason, rows, stack, SEEN};
use why::{said, SPOKEN, UNSEEN};

/// 카드에 쓸 말.
#[derive(Clone, Debug, PartialEq)]
pub struct Plain {
    /// 물음 한 문장
    pub text: String,
    /// 왜 하는지. 모르면 빈 글
    pub why: String,
    /// 누르면 생기는 일. 밖으로 나가는 일이면 받는 곳과 보내는 내용을 한 줄씩 적는다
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
        Plain { text: text.into(), why: String::new(), line: line.into().trim().into(), label: label.into(), out: false, rank: 0 }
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
        json!({"text": self.text, "why": self.why, "line": self.line, "label": self.label, "out": self.out})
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
    /// 설명이 없을 때 대신 쓸 까닭
    pub doing: &'a str,
}

/// 동작 하나의 말. 모르는 도구면 None 이고, 부르는 쪽이 원래 제목을 쓴다.
pub fn make(at: &Scene<'_>, tool: &str, input: &Value) -> Option<Plain> {
    about(at, tool, input).map(|p| Plain { why: or(said(at.say), at.doing), ..p })
}

fn about(at: &Scene<'_>, tool: &str, input: &Value) -> Option<Plain> {
    let s = |k: &str| input[k].as_str().unwrap_or("");
    if WRITES.contains(&tool) {
        return Some(file(at, tool, path_of(input)));
    }
    if READS.contains(&tool) {
        let path = if path_of(input).is_empty() { s("pattern") } else { path_of(input) };
        return Some(match at.kind {
            Kind::Secret if keeps_keys(path) => {
                Plain::new("비밀번호가 든 파일을 봐도 될까요?", rows(&[("파일", &name(path))], "키나 비밀번호가 AI에게 보여요."), "파일")
            }
            Kind::Secret => Plain::new("비밀번호 관련 파일을 봐도 될까요?", rows(&[("파일", &name(path))], KEYS_SEEN), "파일"),
            _ => Plain::new("작업 폴더 밖의 파일을 읽어도 될까요?", rows(&[("파일", &short(at.g, path))], "읽기만 해요."), "파일"),
        });
    }
    match tool {
        "WebFetch" => Some(Plain::new("웹 페이지를 읽어도 될까요?", rows(&[("사이트", &host(s("url")))], "보내는 내용은 없어요."), "주소")),
        "WebSearch" => Some(Plain::new("인터넷에서 검색해도 될까요?", rows(&[("검색어", &cut(s("query"), 80))], ""), "내용")),
        _ if shell_of(tool, input).is_some() || !s("command").trim().is_empty() => cmd::make(at, tool, input),
        _ if tool.starts_with("mcp__") => Some(linked(at.kind, tool, input)),
        _ => None,
    }
}

/// 카드에 적어 둔 말. 도구 없이 글로만 온 물음이면 None.
pub fn of(more: &Value) -> Option<Plain> {
    let p = &more["plain"];
    (!st(&p["text"]).is_empty()).then(|| Plain {
        text: st(&p["text"]).into(),
        why: st(&p["why"]).into(),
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
    if passing(path) {
        return "임시 파일".into();
    }
    or(path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").into(), "파일")
}

fn list(names: &[String]) -> String {
    let names: Vec<String> = names.iter().filter(|n| !n.is_empty()).map(|n| head(n, 60)).collect();
    let more = if names.len() > 3 { format!(" 외 {}개", names.len() - 3) } else { String::new() };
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

/// 빈 글을 빼고 띄어 잇는다. 이름으로 끝난 글 뒤에 말이 이어지면 마침표로 가른다.
fn join(parts: &[String]) -> String {
    let parts: Vec<&str> = parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    let open = |i: usize, p: &str| i + 1 < parts.len() && !p.ends_with(['.', '?', '!', '…', ':', ',']);
    parts.iter().enumerate().map(|(i, p)| if open(i, p) { dot(p) } else { p.to_string() }).collect::<Vec<_>>().join(" ")
}

const KEYS_SEEN: &str = "키나 비밀번호가 AI에게 보일 수 있어요.";

/// 비밀번호가 든 파일이 맞는가. 이름에 비밀이나 토큰이 들어 있을 뿐인 코드와 글은 아니다.
fn keeps_keys(path: &str) -> bool {
    static CODE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\.(?:rs|swift|js|mjs|cjs|ts|tsx|jsx|py|java|kt|go|c|h|cpp|cs|rb|php|html|css|md)$").unwrap());
    !CODE.is_match(path)
}

fn file(at: &Scene<'_>, tool: &str, path: &str) -> Plain {
    let place = match at.kind {
        Kind::WriteOut => "작업 폴더 밖에 있어요.",
        Kind::Hub => "plop의 파일이에요.",
        Kind::System => pc!("PC 설정 파일이에요."),
        _ => "",
    };
    let is = |what: &str, last: &str| rows(&[("파일", what)], last);
    let (secret, whole, there) = (at.kind == Kind::Secret, short(at.g, path), exists(at, path));
    match tool {
        _ if secret && keeps_keys(path) => Plain::new("비밀번호가 든 파일을 고쳐도 될까요?", is(&name(path), "키나 비밀번호가 바뀔 수 있어요."), "파일"),
        _ if secret => Plain::new("비밀번호 관련 파일을 고쳐도 될까요?", is(&name(path), "키나 비밀번호를 다루는 내용이 바뀔 수 있어요."), "파일"),
        "Write" if !there => Plain::new("파일을 새로 만들어도 될까요?", is(&whole, place), "파일"),
        "Write" => Plain::new("파일을 덮어써도 될까요?", is(&whole, &join(&[place.into(), "지금 내용은 사라져요.".into()])), "파일"),
        _ => Plain::new("파일을 고쳐도 될까요?", is(&whole, place), "파일"),
    }
}

/// 알 수 없는 자리는 있는 것으로 친다. 덮어쓰는 것을 새로 만든다고 말하면 안 된다.
fn exists(at: &Scene<'_>, path: &str) -> bool {
    at.g.disk && at.g.spot(Some(&at.g.make(at.cwd.to_string())), path).is_none_or(|p| p.show.starts_with("//") || std::path::Path::new(&p.show).exists())
}

/// 받는 사람. 주소가 중간에서 잘리면 다른 곳처럼 보이니 셋까지 온전히 적고 나머지는 수만 적는다.
fn people(input: &Value, keys: &[&str]) -> String {
    let Some(v) = keys.iter().map(|k| &input[*k]).find(|v| truthy(v)) else {
        return String::new();
    };
    let one = |x: &Value| {
        st(if !x.is_object() {
            x
        } else if truthy(&x["email"]) {
            &x["email"]
        } else {
            &x["name"]
        })
        .trim()
        .to_string()
    };
    let said = one(v);
    let each: Vec<&str> = said.split([',', ';']).map(str::trim).filter(|w| !w.is_empty()).collect();
    let who: Vec<String> = match v.as_array() {
        Some(all) => all.iter().map(one).filter(|w| !w.is_empty()).collect(),
        // 이름에 쉼표가 든 주소도 있어, 조각마다 주소일 때만 가른다
        None if each.iter().all(|w| w.contains('@')) => each.into_iter().map(String::from).collect(),
        None => vec![said],
    };
    let more = if who.len() > 3 { format!(" 외 {}명", who.len() - 3) } else { String::new() };
    format!("{}{more}", who.iter().take(3).map(|w| cut(w, 200)).collect::<Vec<_>>().join(", "))
}

/// 도구에 적힌 값 가운데 처음 나오는 글.
fn first<'a>(input: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|k| st(&input[*k])).find(|t| !t.trim().is_empty()).unwrap_or("")
}

/// 메일의 글. 꾸밈 표시(HTML)로 적은 것은 읽는 글만 남긴다.
fn written(input: &Value) -> String {
    static MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\b[^<>]*>|</(?:p|div|li|td|span|body|html)\s*>").unwrap());
    let said = [&SPOKEN[..], &["html", "htmlBody", "html_body", "bodyHtml"]].concat();
    let said = first(input, &said);
    if MARKS.is_match(said) {
        crate::reading::html::Html::new(said).body(usize::MAX)
    } else {
        said.into()
    }
}

/// 펼치면 보이는 글: 메일은 적힌 그대로 모두, 그 밖의 글은 카드에 다 적지 못했을 때만.
pub fn whole(tool: &str, input: &Value) -> String {
    let said = first(input, &SPOKEN);
    let all = match services::of(tool, input) {
        _ if tool.starts_with("mcp__") && actions::words(tool, input).is_some() => targets::detail(tool, input),
        Some(("메일", Level::Out)) => crate::lastask::letter(input),
        Some((service, Level::Write)) if !saves(service, tool) => targets::detail(tool, input),
        None if tool.starts_with("mcp__") && !services::speaks(tool) && special(tool).is_none() => targets::detail(tool, input),
        _ if truthy(&input["subject"]) => crate::lastask::letter(input),
        _ if said.chars().count() > SEEN => said.into(),
        _ => String::new(),
    };
    crate::store::scrub(&all, 0)
}

/// 함께 보내는 파일의 이름들.
pub fn attached(input: &Value) -> String {
    let Some(v) = ["attachments", "files", "file", "file_path", "path", "image", "image_path"].iter().map(|k| &input[*k]).find(|v| truthy(v)) else {
        return String::new();
    };
    let one = |f: &Value| name(if f.is_object() { first(f, &["filename", "name", "path", "file"]) } else { st(f) });
    list(&v.as_array().map_or_else(|| vec![one(v)], |all| all.iter().map(one).collect()))
}

/// 한 문장으로 저장한 옛 메일 카드도 실제 전송 항목으로 그린다. 설명 글에서 주소를 추측하지 않는다.
pub(crate) fn saved_mail(a: &Row) -> Option<(String, String)> {
    let tool = a.s("tool_name");
    let mut input = a.json("tool_input");
    if services::of(tool, &input) != Some(("메일", Level::Out)) || people(&input, &["to"]).is_empty() {
        return None;
    }
    if !input["subject"].is_string() || !input["body"].is_string() {
        return None;
    }
    input.as_object_mut()?.retain(|k, _| matches!(k.as_str(), "to" | "cc" | "bcc" | "subject" | "attachments" | "body"));
    let line = linked(Kind::Outbox, tool, &input).line;
    Some((crate::store::scrub(&line, 0), whole(tool, &input)))
}

fn special(tool: &str) -> Option<&'static str> {
    let low = tool.split("__").nth(1).unwrap_or(tool).to_lowercase();
    ["gemini", "chrome", "browser", "playwright", "devtools", "computer", "desktop"].into_iter().find(|k| low.contains(k))
}

/// 연결해 둔 서비스나 도구 하나.
fn linked(kind: Kind, tool: &str, input: &Value) -> Plain {
    if special(tool).is_none() {
        if let Some(p) = actions::ask(tool, input, kind) {
            return p;
        }
    }
    linked_service(kind, tool, input)
}

// 허용 등급의 기본값은 쓰기다. 실제 저장 동작을 알 때만 저장이라고 표시한다.
fn saves(service: &str, tool: &str) -> bool {
    let act = services::act(tool);
    let act = ["gmail_", "google_drive_", "google_calendar_"].iter().find_map(|s| act.strip_prefix(s)).unwrap_or(&act);
    match service {
        "메일" => matches!(
            act,
            "draft" | "create_draft" | "create_email_draft" | "draft_email" | "save_draft" | "update_draft" | "modify_draft" | "create_draft_reply"
        ),
        "캘린더" => {
            matches!(act, "create_event" | "update_event" | "add_event" | "patch_event" | "insert_event" | "modify_event" | "save_event" | "quick_add")
        }
        _ => matches!(
            act,
            "create_file"
                | "upload_file"
                | "update_file"
                | "write_file"
                | "save_file"
                | "create_document"
                | "create_spreadsheet"
                | "create_presentation"
                | "upload"
        ),
    }
}

fn linked_service(kind: Kind, tool: &str, input: &Value) -> Plain {
    let what = head(&one_line(first(input, &["summary", "subject", "title", "name", "query"])), 60);
    let who = people(input, &["to", "attendees", "emails", "recipients", "recipient", "emailAddress", "email_address", "email"]);
    let (with, hidden) = (people(input, &["cc"]), people(input, &["bcc"]));
    let (files, text) = (attached(input), quote(first(input, &SPOKEN)));
    let sent = |named: &str, what: &str| {
        let text = quote(&written(input));
        let to = [("받는 사람", who.as_str()), ("참조", &with), ("숨은 참조", &hidden)];
        rows(&[&to[..], &[(named, what), ("내용", &text), ("첨부", &files)]].concat(), "보낸 것은 되돌릴 수 없어요.")
    };
    if let Some((service, level)) = services::of(tool, input) {
        let file = if service == "드라이브" { targets::drive(tool, input) } else { String::new() };
        let pick = |cal: &str, mail: &str, drive: &str| match service {
            "캘린더" => cal.to_string(),
            "메일" => mail.to_string(),
            _ => drive.to_string(),
        };
        // 찾아 읽는 도구가 준 말은 제목이 아니라 검색어다
        let named = if first(input, &["summary", "subject", "title", "name"]).is_empty() { "검색어".into() } else { pick("일정", "제목", "파일") };
        let one = |last: &str| if file.is_empty() { rows(&[(&named, &what)], last) } else { rows(&[("파일", &file)], last) };
        return match level {
            Level::Out if service == "드라이브" => targets::share(tool, input, &who, &or(file, &files), &text),
            Level::Out => {
                let text = if service == "메일" { "메일을 보내도 될까요?" } else { "초대를 보내도 될까요?" };
                let untitled = service == "메일" && what.is_empty() && !who.is_empty() && !st(&input["body"]).trim().is_empty();
                let line =
                    if untitled && services::act(tool).split('_').any(|word| word == "send") { sent("제목", "제목 없음") } else { sent(&named, &what) };
                Plain::new(text, line, "내용").out()
            }
            Level::Remove => Plain::new(&pick("일정을 지워도 될까요?", "메일을 지워도 될까요?", "드라이브 파일을 지워도 될까요?"), one(""), "내용"),
            Level::Read => Plain::new(&pick("일정을 봐도 될까요?", "메일을 읽어도 될까요?", "드라이브 파일을 읽어도 될까요?"), one("읽기만 해요."), "내용"),
            Level::Write if !saves(service, tool) => actions::unknown(tool),
            Level::Write => {
                let text = pick("일정을 저장해도 될까요?", "메일 초안을 저장해도 될까요?", "드라이브에 파일을 저장해도 될까요?");
                Plain::new(&text, one(if service == "메일" { "보내지는 않아요." } else { "" }), "내용")
            }
        };
    }
    if services::speaks(tool) {
        let room = targets::place(tool, input);
        let line = rows(&[("받는 곳", &room), ("받는 사람", &who), ("보내는 내용", &text), ("첨부", &files)], "보낸 것은 되돌릴 수 없어요.");
        return Plain::new("메시지를 보내도 될까요?", line, "내용").out();
    }
    match special(tool) {
        Some("gemini") => {
            let load = [files, text].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
            Plain::new("Gemini에게 물어봐도 될까요?", rows(&[("받는 곳", "Google Gemini"), ("보내는 내용", &or(load, "내용 일부"))], ""), "내용")
        }
        Some("computer" | "desktop") => Plain::new(pc!("PC 화면을 조작해도 될까요?"), "AI가 화면을 클릭하거나 글자를 입력해요.", "내용"),
        Some(_) => {
            Plain::new("브라우저를 조작해도 될까요?", or(rows(&[("사이트", &host(st(&input["url"])))], ""), "AI가 화면을 클릭하거나 글자를 입력해요."), "내용")
        }
        None if kind == Kind::Outbox => Plain::new("다른 사람에게 보내도 될까요?", sent("제목", &what), "내용").out(),
        None => targets::file(tool, input).unwrap_or_else(|| actions::unknown(tool)),
    }
}

#[cfg(test)]
mod tests;

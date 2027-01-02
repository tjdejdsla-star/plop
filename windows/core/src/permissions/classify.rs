//! 도구 부르기 하나를 종류로 가른다. 이름은 Claude 의 것으로 맞춘다(Bash, Write, WebFetch, mcp__…).
use super::command::{self, Desk};
use super::kinds::{Found, Kind, Mode};
use super::life;
use super::look;
use super::place::{Ground, Spot};
use super::shell::Shell;
use super::words::{secret, KEYBOX};
use crate::seek;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub const READS: &[&str] = &["Read", "Glob", "Grep", "LS", "NotebookRead"];
pub const WRITES: &[&str] = &["Edit", "MultiEdit", "NotebookEdit", "Write"];

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// 파일 도구가 다루는 길.
pub fn path_of(input: &Value) -> &str {
    ["file_path", "notebook_path", "path"].into_iter().map(|k| text(input, k)).find(|s| !s.is_empty()).unwrap_or("")
}

/// 명령을 도는 껍질. 도구 이름이 먼저이고, Bash 라도 shell 칸이 있으면 그것을 따른다.
pub fn shell_of(tool: &str, input: &Value) -> Option<Shell> {
    match (tool, text(input, "shell").to_lowercase().as_str()) {
        ("PowerShell", _) | ("Bash", "powershell" | "pwsh") => Some(Shell::Power),
        ("Cmd", _) | ("Bash", "cmd") => Some(Shell::Cmd),
        ("Bash", _) => Some(Shell::Bash),
        _ => None,
    }
}

/// 명령 하나. 우리 조사 도구를 부르면 그 말을 빼고 남는 것과 웹 찾기 가운데 더 조심스러운 쪽으로 본다.
fn run(d: &Desk, sh: Shell, line: &str) -> Found {
    // 긴 본문까지 명령으로 검사하기 전에, 전체가 고정된 글 한 건인지 먼저 확인한다.
    if sh == Shell::Bash && d.close.is_some() {
        if let Some(found) = super::flow::note_target(line).and_then(|path| note(d, path)) {
            return found;
        }
    }
    // cmd 는 작은따옴표를 따옴표로 보지 않아 인자의 끝을 믿을 수 없다
    let Some(rest) = (sh != Shell::Cmd).then_some(line).and_then(seek::without) else { return command::classify(d, sh, line) };
    let found = command::classify(d, sh, &rest);
    if found.kind == Kind::ReadWork || (d.mode)(Kind::Web) > (d.mode)(found.kind) {
        return Found::tagged(Kind::Web, vec!["명령:조사".into()]);
    }
    found
}

pub fn classify(d: &Desk, tool: &str, input: &Value) -> Found {
    if let Some(sh) = shell_of(tool, input) {
        return run(d, sh, text(input, "command"));
    }
    match tool {
        _ if READS.contains(&tool) => reading(d, input),
        _ if WRITES.contains(&tool) => writing(d, path_of(input)),
        "WebFetch" => {
            static HOST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://([A-Za-z0-9.-]+)").unwrap());
            let host = HOST.captures(text(input, "url")).map(|c| format!("명령:웹 읽기 {}", &c[1]));
            Found::tagged(Kind::Web, host.into_iter().collect())
        }
        "WebSearch" => Found::tagged(Kind::Web, vec!["명령:웹 찾기".into()]),
        _ if tool.starts_with("mcp__") => linked(d, tool, input),
        _ => Found::bare(Kind::Command),
    }
}

/// 지키는 파일인가: 보관소, 비밀, 운영 서버. 편 길과 적힌 글을 함께 본다.
fn guarded(d: &Desk, raw: &str, at: Option<&Spot>) -> Option<Kind> {
    let g = d.g;
    let shown = at.map_or("", |s| s.show.as_str());
    if KEYBOX.is_match(raw) || KEYBOX.is_match(shown) {
        return Some(Kind::Keybox);
    }
    if if d.close.is_some() { look::protected_at(d, raw, at) } else { secret(raw) || secret(shown) } {
        return Some(Kind::Secret);
    }
    (g.blocked_in(raw) || g.blocked_in(shown)).then_some(Kind::Servers)
}

fn reading(d: &Desk, input: &Value) -> Found {
    let raw = path_of(input);
    // Glob 은 찾을 모양에 폴더를 적기도 한다
    let pattern = text(input, "pattern");
    let raw = if raw.is_empty() && pattern.contains(['/', '\\']) { pattern } else { raw };
    let at = if raw.is_empty() { Some(d.cwd.clone()) } else { d.g.spot(Some(d.cwd), raw) };
    if let Some(k) = guarded(d, raw, at.as_ref()).filter(|k| !(d.close.is_some() && *k == Kind::Servers)) {
        return Found::bare(k);
    }
    let Some(at) = at else { return Found::bare(Kind::ReadOut) };
    if d.g.plop(&at).0 && (at.key.ends_with("config.json") || at.key.contains("/secrets/")) {
        return Found::bare(Kind::Secret); // 설정에 토큰이 들어 있을 수 있다
    }
    if d.g.in_work(&at) {
        return Found::bare(Kind::ReadWork);
    }
    Found::tagged(Kind::ReadOut, read_root(d.g, &at).into_iter().map(|r| format!("읽기:{r}")).collect())
}

/// 읽으려는 자리를 "같은 종류" 로 묶는 폴더: 집 아래는 첫 폴더, 그 밖은 두 단계까지.
fn read_root(g: &Ground, at: &Spot) -> Option<String> {
    if at.key.starts_with("//") {
        return None; // 다른 컴퓨터의 나눔 폴더
    }
    if g.inside(at, &g.home) {
        let rest = at.show[g.home.show.len()..].trim_start_matches('/');
        let parts: Vec<&str> = rest.split('/').collect();
        if parts[0].eq_ignore_ascii_case("appdata") || parts[0] == "Library" {
            return (parts.len() > 3).then(|| format!("~/{}", parts[..3].join("/")));
        }
        return Some(if parts.len() <= 1 { "~ 바로 아래 파일".into() } else { format!("~/{}", parts[0]) });
    }
    let (root, rest) = at.show.split_once('/')?;
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    match parts.len() {
        0 | 1 => None,
        2 => Some(format!("{root}/{} 바로 아래 파일", parts[0])),
        _ => Some(format!("{root}/{}", parts[..2].join("/"))),
    }
}

/// 저장하는 글은 파일 도구와 같은 기준으로 실제 목적지를 검사한다.
pub(super) fn note(d: &Desk, path: &str) -> Option<Found> {
    if path.is_empty() {
        return Some(Found::bare(Kind::ReadWork));
    }
    let found = writing(d, path);
    // 인증 파일은 본문에 무엇을 적어도 그 파일을 건드리는 이유로 확인한다.
    (matches!(found.kind, Kind::Secret | Kind::Keybox) || super::flow::document(path)).then_some(found)
}

fn writing(d: &Desk, raw: &str) -> Found {
    let at = d.g.spot(Some(d.cwd), raw);
    if let Some(k) = guarded(d, raw, at.as_ref()) {
        return Found::bare(k);
    }
    let Some(at) = at else { return Found::bare(Kind::WriteOut) };
    let (data, code) = d.g.plop(&at);
    if data || d.g.system(&at, true) && !(d.close.is_some() && look::calm(&at, false)) {
        return Found::bare(Kind::System);
    }
    if code {
        return Found::bare(Kind::Hub);
    }
    if d.g.opens(&at) {
        return Found::bare(Kind::Send);
    }
    if at.key.starts_with("//") {
        return Found::bare(Kind::WriteOut);
    }
    let kind = if d.g.in_shop(&at) {
        Kind::WriteShop
    } else if d.g.in_work(&at) {
        Kind::WriteWork
    } else {
        Kind::WriteOut
    };
    Found::tagged(kind, vec![d.g.sig(&at)])
}

/// 연결된 도구가 사실은 명령을 돌리거나 파일을 쓰거나 프로그램을 끄는 것이면 그 일로 본다.
fn disguised(d: &Desk, act: &str, input: &Value) -> Option<Found> {
    static RUNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"process|exec|shell|run|terminal|bash|command|ssh|script").unwrap());
    static KILLS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"kill|terminate|stop_process").unwrap());
    static FEEDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"interact|send_input|repl([^y]|$)").unwrap());
    static SETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"set_config|config_value").unwrap());
    static PUTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"write|edit|create|move|delete|remove|rename|append").unwrap());
    static LOOKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"read|list|info|search|get_file").unwrap());
    let cmd = text(input, "command");
    if !cmd.trim().is_empty() && RUNS.is_match(act) {
        // 어느 껍질로, 어느 폴더에서 도는지 모르니 셋으로 다 보고 가장 조심스러운 것을 고른다. 도구를 거친 명령은 기억하지 않는다
        let d = &Desk { cwd: &d.g.home, ..*d };
        let all = [Shell::Bash, Shell::Power, Shell::Cmd].map(|sh| command::classify(d, sh, cmd).kind);
        return Some(Found::bare(worst(d, &all)));
    }
    if KILLS.is_match(act) {
        let pid = input["pid"].as_u64().or_else(|| text(input, "pid").parse().ok()).map(|n| n as u32);
        if d.g.guard && pid.is_none_or(|p| life::vital_pid(d.g, p)) {
            return Some(Found::bare(Kind::Lifeline));
        }
        let name = pid.and_then(|p| life::proc_name(d.g, p));
        return Some(
            name.filter(|_| d.g.guard)
                .map_or(Found::bare(Kind::System), |n| Found::tagged(Kind::Tweak, vec![format!("{}{} 끄기", pc!("PC:"), super::shell::base(&n))])),
        );
    }
    if FEEDS.is_match(act) {
        return Some(Found::bare(Kind::Unclear)); // 돌고 있는 프로그램에 글을 흘려 넣는다
    }
    if SETS.is_match(act) {
        return Some(Found::bare(Kind::System));
    }
    let path = ["path", "file_path", "destination", "source"].into_iter().map(|k| text(input, k)).find(|s| !s.is_empty())?;
    if PUTS.is_match(act) {
        if act.contains("delete") || act.contains("remove") {
            return Some(Found::bare(Kind::Delete));
        }
        let one = writing(d, path);
        let dest = text(input, "destination");
        if dest.is_empty() || dest == path {
            return Some(one);
        }
        return Some(Found::bare(worst(d, &[one.kind, writing(d, dest).kind])));
    }
    LOOKS.is_match(act).then(|| reading(d, input))
}

/// 여럿 가운데 지금 설정에서 가장 조심스러운 종류. 같으면 더 무거운 일로.
fn worst(d: &Desk, kinds: &[Kind]) -> Kind {
    kinds.iter().copied().max_by_key(|k| ((d.mode)(*k), *k)).unwrap_or(Kind::Unclear)
}

const PRESS: &[&str] = &[
    "click",
    "dblclick",
    "press",
    "tap",
    "drag",
    "type",
    "fill",
    "key",
    "keys",
    "keyboard",
    "input",
    "form",
    "upload",
    "evaluate",
    "script",
    "javascript",
    "batch",
    "hold",
    "write",
    "paste",
    "submit",
    "dialog",
    "menu",
    "applescript",
    "run",
    "execute",
    "option",
];
const LOOK: &[&str] = &["screenshot", "zoom", "wait", "cursor", "position", "scroll", "move", "read", "get", "find", "list"];

fn bits(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_ascii_lowercase()).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

/// 화면을 다루는 도구의 이 동작이 누르기나 글자 넣기인가(보기, 찍기, 페이지 열기는 아니다).
fn presses(tool: &str, input: &Value) -> bool {
    let act = tool.rsplit("__").next().unwrap_or("").to_lowercase();
    let toks = bits(&act);
    let hit = |t: &[String], list: &[&str]| t.iter().any(|x| list.contains(&x.as_str()));
    if hit(&toks, PRESS) || hit(&toks, &["mouse"]) && hit(&toks, &["down", "up"]) {
        return true;
    }
    if matches!(act.as_str(), "computer" | "computer_use" | "browser" | "desktop") || toks.is_empty() {
        let inner = bits(text(input, "action"));
        return inner.is_empty() || hit(&inner, PRESS) || !hit(&inner, LOOK);
    }
    false
}

fn linked(d: &Desk, tool: &str, input: &Value) -> Found {
    let act = tool.rsplit("__").next().unwrap_or("").to_lowercase();
    if let Some(f) = disguised(d, &act, input) {
        return f;
    }
    if let Some(f) = super::services::classify(tool, input) {
        return if d.close.as_ref().is_some_and(|c| super::own::mine(c, tool, input)) { Found::bare(Kind::Tools) } else { f };
    }
    let low = tool.to_lowercase();
    if ["computer", "chrome", "browser", "playwright", "devtools", "desktop", "applescript"].iter().any(|k| low.contains(k)) {
        return if presses(tool, input) { Found::bare(Kind::Press) } else { Found::tagged(Kind::Apps, vec![format!("화면:{tool}")]) };
    }
    static READS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(get|list|read|search|find|fetch|lookup|describe|view|whoami)(_|$)|_readonly$").unwrap());
    if READS.is_match(tool.rsplit("__").next().unwrap_or("")) && !secret(&input.to_string()) {
        return Found::bare(Kind::ToolsRead);
    }
    // Codex 의 화면 도구는 스크립트로 와서 무엇을 누르는지 보이지 않는다. 기억하지 않고 늘 묻는다
    if super::chrome::scripted(tool) && (d.mode)(Kind::Tools) != Mode::Block {
        return Found::bare(Kind::Press);
    }
    Found::tagged(Kind::Tools, vec![format!("도구:{tool}")])
}

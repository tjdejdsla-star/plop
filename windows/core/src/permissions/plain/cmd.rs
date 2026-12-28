//! 명령 한 줄에서 가장 무거운 것 하나를 골라 묻고, 함께 도는 무거운 것이 있으면 한마디 덧붙인다.
use super::*;
use crate::permissions::look;
use crate::permissions::shell::{progs as names, scan, Prog, Scan, Shell};
use regex::Regex;
use std::sync::LazyLock;

/// 함께 도는 것도 말해 주어야 할 만큼 무거운 일
const HEAVY: u8 = 60;
/// 이보다 가벼운 일은 AI 가 적은 설명이 더 알기 쉽다
const LIGHT: u8 = 40;

pub fn make(at: &Scene<'_>, tool: &str, input: &Value) -> Option<Plain> {
    let cmd = input["command"].as_str().unwrap_or("");
    let res = scan(shell_of(tool, input).unwrap_or(Shell::Bash), cmd);
    let got = res.as_ref().map(|r| read(at, r)).unwrap_or_default();
    let top = got.iter().rev().max_by_key(|p| p.rank);
    let out = got.iter().any(|p| p.out); // 지우면서 올리기도 하는 명령은 지우기를 물어도 밖으로 나가는 일이다
    if let Some(p) = by_kind(at, top.map_or(0, |p| p.rank), out, res.as_ref(), cmd) {
        return Some(p);
    }
    let Some(top) = top else { return Some(unknown(at, res.is_none())) };
    let mut line = if top.rank < LIGHT { or(said(at.say), &top.line) } else { top.line.clone() };
    if at.kind == Kind::Secret {
        let file = secret(res.as_ref(), cmd);
        line = join(&[line, if file.is_empty() { file } else { format!("비밀번호가 든 {file} 파일도 함께 다뤄요.") }]);
    }
    if let Some(other) = got.iter().filter(|p| p.text != top.text && p.rank >= HEAVY).max_by_key(|p| p.rank) {
        line = join(&[line, also(&other.text).into()]);
    }
    Some(Plain { line, out, ..top.clone() })
}

/// 줄에 든 프로그램마다의 말. cd 를 따라가며 어느 폴더에서 도는지 본다.
fn read(at: &Scene<'_>, res: &Scan) -> Vec<Plain> {
    let mut here = at.cwd.to_string();
    let mut out = vec![];
    for p in &res.progs {
        if matches!(p.name.as_str(), "cd" | "chdir" | "set-location" | "pushd") {
            here = moved(at, &here, p).unwrap_or(here);
        } else if let Some(one) = progs::ask(at, p, &here) {
            out.push(one);
        }
    }
    out
}

pub fn moved(at: &Scene<'_>, here: &str, p: &Prog) -> Option<String> {
    let to = names::plain(&p.args).first().filter(|d| !d.contains('$'))?.to_string();
    at.g.spot(Some(&at.g.make(here.to_string())), &to).map(|s| s.show)
}

/// 종류가 물음을 정하는 때: 프로그램만 봐서는 비밀 파일이나 운영 서버가 얽힌 것을 모른다.
fn by_kind(at: &Scene<'_>, rank: u8, out: bool, res: Option<&Scan>, cmd: &str) -> Option<Plain> {
    let ai = said(at.say);
    let ask = |text: &str, tail: &str| Some(Plain::cmd(0, text, join(&[ai.clone(), tail.into()])));
    match at.kind {
        Kind::Secret if !out && secret(res, cmd).is_empty() && res.is_some_and(look::keeps_diary) => {
            Some(Plain::cmd(0, "plop 기록을 봐도 될까요?", "대화와 작업 기록이 AI에게 보여요. 바뀌는 것은 없어요."))
        }
        Kind::Secret if !out && secret(res, cmd).is_empty() && only_records(cmd) => Some(records(res, cmd, ai)),
        Kind::Secret if !out => {
            let line = join(&[dot(&secret(res, cmd)), "키나 비밀번호가 AI에게 보일 수 있어요.".into()]);
            Some(Plain::cmd(0, "비밀번호가 든 파일을 다뤄도 될까요?", line))
        }
        Kind::Servers if rank < 90 => ask("운영 중인 서버를 건드려도 될까요?", "서버가 잠깐 멈출 수 있어요."),
        Kind::Hub if rank < HEAVY => Some(Plain::cmd(0, "plop을 고쳐도 될까요?", or(ai, "plop의 코드나 설정이 바뀔 수 있어요."))),
        Kind::Send if !out => ask(pc!("이 PC 밖으로 보내도 될까요?"), "보낸 것은 되돌리기 어려워요.").map(Plain::out),
        Kind::Outbox if !out => ask("다른 사람에게 보내도 될까요?", "보낸 것은 되돌리기 어려워요.").map(Plain::out),
        _ => None,
    }
}

/// 아는 프로그램이 하나도 없는 명령.
fn unknown(at: &Scene<'_>, unread: bool) -> Plain {
    let ai = said(at.say);
    match at.kind {
        Kind::Press => Plain::cmd(0, "화면을 누르거나 글자를 넣어도 될까요?", or(ai, "AI가 한 번 눌러요.")),
        Kind::Web => Plain::cmd(0, "인터넷에서 읽어 와도 될까요?", or(ai, "나가는 것은 없어요.")),
        _ if unread || at.kind == Kind::Unclear => Plain::cmd(0, "이 명령을 실행해도 될까요?", join(&[ai, "plop이 속을 다 읽지 못한 명령이에요.".into()])),
        _ => Plain::cmd(0, "이 명령을 실행해도 될까요?", or(ai, pc!("PC에서 한 번 실행돼요."))),
    }
}

fn also(question: &str) -> &'static str {
    match question {
        "파일을 지워도 될까요?" => "파일 지우기도 함께 해요.",
        "프로그램을 설치해도 될까요?" => "프로그램 설치도 함께 해요.",
        "GitHub에 올려도 될까요?" => "GitHub에 올리기도 함께 해요.",
        "프로그램을 꺼도 될까요?" => "프로그램 끄기도 함께 해요.",
        _ => "다른 일도 함께 해요.",
    }
}

/// 명령에 적힌 비밀 파일의 이름.
fn secret(res: Option<&Scan>, cmd: &str) -> String {
    static FILE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:^|[/\\])(\.env[\w.-]*|\.netrc|\.npmrc|\.pgpass|id_[a-z0-9]+|[\w.-]*(?:secret|credential|token|password|passwd)[\w.-]*|[\w.-]+\.(?:pem|p12|p8|pfx|key|keychain(?:-db)?))$").unwrap()
    });
    let find = |w: &str| FILE.captures(w).map(|c| c[1].to_string());
    let read = res.and_then(|r| r.words.iter().chain(r.progs.iter().flat_map(|p| &p.args)).find_map(|w| find(w)));
    read.or_else(|| cmd.split([' ', '\'', '"', '=', ':', '\n']).find_map(find)).unwrap_or_default()
}

/// 기록 파일이 보일 때 카드 문구만 구분한다. 확인 등급과 허용 범위는 바꾸지 않는다.
fn only_records(cmd: &str) -> bool {
    use crate::permissions::words;
    static DB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bplop\.db\b").unwrap());
    if !DB.is_match(cmd) {
        return false;
    }
    let rest = DB.replace_all(cmd, "");
    !words::secret(&rest) && !words::vault(&rest) && !rest.split_whitespace().any(words::secret)
}

fn records(res: Option<&Scan>, cmd: &str, say: String) -> Plain {
    let python = res.is_some_and(|r| r.writes.is_empty() && r.progs.len() == 1 && matches!(r.progs[0].name.as_str(), "python3" | "python" | "py"));
    if python && cmd.contains("sqlite3.connect(") && cmd.contains("mode=ro") && (cmd.contains("uri=True") || cmd.contains("uri = True")) {
        // 읽기 전용으로 연다는 표시만으로 코드 전체가 보기만 한다고 단정할 수 없다.
        return Plain::cmd(0, "plop 기록을 봐도 될까요?", "대화와 작업 기록을 읽는 코드가 있어요. 다른 동작도 함께 실행될 수 있어요.");
    }
    let copy = res.is_some_and(|r| {
        r.progs.iter().any(|p| matches!(p.name.as_str(), "cp" | "copy" | "copy-item") && p.args.iter().any(|a| a.to_lowercase().contains("plop.db")))
    });
    let text = if copy { "plop 기록 파일을 복사해도 될까요?" } else { "plop 기록 파일을 다뤄도 될까요?" };
    Plain::cmd(0, text, join(&[say, "대화와 작업 기록이 들어 있을 수 있어요.".into()]))
}

//! 명령 한 줄에서 가장 무거운 것 하나를 골라 묻고, 함께 도는 무거운 것이 있으면 한마디 덧붙인다.
use super::*;
use crate::permissions::shell::{progs as names, scan, Prog, Scan, Shell};
use crate::permissions::{look, mac};
use sends::SENT;

/// 함께 도는 것도 말해 주어야 할 만큼 무거운 일
const HEAVY: u8 = 60;
/// 이 사이의 일은 누구나 아는 한마디뿐이라, AI 가 까닭을 적었으면 그 한마디는 빼도 된다
const PLAIN: std::ops::RangeInclusive<u8> = 25..=30;

pub fn make(at: &Scene<'_>, tool: &str, input: &Value) -> Option<Plain> {
    let cmd = input["command"].as_str().unwrap_or("");
    let res = scan(shell_of(tool, input).unwrap_or(Shell::Bash), cmd);
    let mut got = res.as_ref().map(|r| read(at, r)).unwrap_or_default();
    if at.kind != Kind::Delete {
        got.retain(|p| p.rank != progs::PASSING);
    }
    let top = got.iter().enumerate().rev().max_by_key(|(_, p)| p.rank);
    let out = got.iter().any(|p| p.out); // 지우면서 올리기도 하는 명령은 지우기를 물어도 밖으로 나가는 일이다
    let deletes = |p: &Plain| p.rank >= HEAVY && (p.text.contains("지워") || p.line.contains("지워져요"));
    if let Some(mut p) = by_kind(at, top.map_or(0, |(_, p)| p.rank), out, res.as_ref(), cmd) {
        for other in got.iter().filter(|p| deletes(p)) {
            p.line = stack(&[p.line, noun(&other.text), other.line.clone()]);
        }
        return Some(p);
    }
    let Some((index, _)) = top else { return Some(unknown(at, res.is_none())) };
    let top = got.remove(index);
    let mut lines = vec![if PLAIN.contains(&top.rank) { unless_told(at, &top.line) } else { transfers(&top, &got) }];
    if at.kind == Kind::Secret {
        lines.push(match hidden(res.as_ref(), cmd) {
            Some((file, true)) => format!("비밀번호가 든 {file} 파일도 함께 사용해요."),
            Some((file, false)) => format!("비밀번호 관련 {file} 파일도 함께 사용해요."),
            None => String::new(),
        });
    }
    for p in got.iter().filter(|p| deletes(p) && !addressed(p)) {
        lines.push(noun(&p.text));
        lines.push(p.line.clone());
    }
    let other = got.iter().filter(|p| p.text != top.text && p.rank >= HEAVY && !deletes(p));
    if let Some((_, note)) = other.filter_map(|p| also(p).map(|note| (p.rank, note))).max_by_key(|(rank, _)| *rank) {
        lines.push(note.into());
    }
    Some(Plain { line: stack(&lines), out, ..top })
}

fn addressed(p: &Plain) -> bool {
    p.out && p.line.starts_with("받는 곳: ")
}

/// 받는 곳과 보낼 내용을 세 쌍까지 적는다. 되돌리기 어렵다는 말은 끝에 한 번만 적는다.
fn transfers(top: &Plain, rest: &[Plain]) -> String {
    let mut more = rest.iter().filter(|p| addressed(p)).peekable();
    if more.peek().is_none() {
        return top.line.clone();
    }
    let mut lines = vec![];
    let mut warn = false;
    for p in std::iter::once(top).chain(more.by_ref().take(if addressed(top) { 2 } else { 3 })) {
        warn |= p.line.ends_with(SENT);
        lines.push(p.line.trim_end_matches(SENT).into());
    }
    let left = more.count();
    if left > 0 {
        lines.push(format!("그 밖에 {left}건을 더 보내요."));
    }
    if warn {
        lines.push(SENT.into());
    }
    stack(&lines)
}

/// AI 가 까닭을 적었으면 빼도 되는 말.
fn unless_told(at: &Scene<'_>, line: &str) -> String {
    if said(at.say).is_empty() {
        line.into()
    } else {
        String::new()
    }
}

/// 줄에 든 프로그램마다의 말. cd 를 따라가며 어느 폴더에서 도는지 본다.
fn read(at: &Scene<'_>, res: &Scan) -> Vec<Plain> {
    let mut here = at.cwd.to_string();
    let mut out = vec![];
    for (k, p) in res.progs.iter().enumerate() {
        if matches!(p.name.as_str(), "cd" | "chdir" | "set-location" | "pushd") {
            here = moved(at, &here, p).unwrap_or(here);
        } else if let Some(one) = progs::ask(at, (res, k), p, &here) {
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
    let ask = |text: &str, line: &str| Some(Plain::cmd(0, text, line));
    let sent = |text: &str, last: &str| Some(Plain::cmd(0, text, rows(&[("명령에 적힌 주소", &sends::written(cmd))], last)).out());
    match at.kind {
        Kind::Secret if !out && secret(res, cmd).is_empty() && res.is_some_and(look::keeps_diary) => {
            Some(Plain::cmd(0, "plop 기록을 봐도 될까요?", "대화와 작업 기록이 AI에게 보여요. 바뀌는 것은 없어요."))
        }
        Kind::Secret if !out && secret(res, cmd).is_empty() && only_records(cmd) => Some(records(res, cmd)),
        Kind::Secret if !out => Some(match hidden(res, cmd) {
            Some((file, true)) => Plain::cmd(0, "비밀번호가 든 파일에 접근해도 될까요?", rows(&[("파일", &file)], KEYS_SEEN)),
            Some((file, false)) => Plain::cmd(0, "비밀번호 관련 파일에 접근해도 될까요?", rows(&[("파일", &file)], KEYS_SEEN)),
            None => Plain::cmd(0, "비밀번호 관련 명령을 실행해도 될까요?", KEYS_SEEN),
        }),
        Kind::Servers if rank < 90 => ask("운영 중인 서버를 건드려도 될까요?", "서버가 잠깐 멈출 수 있어요."),
        Kind::Hub if rank < HEAVY => ask("plop을 고쳐도 될까요?", "plop의 코드나 설정이 바뀔 수 있어요."),
        Kind::Send | Kind::Delete if !out && app_deploy(at, res, cmd) => {
            ask("앱을 설치해도 될까요?", "결과물을 먼저 확인한 뒤 진행해 주세요. 승인하기 전에는 앱에 반영되지 않아요.").map(Plain::out)
        }
        // 코드 속에 보내는 말이 있거나 어디로 가는지 모르는 것뿐이면 보낸다고 단정하지 않는다
        Kind::Send if !out && !surely(res) => sent("인터넷을 쓰는 명령을 실행해도 될까요?", "내용이 외부로 전송될 수 있어요."),
        Kind::Outbox if !out && !surely(res) => sent("메일이나 메시지 관련 명령을 실행해도 될까요?", "다른 사람에게 전송될 수 있어요."),
        Kind::Send if !out => sent("외부로 전송해도 될까요?", SENT),
        Kind::Outbox if !out => sent("다른 사람에게 보내도 될까요?", SENT),
        _ => None,
    }
}

/// 내용을 밖으로 내보내는 프로그램이 정말 들어 있는가.
fn surely(res: Option<&Scan>) -> bool {
    res.is_some_and(|r| r.progs.iter().any(|p| names::has(names::SEND, &p.name) || mac::mails(p)))
}

fn app_deploy(at: &Scene<'_>, res: Option<&Scan>, cmd: &str) -> bool {
    let Some(res) = res else { return false };
    let cwd = at.g.make(at.cwd.to_string());
    crate::permissions::command::is_app_deploy(at.g, &cwd, res, cmd)
}

/// 아는 프로그램이 하나도 없는 명령.
fn unknown(at: &Scene<'_>, unread: bool) -> Plain {
    match at.kind {
        Kind::Press => Plain::cmd(0, "화면을 클릭하거나 글자를 입력해도 될까요?", unless_told(at, "AI가 한 번 클릭하거나 입력해요.")),
        Kind::Web => Plain::cmd(0, "웹 페이지를 읽어도 될까요?", "보내는 내용은 없어요."),
        _ if unread || at.kind == Kind::Unclear => Plain::cmd(0, "이 명령을 실행해도 될까요?", "plop이 내용을 모두 확인하지 못한 명령이에요."),
        _ => Plain::cmd(0, "이 명령을 실행해도 될까요?", unless_told(at, pc!("PC에서 한 번 실행돼요."))),
    }
}

fn also(p: &Plain) -> Option<&'static str> {
    Some(match p.text.as_str() {
        "파일을 지워도 될까요?" => "파일 지우기도 함께 해요.",
        "프로그램을 설치해도 될까요?" => "프로그램 설치도 함께 해요.",
        "GitHub에 올려도 될까요?" => "GitHub에 올리기도 함께 해요.",
        "프로그램을 꺼도 될까요?" => "프로그램 끄기도 함께 해요.",
        _ if addressed(p) => return None,
        _ => "다른 작업도 함께 해요.",
    })
}

/// 명령에 적힌 비밀 파일의 이름. 없으면 빈 글.
fn secret(res: Option<&Scan>, cmd: &str) -> String {
    secrets(res, cmd).into_iter().next().unwrap_or_default()
}

/// 카드에 이름을 적을 파일과, 비밀번호가 든 파일이 맞는지. 이름만 비슷한 코드 파일은 아니고, token 처럼 찾는 낱말은 파일로 치지 않는다.
fn hidden(res: Option<&Scan>, cmd: &str) -> Option<(String, bool)> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[\w-]*(?:secret|credential|token|password|passwd)[\w-]*$").unwrap());
    let all: Vec<String> = secrets(res, cmd).into_iter().filter(|f| !WORD.is_match(f) || cmd.contains(&format!("/{f}"))).collect();
    let real = all.iter().find(|f| keeps_keys(f));
    real.or(all.first()).map(|f| (f.clone(), real.is_some()))
}

fn secrets(res: Option<&Scan>, cmd: &str) -> Vec<String> {
    static FILE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:^|[/\\])(\.env[\w.-]*|\.netrc|\.npmrc|\.pgpass|id_[a-z0-9]+|[\w.-]*(?:secret|credential|token|password|passwd)[\w.-]*|[\w.-]+\.(?:pem|p12|p8|pfx|key|keychain(?:-db)?))$").unwrap()
    });
    let find = |w: &str| FILE.captures(w).map(|c| c[1].to_string());
    let read = res.into_iter().flat_map(|r| r.words.iter().chain(r.progs.iter().flat_map(|p| &p.args))).filter_map(|w| find(w));
    read.chain(cmd.split([' ', '\'', '"', '=', ':', '\n']).filter_map(find)).collect()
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

fn records(res: Option<&Scan>, cmd: &str) -> Plain {
    let python = res.is_some_and(|r| r.writes.is_empty() && r.progs.len() == 1 && matches!(r.progs[0].name.as_str(), "python3" | "python" | "py"));
    if python && cmd.contains("sqlite3.connect(") && cmd.contains("mode=ro") && (cmd.contains("uri=True") || cmd.contains("uri = True")) {
        // 읽기 전용으로 연다는 표시만으로 코드 전체가 보기만 한다고 단정할 수 없다.
        return Plain::cmd(0, "plop 기록을 봐도 될까요?", "대화와 작업 기록을 읽는 코드가 있어요. 다른 동작도 함께 실행될 수 있어요.");
    }
    let copy = res.is_some_and(|r| {
        r.progs.iter().any(|p| matches!(p.name.as_str(), "cp" | "copy" | "copy-item") && p.args.iter().any(|a| a.to_lowercase().contains("plop.db")))
    });
    let text = if copy { "plop 기록 파일을 복사해도 될까요?" } else { "plop 기록 파일에 접근해도 될까요?" };
    Plain::cmd(0, text, "대화와 작업 기록이 들어 있을 수 있어요.")
}

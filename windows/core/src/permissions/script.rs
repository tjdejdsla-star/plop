//! 명령이 돌리는 스크립트 파일의 속을 본다. 파일로 써서 돌려도 지우기와 끄기가 지나가지 않게.
use super::command::{classify, Desk};
use super::kinds::Kind;
use super::life;
use super::look::Close;
use super::place::{Ground, Spot};
use super::shell::progs::{self, plain};
use super::shell::{scan, Prog, Scan, Shell};
use super::touch::Walk;
use super::words::*;
use crate::toolkit;
use crate::util::ext;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

/// 이 시간 안에 고친 스크립트는 AI 가 방금 쓴 것으로 보고 지우기까지 살핀다.
const FRESH: Duration = Duration::from_secs(24 * 3600);
const BIG: u64 = 512 * 1024;

static CODE_KILL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)os\.kill\(|os\.killpg\(|process\.kill\(|\b(pkill|killall|taskkill|Stop-Process|TerminateProcess)\b|["'\[(,]\s*["']?kill["']?\s*[,\s]\s*["'-]"#,
    )
    .unwrap()
});
static JUST_LOOK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"os\.kill\([^)]*(\([^)]*\))?[^)]*,\s*0\s*\)").unwrap());
static WIDE_KILL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bkill\s+(-\S+\s+)*-1\b|\bpkill\s+-[uU]\b|\b(shutdown|reboot|halt)\b\s+[-/]|Stop-Computer|Restart-Computer").unwrap());

/// 명령이 실행하는 파일들: python a.py · bash b.sh · ./c.sh · build.bat · & .\d.ps1. plop 이 빌려준 도구는 속을 알아 뺀다.
fn files(g: &Ground, res: &Scan, cwd: &Spot) -> Vec<PathBuf> {
    let mut walk = Walk::new(g, res, cwd);
    let mut out: Vec<PathBuf> = vec![];
    for p in &res.progs {
        walk.go(p);
        let mut cands: Vec<String> = vec![];
        let low = p.head.to_lowercase();
        if p.head.contains(['/', '\\']) || [".ps1", ".bat", ".cmd", ".sh", ".py", ".js", ".vbs"].iter().any(|e| low.ends_with(e)) {
            cands.push(p.head.clone());
        }
        if progs::has(progs::CODERS, &p.name) || progs::has(progs::SHELLS, &p.name) || progs::has(progs::HOSTS, &p.name) {
            let inline = p.args.iter().any(|a| matches!(a.as_str(), "-c" | "-e" | "--eval" | "-m"));
            if !inline {
                cands.extend(plain(&p.args).first().map(|s| s.to_string()));
            }
        }
        for c in cands.iter().filter(|c| c.len() < 400) {
            for s in walk.spots(c, p.deep).into_iter().flatten() {
                let path = PathBuf::from(&s.show);
                let ok = !s.show.starts_with("//") && std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= BIG);
                if ok && !out.contains(&path) && !toolkit::ours(&path) {
                    out.push(path);
                }
            }
        }
    }
    out.truncate(8);
    out
}

/// 스크립트들이 하는 조심스러운 일: 보관소, 끄기, 지우기(방금 쓴 것만), 그리고 다른 프로그램을 끄거나 plop 자신과 시스템을 건드리는 것.
pub fn inside(d: &Desk, res: &Scan) -> Vec<Kind> {
    let files = files(d.g, res, d.cwd);
    match &d.close {
        Some(near) => files.iter().filter_map(|p| look_near(d, near, p)).collect(),
        None => files.iter().filter_map(|p| look(d.g, p, d.cwd, 0)).collect(),
    }
}

/// 속의 글. 글이 아닌 파일이면 None.
fn body_of(path: &std::path::Path) -> Option<String> {
    let raw = std::fs::read(path).ok()?;
    (!raw.iter().take(4096).any(|b| *b == 0)).then(|| String::from_utf8_lossy(&raw).replace("\r\n", "\n"))
}

/// Super: 이 일이 쓴 셸 스크립트는 그 글을 바로 시킨 것과 똑같이 본다. 전부터 있던 것은 사람이 두고 쓰는 도구라,
/// 바깥에서 닿는 길이나 AI 를 끄는 것만 본다(plop 앱을 새 판으로 바꾸는 스크립트는 앱을 끄고 켠다).
fn look_near(d: &Desk, near: &Close, path: &std::path::Path) -> Option<Kind> {
    let body = body_of(path)?;
    let new = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    if new.is_none_or(|t| t.as_secs_f64() >= near.since()) && near.deep < 2 {
        if let Some(sh) = shell_of(path, &body) {
            let kind = classify(&Desk { close: Some(Close { deep: near.deep + 1, ..*near }), ..*d }, sh, &body).kind;
            return (kind >= Kind::Send).then_some(kind);
        }
        if KEYBOX.is_match(&body) {
            return Some(Kind::Keybox);
        }
    }
    static OUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\blaunchctl\s+(?:bootout|unload|remove|disable|kill|stop)\b").unwrap());
    let cuts = |l: &str| {
        let other = l.to_lowercase().replace("plop-core", "claude").replace("plop", "");
        (KILL_WORD.is_match(l) || CODE_KILL.is_match(l) || OUT.is_match(l)) && (LIFE.is_match(&other) || WIDE_KILL.is_match(l))
    };
    (d.g.guard && (QUIT_SCRIPT.is_match(&body) || body.lines().any(|l| !comment(l) && cuts(l)))).then_some(Kind::Lifeline)
}

fn shell_of(path: &std::path::Path, body: &str) -> Option<Shell> {
    let ext = ext(path);
    match ext.as_str() {
        "sh" | "bash" | "zsh" | "command" => Some(Shell::Bash),
        "ps1" | "psm1" => Some(Shell::Power),
        "bat" | "cmd" => Some(Shell::Cmd),
        _ if body.starts_with("#!") && body.lines().next().is_some_and(|l| l.contains("sh")) => Some(Shell::Bash),
        _ => None,
    }
}

/// 스크립트 하나의 속. 자기가 띄운 프로그램만 끄는 것은 따로 치지 않는다.
fn look(g: &Ground, path: &std::path::Path, cwd: &Spot, depth: u8) -> Option<Kind> {
    let body = body_of(path)?;
    if KEYBOX.is_match(&body) {
        return Some(Kind::Keybox);
    }
    let fresh = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e < FRESH);
    if let Some(sh) = shell_of(path, &body) {
        if let Some(res) = scan(sh, &body) {
            return look_shell(g, &res, &body, fresh, cwd, depth);
        }
        let lines: Vec<&str> = body.lines().filter(|l| KILL_WORD.is_match(l) && !comment(l)).collect();
        if g.guard && lines.iter().any(|l| LIFE.is_match(l) || WIDE_KILL.is_match(l)) {
            return Some(Kind::Lifeline);
        }
        if !lines.is_empty() || touches_plop(g, &body) || ADMIN_WORD.is_match(&body) {
            return Some(Kind::System);
        }
        return (fresh && RM_WORD.is_match(&body)).then_some(Kind::Delete);
    }
    let kills: Vec<&str> = body.lines().filter(|l| CODE_KILL.is_match(l) && !comment(l) && !JUST_LOOK.is_match(l)).collect();
    if g.guard && (QUIT_SCRIPT.is_match(&body) || kills.iter().any(|l| LIFE.is_match(l) || WIDE_KILL.is_match(l))) {
        return Some(Kind::Lifeline);
    }
    if !kills.is_empty() || touches_plop(g, &body) {
        return Some(Kind::System);
    }
    (fresh && body.lines().any(|l| !comment(l) && (DEL_CODE.is_match(l) || Regex::new(r"(^|[\s;&|(`'\x22])(rm|del|rd)\s+[-/]").is_ok_and(|r| r.is_match(l)))))
        .then_some(Kind::Delete)
}

fn look_shell(g: &Ground, res: &Scan, body: &str, fresh: bool, cwd: &Spot, depth: u8) -> Option<Kind> {
    if life::cuts(g, res, body, false) {
        return Some(Kind::Lifeline);
    }
    const OWN: &[&str] = &["kill", "chmod"];
    let hard = |p: &Prog| progs::has(progs::SYSTEM, &p.name) && !OWN.contains(&p.name.as_str()) && !progs::reads(p);
    if res.progs.iter().any(hard) || !g.guard && res.progs.iter().any(|p| p.name == "kill") || touches_plop(g, body) {
        return Some(Kind::System);
    }
    if fresh && res.progs.iter().any(|p| progs::has(progs::DELETE, &p.name)) {
        return Some(Kind::Delete);
    }
    // 스크립트가 부르는 스크립트까지 한 겹 더 본다
    if depth == 0 {
        return files(g, res, cwd).iter().find_map(|p| look(g, p, cwd, depth + 1));
    }
    None
}

fn comment(l: &str) -> bool {
    let l = l.trim_start();
    l.starts_with('#') || l.starts_with("//") || l.to_lowercase().starts_with("rem ") || l.starts_with("::")
}

fn touches_plop(g: &Ground, body: &str) -> bool {
    let (data, code) = g.plop_text(body);
    g.self_hit(body) || data || code
}

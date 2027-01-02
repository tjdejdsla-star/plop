//! 명령이 돌리는 스크립트 파일의 속을 본다. 파일로 써서 돌려도 지우기와 끄기가 지나가지 않게.
use super::command::{classify, Desk};
use super::kinds::Kind;
use super::life;
use super::look::{self, Close};
use super::place::{Ground, Spot};
use super::runs::{self, body_of, files, shell_of, Script};
use super::shell::progs;
use super::shell::{scan, Prog, Scan, Shell};
use super::words::*;
use super::{code, real};
use crate::site::git::git;
use crate::site::rec;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

/// 이 시간 안에 고친 스크립트는 AI 가 방금 쓴 것으로 보고 지우기까지 살핀다.
const FRESH: Duration = Duration::from_secs(24 * 3600);

static CODE_KILL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)os\.kill\(|os\.killpg\(|process\.kill\(|\b(pkill|killall|taskkill|Stop-Process|TerminateProcess)\b|["'\[(,]\s*["']?kill["']?\s*[,\s]\s*["'-]"#,
    )
    .unwrap()
});
static JUST_LOOK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"os\.kill\([^)]*(\([^)]*\))?[^)]*,\s*0\s*\)").unwrap());
static WIDE_KILL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bkill\s+(-\S+\s+)*-1\b|\bpkill\s+-[uU]\b|\b(shutdown|reboot|halt)\b\s+[-/]|Stop-Computer|Restart-Computer").unwrap());

/// 스크립트들이 하는 조심스러운 일: 보관소, 끄기, 지우기(방금 쓴 것만), 그리고 다른 프로그램을 끄거나 plop 자신과 시스템을 건드리는 것.
pub fn inside(d: &Desk, res: &Scan, text: &str) -> Vec<Kind> {
    let Some(near) = &d.close else { return files(d.g, res, d.cwd).iter().filter_map(|p| look(d.g, p, d.cwd, 0)).collect() };
    let mut out: Vec<Kind> = runs::opened(d.g, res, d.cwd, text).iter().filter_map(|s| look_near(d, near, s)).collect();
    if look::veiled(Some(res), text) && runs::unread(d.g, res, d.cwd, text) {
        out.push(Kind::Delete);
    }
    out
}

/// 이 일이 쓴 글인가. 방금 뜬 작업 자리의 파일은 고친 때가 모두 방금이라 때만으로는 모른다(older).
fn ours(s: &Script, near: &Close) -> bool {
    let at = || std::fs::metadata(&s.path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    s.laid || at().is_none_or(|t| t.as_secs_f64() >= near.since())
}

/// 이 파일의 지우기가 일을 시작하기 전부터 원본에 있던 것인가: 그때의 글과 같거나, 그 뒤에 더한 줄은 지우지 않는다.
/// 커밋 날짜는 AI 가 지어낼 수 있어, 자리를 뜰 때 plop 이 적어 둔 커밋(base)에서만 거슬러 본다.
fn older(path: &Path, body: &str, near: &Close, kind: Kind) -> bool {
    let Some(j) = near.job.and_then(|j| near.store.job(j)) else { return false };
    let path = PathBuf::from(real(&path.to_string_lossy()));
    let old = rec::load(rec::owner(&j)).sites.iter().filter(|s| !s.base.is_empty()).find_map(|s| {
        let name = path.strip_prefix(real(&s.dir.to_string_lossy())).ok()?.to_string_lossy().replace('\\', "/");
        let git = git(&s.origin).at_home();
        let rev = git.word(&["rev-list", "-1", &format!("--min-age={}", near.since() as i64), &s.base, "--", &format!(":(top,literal){name}")])?;
        git.text(&["cat-file", "blob", &format!("{rev}:{name}")])
    });
    let Some(old) = old else { return false };
    // 파일 이름을 변수에 담고 다른 줄에서 열 수 있어, 인증 정보는 글 전체가 같아야 한다.
    if kind == Kind::Secret {
        return old == body.trim_end();
    }
    let had: std::collections::HashSet<&str> = old.lines().map(str::trim).collect();
    let new: Vec<&str> = body.lines().map(str::trim).filter(|l| !had.contains(l)).collect();
    new.iter().all(|l| !code::rubs(l) && !RM_WORD.is_match(l) && !VEIL.is_match(l)) && !vault(&new.join("\n"))
}

/// 전부터 있던 스크립트라도 앱을 TestFlight·App Store 에 올리거나 기기·응용 프로그램 폴더에 설치하면 확인을 받는다.
pub(super) fn deploys_app(body: &str, res: Option<&Scan>) -> bool {
    if res.is_some_and(|r| r.progs.iter().any(|p| super::command::app_ship(p) || super::command::puts_out(p, true))) {
        return true;
    }
    static APP_DEST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:/Applications|\$HOME/Applications|~/Applications|/Users/[^/\s"']+/Applications)(?:/[^/\n"';|&]+\.app(?:\b|/|$)|(?:/|["'\s]|$))"#)
            .unwrap()
    });
    static XCODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)/Applications/Xcode[^/\s]*\.app\b").unwrap());
    static PUTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:rsync|cp|ditto|mv|install)\b").unwrap());
    static HAS_APP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.app(?:\b|/|$)").unwrap());
    // 브라우저 시험의 실행 파일은 설치 대상이 아니다. 화면의 'install' 문구와
    // 합쳐서 설치로 오인하지 않되, 같은 줄에 있는 별도 복사·설치 경로는 계속 본다.
    static BROWSER_EXE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(\b(?:chromium|webkit|firefox)\.launch\(\s*\{\s*(?:headless\s*:\s*(?:true|false)\s*,\s*)?"#,
            r#"executablePath\s*:\s*(?:process\.env\.\w+\s*\|\|\s*)?)"#,
            r#"["']/Applications/[^/"'\r\n]+\.app/Contents/MacOS/[^/"'\r\n]+["']"#,
        ))
        .unwrap()
    });
    let body = if res.is_none() && body.contains("executablePath") { BROWSER_EXE.replace_all(body, "$1''") } else { body.into() };
    let mut has_dest = false;
    let mut has_put = false;
    let mut has_app = false;
    for l in body.lines().filter(|l| !comment(l)) {
        let stripped = XCODE.replace_all(l, "");
        has_dest |= APP_DEST.is_match(&stripped);
        has_put |= PUTS.is_match(l);
        has_app |= HAS_APP.is_match(&stripped);
        if has_dest && has_put && has_app {
            return true;
        }
    }
    false
}

pub(super) fn note_target(s: &Script) -> Option<&str> {
    match shell_of(&s.path, &s.body) {
        Some(Shell::Bash) => super::flow::note_target(&s.body),
        None if s.path.extension().is_some_and(|ext| ext == "py") => super::flow::python_note(&s.body),
        _ => None,
    }
}

/// Super: 이 일이 쓴 스크립트는 그 글을 바로 시킨 것과 똑같이 본다. 전부터 있던 것은 사람이 두고 쓰는 도구라,
/// 바깥에서 닿는 길이나 AI 를 끄는 것과 앱 설치·배포만 본다.
fn look_near(d: &Desk, near: &Close, s: &Script) -> Option<Kind> {
    let body = &s.body;
    if near.deep < 2 && ours(s, near) {
        let here = &Desk { cwd: s.here.as_ref().unwrap_or(d.cwd), ..*d };
        if let Some(found) = note_target(s).and_then(|path| super::classify::note(here, path)) {
            return (found.kind >= Kind::Send).then_some(found.kind);
        }
        let found = written(here, near, s);
        if found.is_some_and(|k| {
            k != Kind::Delete && (k != Kind::Secret || shell_of(&s.path, body).is_some())
                || s.laid
                || body_of(&s.path).is_none_or(|raw| !older(&s.path, &raw, near, k))
        }) {
            return found;
        }
        if shell_of(&s.path, body).is_some() {
            return None;
        }
    }
    static OUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\blaunchctl\s+(?:bootout|unload|remove|disable|kill|stop)\b").unwrap());
    let cuts = |l: &str| {
        let other = l.to_lowercase().replace("plop-core", "claude").replace("plop", "");
        (KILL_WORD.is_match(l) || CODE_KILL.is_match(l) || OUT.is_match(l)) && (LIFE.is_match(&other) || WIDE_KILL.is_match(l))
    };
    if d.g.guard && (QUIT_SCRIPT.is_match(body) || body.lines().any(|l| !comment(l) && cuts(l))) {
        return Some(Kind::Lifeline);
    }
    let res = shell_of(&s.path, body).and_then(|sh| scan(sh, body));
    deploys_app(body, res.as_ref()).then_some(Kind::Send)
}

/// 이 일이 쓴 스크립트가 하는 일.
fn written(d: &Desk, near: &Close, s: &Script) -> Option<Kind> {
    if let Some(sh) = shell_of(&s.path, &s.body) {
        let close = Close { deep: near.deep + 1, args: &s.args, ..*near };
        let kind = classify(&Desk { close: Some(close), ..*d }, sh, &s.body).kind;
        return (kind >= Kind::Send).then_some(kind);
    }
    if KEYBOX.is_match(&s.body) {
        return Some(Kind::Keybox);
    }
    let code = s.body.lines().filter(|l| !comment(l)).collect::<Vec<_>>().join("\n");
    if look::script_secret(d, &code) {
        return Some(Kind::Secret);
    }
    (!near.code_clears(d, &code)).then_some(Kind::Delete)
}

/// 스크립트 하나의 속. 자기가 띄운 프로그램만 끄는 것은 따로 치지 않는다.
fn look(g: &Ground, path: &Path, cwd: &Spot, depth: u8) -> Option<Kind> {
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
    if deploys_app(body, Some(res)) {
        return Some(Kind::Send);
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

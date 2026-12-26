//! 일하는 AI 에게 빌려주는 Mac 의 도구: 화면 찍기(appshot.mjs), 창 없는 가상 아이폰(simshot.sh), 새 앱 만들기(newapp).
//!
//! 실행 파일에 담아 와(build.rs) 캐시 폴더에 펼쳐 둔다. 지워지거나 판이 바뀌면 다음 일이 다시 펼친다.
//! 자료 폴더에 두지 않는 까닭: 이름에 빈칸이 있어 따옴표 없는 명령이 깨지고, 그 안을 건드리는 명령은 plop 을 고치는 것으로 보여 물음이 뜬다.
use crate::os::proc;
use crate::prelude::*;
use crate::util::sha256_hex;
use crate::web;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::LazyLock;
use std::time::Duration;

/// 실행 파일에 담긴 이름의 앞머리
const HEAD: &str = "tools/";
/// 옛 plop 의 도구를 적어 두는 설정 칸
pub const OLD: &str = "old_tools";
/// 화면 찍기가 기대는 웹 소켓이 든 판
const NODE: u32 = 22;
const SHUT_LIMIT: Duration = Duration::from_secs(60);

/// 도구가 펼쳐지는 자리. 따로 켠 사본(PLOP_DATA)은 제 자료 폴더에 둬 섞이지 않는다.
pub fn root() -> PathBuf {
    let data = conf::data();
    if data == conf::usual_data() {
        conf::home().join("Library/Caches/plop")
    } else {
        data
    }
}

/// 본체 옆에 함께 두는 작은 프로그램의 자리. var 는 plop 을 짓는 자리에서 쓰는 환경 변수.
pub fn beside(name: &str, var: &str) -> Option<PathBuf> {
    let given = std::env::var_os(var).map(PathBuf::from);
    let here = || Some(std::env::current_exe().ok()?.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX)));
    given.or_else(here).filter(|p| p.is_file())
}

fn all() -> impl Iterator<Item = &'static str> {
    web::ASSETS.iter().map(|a| a.name).filter(|n| n.starts_with(HEAD))
}

/// 도구가 다 있나. 없거나 다르면 펼친다. Mac 의 프로그램을 부르는 것이라 다른 컴퓨터에서는 늘 false.
pub fn placed() -> bool {
    cfg!(target_os = "macos") && lay(&root())
}

/// 화면 찍기를 쓸 수 있나.
pub fn shoots() -> bool {
    static NEW: AtomicBool = AtomicBool::new(false);
    if !NEW.load(Relaxed) {
        let said = proc::find("node", &[]).and_then(|node| proc::output(Command::new(node).arg("-v"), None, Duration::from_secs(5)).ok());
        NEW.store(said.is_some_and(|o| is_new(&o.out)), Relaxed); // 새로 깔 수 있으니 된다는 것만 기억한다
    }
    NEW.load(Relaxed) && placed()
}

/// `node -v` 의 답(v24.1.0).
fn is_new(said: &str) -> bool {
    said.trim().trim_start_matches('v').split('.').next().and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n >= NODE)
}

fn lay(root: &Path) -> bool {
    all().all(|name| {
        let (at, text) = (root.join(name), web::text(name).unwrap_or_default());
        std::fs::read_to_string(&at).is_ok_and(|now| now == text) || write_file(&at, text.as_bytes()).is_ok()
    })
}

/// plop 이 펼친 그대로의 도구인가. 고쳐 둔 것은 남의 스크립트로 본다.
pub fn ours(path: &Path) -> bool {
    let name = path.strip_prefix(root()).ok().map(|p| p.to_string_lossy().into_owned());
    let text = name.filter(|n| n.starts_with(HEAD)).and_then(|n| web::text(&n));
    text.is_some_and(|t| std::fs::read_to_string(path).is_ok_and(|now| now == t)) || was_ours(path)
}

/// 옛 plop 의 도구가 옮겨 올 때 그대로인가. 이어 하는 대화의 AI 는 옛 자리를 기억해 부른다.
fn was_ours(path: &Path) -> bool {
    let print = conf::get()[OLD][path.to_string_lossy().as_ref()].as_str().map(String::from);
    print.is_some_and(|p| std::fs::read(path).is_ok_and(|now| sha256_hex(&now) == p))
}

/// 옛 plop 의 폴더에 있는 같은 이름의 도구들과 그 속의 지문. 옮겨 올 때 설정의 OLD 칸에 적는다.
pub fn prints(old: &Path) -> Value {
    all()
        .filter_map(|n| Some((old.join(n).to_string_lossy().into_owned(), json!(sha256_hex(&std::fs::read(old.join(n)).ok()?)))))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

// ---------------------------------------------------------------- 일마다
/// 찍은 화면의 콘솔 오류
fn console(jid: i64) -> PathBuf {
    root().join("shots/console").join(format!("{jid}.txt"))
}

/// 이 일이 켠 가상 아이폰
fn sims() -> PathBuf {
    root().join("sims")
}

/// 새 앱 만들기의 설정(앱을 둘 폴더, 이름표의 앞머리, 웹 앱을 올릴 폴더).
pub fn newapp() -> PathBuf {
    conf::data().join("newapp.env")
}

/// 웹 앱을 올릴 폴더. 여기 두면 곧바로 주소로 열린다.
pub fn web_dir() -> Option<PathBuf> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)^\s*(?:export\s+)?WEB_DIR=["']?([^"'\n]+)"#).unwrap());
    let text = std::fs::read_to_string(newapp()).ok()?;
    let dir = LINE.captures(&text)?[1].trim().replace("$HOME", "~");
    Some(dir.strip_prefix("~/").map_or_else(|| PathBuf::from(&dir), |rest| conf::home().join(rest)))
}

/// 일에 줄 환경 변수.
pub fn env(jid: i64) -> Vec<(String, String)> {
    if !cfg!(target_os = "macos") {
        return vec![];
    }
    let _ = std::fs::create_dir_all(sims());
    [("PLOP_SHOTS", root().join("shots")), ("PLOP_SIM_LOG", sims().join(format!("{jid}.txt"))), ("NEWAPP_CONFIG", newapp())]
        .map(|(k, v)| (k.to_string(), v.to_string_lossy().into_owned()))
        .to_vec()
}

/// 이 일이 찍은 화면에서 난 오류를 한 줄로. 한 번 읽으면 치운다.
pub fn told(jid: i64) -> Option<String> {
    let at = console(jid);
    let text = std::fs::read_to_string(&at).ok()?;
    let _ = std::fs::remove_file(at);
    let mut lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.dedup();
    let kind = if lines.iter().any(|l| l.starts_with("네트워크")) { "콘솔·네트워크 오류" } else { "콘솔 오류" };
    Some(format!("화면 {kind} {}개: {}", lines.len(), head(lines.first()?, 160)))
}

/// 끝난 일이 켜 둔 가상 아이폰을 끈다. 켜 둔 채면 CPU 와 메모리를 계속 쓴다.
fn rest(app: &A) {
    for f in std::fs::read_dir(sims()).into_iter().flatten().flatten() {
        let (at, name) = (f.path(), f.file_name());
        let jid = name.to_str().and_then(|n| n.strip_suffix(".txt")?.parse().ok());
        let busy = jid.and_then(|id| app.store.job(id)).is_some_and(|j| ["queued", "running"].contains(&j.s("status")));
        if busy {
            continue;
        }
        let on = std::fs::read_to_string(&at).unwrap_or_default();
        for id in on.lines().map(str::trim).filter(|id| is_id(id)) {
            let _ = proc::output(Command::new("/usr/bin/xcrun").args(["simctl", "shutdown", id]), None, SHUT_LIMIT);
        }
        let _ = std::fs::remove_file(at);
    }
}

fn is_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub const PIECE: Piece = Piece {
    name: "toolkit",
    every: 30,
    tick: |app| {
        if cfg!(target_os = "macos") {
            rest(app);
        }
    },
    ..Piece::NONE
};

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testing::{without_english, Plop};

    #[test]
    fn a_tool_is_laid_out_again_when_it_is_gone_or_changed() {
        crate::temp::data("toolkit");
        let (root, shot) = (root(), root().join("tools/appshot.mjs"));
        assert!(root == conf::data() && lay(&root) && all().count() > 5);
        for name in ["simshot.sh", "capture/clip.swift", "newapp/newapp.sh", "newapp/README.md"] {
            assert!(root.join(HEAD).join(name).is_file(), "{name}");
        }
        assert!(ours(&shot) && !ours(&root.join("tools/none.sh")) && !ours(Path::new("/tmp/appshot.mjs")));
        std::fs::write(&shot, "process.exit()").unwrap();
        assert!(!ours(&shot));
        assert!(lay(&root) && ours(&shot));
    }

    #[test]
    fn a_tool_that_cannot_work_in_the_sandbox_of_codex_says_how_to_call_it_again() {
        crate::temp::data("toolkit");
        assert!(lay(&root()));
        for (program, tool, args) in
            [("node", "appshot.mjs", ["보기", "a.html"]), ("bash", "simshot.sh", ["shot", "x"]), ("bash", "newapp/newapp.sh", ["shot", "."])]
        {
            let Some(program) = proc::find(program, &[]) else { continue };
            let mut call = Command::new(program);
            call.arg(root().join(HEAD).join(tool)).args(args).envs([("CODEX_SANDBOX", "seatbelt"), ("BUNDLE_PREFIX", "app.test")]);
            let said = proc::output(&mut call, None, SHUT_LIMIT).unwrap();
            assert!(!said.ok() && (said.out + &said.err).contains("require_escalated"), "{tool}");
        }
    }

    #[test]
    fn node_must_carry_its_own_web_socket() {
        assert!(is_new("v24.1.0\n") && is_new("v22.0.0") && !is_new("v20.11.1") && !is_new(""));
    }

    #[test]
    fn errors_on_the_screens_a_job_shot_are_told_once() {
        crate::temp::data("toolkit");
        let at = console(7);
        assert_eq!(told(7), None);
        write_file(&at, "TypeError: a is null (첫 화면)\n네트워크 404 http://x/y.js (첫 화면)\n".as_bytes()).unwrap();
        assert_eq!(told(7).as_deref(), Some("화면 콘솔·네트워크 오류 2개: TypeError: a is null (첫 화면)"));
        assert_eq!(told(7), None);
        assert!(without_english(["고쳤어요.\n화면 콘솔 오류 2개: x", "고쳤어요.\n화면 콘솔·네트워크 오류 2개: x"]).is_empty());
        write_file(&at, b"").unwrap();
        assert_eq!(told(7), None);
    }

    #[test]
    fn a_phone_is_put_to_rest_only_after_the_job_that_woke_it() {
        crate::temp::data("toolkit");
        let plop = Plop::new();
        std::fs::create_dir_all(sims()).unwrap();
        let at = |status: &str| {
            let id = plop.app.store.ins("INSERT INTO jobs(title,status) VALUES('앱',?)", [status]);
            let at = sims().join(format!("{id}.txt"));
            std::fs::write(&at, "없는 기기\n").unwrap();
            at
        };
        let (runs, ended) = (at("running"), at("done"));
        rest(&plop.app);
        assert!(runs.exists() && !ended.exists());
        assert!(is_id("0A1B2C3D-0000-1111-2222-333344445555") && !is_id("booted") && !is_id("all; rm"));
    }
}

//! GitHub 프로그램(gh) 부르기, 깔렸는지와 로그인돼 있는지, 깔기와 로그인(server/gitpr.py 의 gh_check·gh_install·gh_login).
use super::remote;
use crate::diag::{self, Problem};
use crate::os::proc::{self, Output};
use crate::prelude::*;
use crate::site::rec;
use parking_lot::Mutex;
use regex::Regex;
use std::io::{BufRead, BufReader, Read};
use std::net::ToSocketAddrs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, LazyLock};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(90);
/// 읽기만 하는 물음은 이만큼만 기다린다. 일을 시작하는 길에서도 묻는다
const READ: Duration = Duration::from_secs(30);
const FRESH: Duration = Duration::from_secs(600);
/// 저장소를 찾으려고 보는 지난 일의 수
const JOBS: usize = 60;
/// 로그인 코드가 나오기를 기다리는 동안과, 사람이 그 코드를 넣기를 gh 가 기다리는 동안
const CODE: Duration = Duration::from_secs(20);
const LOGIN: Duration = Duration::from_secs(900);
/// 되던 로그인이 풀렸다고 알리는 줄(diag)
const LOST: &str = "login:gh";
const HOW: [(&str, &str, &str); 2] = [
    ("install", pc!("GitHub 프로그램(gh)이 이 PC 에 없어요. 설치하고 로그인하면 PR 을 여기서 바로 만들 수 있어요."), GET.show),
    ("login", "gh 로 GitHub 에 로그인하면 PR 을 여기서 바로 만들 수 있어요.", "gh auth login"),
];

/// gh 를 까는 프로그램.
struct Get {
    by: &'static str,
    args: &'static [&'static str],
    show: &'static str,
    none: &'static str,
    started: &'static str,
}
#[cfg(target_os = "macos")]
const GET: Get = Get {
    by: "brew",
    args: &["install", "gh"],
    show: "brew install gh",
    none: "Homebrew 가 없어서 깔 수 없어요. https://cli.github.com 에서 받아 주세요.",
    started: "gh 를 설치하고 있어요.",
};
#[cfg(not(target_os = "macos"))]
const GET: Get = Get {
    by: "winget",
    args: &["install", "--id", "GitHub.cli", "--exact", "--source", "winget", "--accept-package-agreements", "--accept-source-agreements"],
    show: "winget install GitHub.cli",
    none: "winget 이 없어서 깔 수 없어요. https://cli.github.com 에서 받아 주세요.",
    started: "gh 를 설치하고 있어요. Windows 가 설치를 허용할지 물으면 허용해 주세요.",
};
static ONE_TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Z0-9]{4}-[A-Z0-9]{4})\b").unwrap());

#[derive(Default)]
pub struct Gh {
    /// 시험에서 끼우는 가짜
    pub program: Mutex<Option<PathBuf>>,
    seen: Mutex<Option<(Instant, Value)>>,
    busy: AtomicBool,
    /// 사람이 넣기를 기다리는 로그인 코드
    code: Mutex<Option<String>>,
}

pub fn program(app: &A) -> Option<PathBuf> {
    if let Some(fake) = app.of::<Gh>().program.lock().clone() {
        return Some(fake);
    }
    let name = std::env::var("PLOP_GH").unwrap_or("gh".into());
    proc::find(&name, &["C:/Program Files/GitHub CLI".into()])
}

fn command(gh: PathBuf) -> Command {
    let mut c = Command::new(gh);
    c.env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").env("NO_COLOR", "1");
    c
}

/// 한 번 부른다. 긴 글(input)은 표준 입력으로 준다.
pub fn run(app: &A, args: &[&str], input: Option<&str>) -> Output {
    call(app, args, input, LIMIT)
}

/// 사람이 기다리는 카드에 덧붙일 말이라 늦으면 그만두는 물음.
pub fn quick(app: &A, args: &[&str]) -> Output {
    call(app, args, None, Duration::from_secs(3))
}

fn call(app: &A, args: &[&str], input: Option<&str>, limit: Duration) -> Output {
    let failed = |err: String| Output { code: -1, out: String::new(), err };
    match program(app) {
        Some(gh) => proc::output(command(gh).args(args), input.map(str::as_bytes), limit).unwrap_or_else(|e| failed(e.to_string())),
        None => failed(HOW[0].1.into()),
    }
}

/// JSON 으로 답하는 것을 묻는다.
pub fn ask(app: &A, args: &[&str]) -> Result<Value, String> {
    let o = call(app, args, None, READ);
    if o.ok() {
        serde_json::from_str(o.out.trim()).map_err(|_| "gh 의 답을 읽지 못했어요".into())
    } else {
        Err(why(&o))
    }
}

/// 안 된 까닭 한 줄.
pub fn why(o: &Output) -> String {
    let said = if o.err.trim().is_empty() { &o.out } else { &o.err };
    match head(&one_line(said), 300) {
        s if s.is_empty() => "gh 가 이유를 알려 주지 않았어요".into(),
        s => s,
    }
}

fn check(app: &A) -> Value {
    let said = program(app).map(|_| run(app, &["auth", "status"], None));
    let state = match &said {
        None => "install",
        Some(o) if o.ok() => "ready",
        Some(_) => "login",
    };
    match said.is_some_and(|o| lost(&o)) && online() {
        true => tell(app),
        false => diag::clear(app, LOST),
    }
    let user = if state == "ready" { run(app, &["api", "user", "--jq", ".login"], None).out.trim().to_string() } else { String::new() };
    let mut out = json!({"state": state, "user": user});
    if let Some((_, say, command)) = HOW.iter().find(|(s, ..)| *s == state) {
        out["say"] = json!(say);
        out["command"] = json!(command);
    }
    out
}

/// 되던 로그인이 풀렸나. 한 번도 로그인하지 않은 것은 아니다.
fn lost(o: &Output) -> bool {
    !o.ok() && [&o.out, &o.err].iter().any(|t| t.contains("is invalid"))
}

/// gh 는 인터넷이 끊겨 묻지 못한 것도 풀렸다고 한다.
fn online() -> bool {
    ("github.com", 443).to_socket_addrs().is_ok()
}

/// 풀렸다고 알린다. 단추를 누른 뒤에는 그 자리에서 코드를 보인다(폰에서 눌렀을 수도 있다).
fn tell(app: &A) {
    let say = match &*app.of::<Gh>().code.lock() {
        Some(code) => format!("github.com/login/device 를 열고 {code} 를 넣어 주세요."),
        None => "GitHub 로그인이 풀렸어요. PR 만들기와 빌드 실패 알림이 멈춰 있어요.".into(),
    };
    let again = |app: &A| login(app).inspect(|_| tell(app));
    diag::raise(app, Problem { id: LOST.into(), kind: "link", name: "GitHub".into(), say, fix: Some(("로그인", again)) });
}

/// 지금 다시 본다.
pub fn look(app: &A) -> Value {
    let v = check(app);
    *app.of::<Gh>().seen.lock() = Some((Instant::now(), v.clone()));
    v
}

pub fn ready(app: &A) -> bool {
    state(app)["state"] == "ready" || look(app)["state"] == "ready"
}

/// 지난번에 본 것. 오래됐으면 뒤에서 다시 본다(화면을 기다리게 하지 않는다).
pub fn state(app: &A) -> Value {
    let gh = app.of::<Gh>();
    let seen = gh.seen.lock().clone();
    if seen.as_ref().is_none_or(|(at, _)| at.elapsed() > FRESH) && !gh.busy.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        std::thread::spawn(move || {
            look(&app);
            app.of::<Gh>().busy.store(false, Ordering::SeqCst);
        });
    }
    seen.map_or_else(|| json!({"state": "install", "user": ""}), |(_, v)| v)
}

/// GitHub 이 한 시간에 받아 주는 물음이 얼마나 남았나.
fn rate(app: &A) -> String {
    let v = ask(app, &["api", "rate_limit"]).unwrap_or_default();
    let core = &v["resources"]["core"];
    let (Some(left), Some(all)) = (core["remaining"].as_i64(), core["limit"].as_i64()) else { return String::new() };
    let when = core["reset"].as_f64().map(|t| format!(" · {}에 다시 차요", hm(t))).unwrap_or_default();
    format!("남은 한도 {left}/{all}{when}")
}

/// GET /gh, ?repos=1 이면 이 컴퓨터가 아는 폴더 가운데 GitHub 저장소도.
pub fn show(app: &A, rq: &Rq) -> Res {
    let mut v = look(app);
    if rq.q_on("repos") {
        v["repos"] = json!(repos(app));
    }
    v["rate"] = json!(if v["state"] == "ready" { rate(app) } else { String::new() });
    Ok(v.into())
}

/// 이 컴퓨터가 아는 폴더 가운데 GitHub 저장소.
pub fn repos(app: &A) -> Vec<Value> {
    let known = app.store.get("folders:choices:v1");
    let picked = known.as_object().into_iter().flatten().map(|(_, f)| PathBuf::from(st(&f["path"])));
    let worked = rec::jobs().into_iter().take(JOBS).flat_map(|j| rec::load(j).sites.into_iter().map(|s| s.origin));
    let mut out: Vec<Value> = vec![];
    for dir in picked.chain(worked).filter(|d| d.is_dir()) {
        let Some(r) = remote::of(&dir).filter(remote::Remote::github) else { continue };
        if out.iter().all(|o| o["repo"] != r.path) {
            out.push(json!({"repo": r.path, "name": dir.file_name().map(|n| n.to_string_lossy())}));
        }
    }
    out
}

fn logout(app: &A) -> Res {
    let user = st(&look(app)["user"]).to_string();
    let mut args = vec!["auth", "logout", "--hostname", "github.com"];
    if !user.is_empty() {
        args.extend(["--user", &user]);
    }
    let o = run(app, &args, None);
    look(app);
    app.store.changed();
    if o.ok() {
        Ok(json!({"ok": true, "say": "GitHub 연결을 끊었어요."}).into())
    } else {
        bad(409, format!("연결을 끊지 못했어요: {}", why(&o)))
    }
}

pub fn setup(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    super::confirmed(&d, "gh 설치·로그인")?;
    match st(&d["action"]) {
        "install" => install(app),
        "login" => login(app),
        "logout" => logout(app),
        _ => bad(400, "action 은 install, login, logout 가운데 하나예요."),
    }
}

fn install(app: &A) -> Res {
    if program(app).is_some() {
        return Ok(json!({"ok": true, "started": false, "say": "gh 가 이미 있어요."}).into());
    }
    let Some(by) = proc::find(GET.by, &[]) else { return bad(409, GET.none) };
    let mut c = Command::new(by);
    c.args(GET.args);
    proc::leave(&mut c).map_err(|e| Bad::new(502, format!("설치를 시작하지 못했어요: {e}")))?;
    *app.of::<Gh>().seen.lock() = None;
    Ok(json!({"ok": true, "started": true, "say": GET.started}).into())
}

/// 브라우저는 열지 않고 주소와 코드만 준다. 폰에서 눌렀을 수도 있다. 사람이 코드를 넣으면 gh 가 뒤에서 마친다.
fn login(app: &A) -> Res {
    let Some(gh) = program(app) else { return bad(409, "gh 가 없어요. 먼저 설치해 주세요.") };
    let nothing = if cfg!(windows) { "cmd /c rem" } else { "true" };
    let mut c = command(gh);
    c.args(["auth", "login", "--web", "--hostname", "github.com", "--git-protocol", "https"]).env("GH_BROWSER", nothing).env("BROWSER", nothing);
    let mut p = proc::spawn(c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped())).map_err(|e| Bad::new(502, e.to_string()))?;
    let said = p.child.stderr.take();
    let (tell, code) = mpsc::channel();
    let gh = app.of::<Gh>();
    let app = app.clone();
    std::thread::spawn(move || {
        read_code(said, &tell);
        p.wait(LOGIN);
        *app.of::<Gh>().code.lock() = None;
        look(&app);
        app.store.changed();
    });
    match code.recv_timeout(CODE) {
        Ok(code) => {
            *gh.code.lock() = Some(code.clone());
            Ok(json!({"ok": true, "code": code, "url": "https://github.com/login/device", "say": "주소를 열고 코드를 넣어 주세요."}).into())
        }
        Err(_) => bad(502, "로그인 코드를 받지 못했어요. 잠시 뒤 다시 해 주세요."),
    }
}

/// gh 가 낸 글에서 코드를 찾아 건네고, 나머지는 읽어 버린다(읽지 않으면 gh 가 멈춘다).
fn read_code(said: Option<impl Read>, tell: &mpsc::Sender<String>) {
    for line in said.into_iter().flat_map(|s| BufReader::new(s).lines()).map_while(Result::ok) {
        if let Some(m) = ONE_TIME.captures(&line) {
            let _ = tell.send(m[1].to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_login_that_worked_before_is_lost() {
        let said = |code, err: &str| lost(&Output { code, out: String::new(), err: err.into() });
        assert!(said(1, "github.com\n  X Failed to log in to github.com account lee (keyring)\n  - The token in keyring is invalid."));
        assert!(!said(1, "You are not logged into any GitHub hosts. To log in, run: gh auth login"));
        assert!(!said(0, "✓ Logged in to github.com account lee (keyring)"));
    }

    #[test]
    fn the_code_is_found_in_what_gh_says() {
        let (tell, code) = mpsc::channel();
        read_code(
            Some("\n! First copy your one-time code: 1A2B-3C4D\nOpen this URL to continue in your web browser: https://github.com/login/device\n".as_bytes()),
            &tell,
        );
        assert_eq!(code.try_iter().collect::<Vec<_>>(), ["1A2B-3C4D"]);
    }
}

//! 연결 단추: 터미널 없이 공식 설치와 로그인을 plop 이 시작한다(server/detect.py 의 connect).
//! 로그인은 그 회사가 여는 브라우저 창에서 사용자가 누른다. plop 은 계정이나 암호를 보지 않는다.
use super::find::{self, Program};
use super::link::{self, Busy, Links, Maker};
use super::warm;
use crate::app::{App, A};
use crate::http::{bad, Bad};
use crate::os::proc::{self, Proc};
use crate::util::{one_line, tail, token};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const INSTALL: Duration = Duration::from_secs(15 * 60);
/// 브라우저에서 로그인하기를 기다리는 시간.
const LOGIN: Duration = Duration::from_secs(15 * 60);

/// 뒤에서 시작하고 바로 돌아온다. 이미 하는 중이면 그대로 둔다.
pub fn begin(app: &A, id: &str, what: &str) -> Result<Value, Bad> {
    let Some(m) = link::maker(id) else { return bad(400, "연결할 수 없는 AI 예요.") };
    let what = match what {
        "install" => "install",
        "login" | "open" => "login",
        _ => return bad(400, "do 는 install, login, open 가운데 하나예요."),
    };
    {
        let links = app.of::<Links>();
        let mut busy = links.busy.lock();
        if !busy.get(id).is_some_and(|b| !b.done) {
            busy.insert(m.id, Busy { what, done: false, note: String::new() });
            let app = app.clone();
            App::thread("AI 연결", move || {
                let (window, note) = run(&app, m, what).map_or_else(|why| (None, why), |w| (w, String::new()));
                warm::close(&app); // 앞 로그인으로 켜 둔 것
                link::scan(&app);
                app.of::<Links>().busy.lock().insert(m.id, Busy { what, done: true, note });
                app.store.changed();
                if let Some(mut w) = window {
                    w.wait(Duration::from_secs(10)); // 브라우저에 "로그인됐어요"를 보여 주고 스스로 끝나게
                }
            });
        }
    }
    app.store.changed();
    Ok(link::state(app))
}

/// 끝까지 한다. 로그인했으면 아직 열려 있는 로그인 프로그램을, 못 하면 화면에 보일 까닭을 준다.
fn run(app: &A, m: &'static Maker, what: &str) -> Result<Option<Proc>, String> {
    if what == "install" {
        install(m)?;
        app.of::<Links>().busy.lock().insert(m.id, Busy { what: "login", done: false, note: String::new() });
        app.store.changed();
    }
    match link::check(m)["state"].as_str() {
        Some("ready") => Ok(None),
        Some("login") => login(app, m, &m.program().ok_or("먼저 설치를 눌러 주세요.")?).map(Some),
        _ => Err("먼저 설치를 눌러 주세요.".into()),
    }
}

/// 회사 문서에 적힌 설치 한 줄을 그대로 돌린다. 끝난 값이 아니라 프로그램이 정말 생겼는지로 안다.
fn install(m: &Maker) -> Result<(), String> {
    let temp = PlainTemp::new();
    for line in m.install[usize::from(!cfg!(windows))] {
        let mut cmd = shell(line);
        cmd.envs(temp.0.iter().flat_map(|t| [("TEMP", t), ("TMP", t)]));
        let said = match proc::output(&mut cmd, None, INSTALL) {
            // 왜 안 됐는지는 설치 스크립트만 안다. 기록에 끝부분을 남긴다
            Ok(o) => format!("끝난 값 {} · {}", o.code, tail(&format!("{}\n{}", o.out.trim(), o.err.trim()), 1500)),
            Err(e) => e.to_string(),
        };
        find::forget();
        crate::note!("{} 설치({}): {said}", m.id, one_line(line));
        if m.program().is_some() {
            return Ok(());
        }
    }
    Err("설치를 끝내지 못했어요. 인터넷 연결을 확인하고 다시 눌러 주세요.".into())
}

fn shell(line: &str) -> Command {
    let (program, options): (_, &[_]) = match cfg!(windows) {
        true => ("powershell.exe", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"]),
        false => ("bash", &["-c"]),
    };
    let mut c = Command::new(program);
    c.args(options).arg(line);
    // PowerShell 7 에서 켠 plop 은 그쪽 모듈 자리를 물려받는다. 그대로 두면 윈도우에 든 PowerShell 5 가 제 명령(Get-FileHash)을 못 찾는다
    c.env_remove("PSModulePath");
    c
}

/// 설치하는 동안만 쓰는 임시 폴더. 윈도우의 tar 는 그 PC 의 글자표에 없는 글자(영어 윈도우의 한글 사용자 이름)가 든 자리를 열지 못한다.
struct PlainTemp(Option<PathBuf>);

impl PlainTemp {
    fn new() -> PlainTemp {
        let shared = std::env::var_os("ProgramData").filter(|_| !std::env::temp_dir().as_os_str().is_ascii());
        PlainTemp(shared.map(|d| Path::new(&d).join(format!("plop-{}", token(16)))).filter(|d| std::fs::create_dir(d).is_ok()))
    }
}

impl Drop for PlainTemp {
    fn drop(&mut self) {
        if let Some(d) = &self.0 {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// 로그인 창을 열고, 끝나거나 시간이 다 될 때까지 지켜본다.
fn login(app: &A, m: &Maker, p: &Program) -> Result<Proc, String> {
    let mut cmd = m.command(p, m.login, &Value::Null);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut window = proc::spawn_opener(&mut cmd).map_err(|e| {
        crate::note!("{} 로그인을 시작하지 못했어요: {e}", m.id);
        "로그인을 시작하지 못했어요. 잠시 뒤 다시 눌러 주세요.".to_string()
    })?;
    let end = Instant::now() + LOGIN;
    while Instant::now() < end && !app.closing() {
        let closed = wait_a_bit(&mut window);
        if link::check(m)["state"] == "ready" {
            return Ok(window);
        }
        if closed {
            break; // 창이 닫혔는데 로그인되지 않았다
        }
    }
    Err("로그인이 아직 안 끝났어요. 다시 누르면 창을 새로 열어요.".into())
}

/// 15초, 또는 로그인 프로그램이 스스로 끝날 때까지. 끝났으면 true.
fn wait_a_bit(p: &mut Proc) -> bool {
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        if !matches!(p.child.try_wait(), Ok(None)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::claude;
    use super::find::Look;
    use super::*;
    use std::sync::OnceLock;

    static PLACE: OnceLock<PathBuf> = OnceLock::new();
    const NAME: &str = "plop-no-such-ai";

    #[test]
    fn the_next_way_is_tried_when_the_first_installs_nothing() {
        let place = PLACE.get_or_init(|| crate::temp::folder("install"));
        let look = Look { name: NAME, env: "PLOP_NO_SUCH_AI", dirs: || PLACE.get().cloned().into_iter().collect(), inside: Vec::new };
        let ways = |lines: &[&'static str]| -> [&'static [&'static str]; 2] { [Vec::leak(lines.to_vec()); 2] };

        let blocked = Maker { look, install: ways(&["exit 3"]), ..claude::MAKER };
        assert!(install(&blocked).unwrap_err().starts_with("설치를 끝내지 못했어요."));

        let put = match cfg!(windows) {
            true => format!("Set-Content '{}' x", place.join(NAME).with_extension("exe").display()),
            false => format!("install -m 755 /dev/null '{}'", place.join(NAME).display()),
        };
        let second = Maker { look, install: ways(&["exit 3", put.leak()]), ..claude::MAKER };
        assert_eq!(install(&second), Ok(()));
    }
}

//! 이 PC 에서 도는 서버와 그 포트(server/ports.py).
//! 거쳐 보기(/ports/share, /p/…)와 /procs 는 화면이 부르지 않아 옮기지 않았다.
//! 사람의 터미널에는 포트를 정해 주지 않는다: 안내서에 적힌 포트(3000 등)로 떠야 찾을 수 있다.
use crate::prelude::*;
use crate::{os, signals, term, work};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant};

/// 일 지시문에 붙이는 말. 번호는 일마다 달라 환경 변수로만 준다.
#[cfg(target_os = "macos")]
pub const NOTE: &str = "\n\n[포트]\n- 개발 서버를 띄울 때는 환경 변수 PORT 에 적힌 번호를 쓴다. plop 이 이 일에 정해 준 빈 포트라, 다른 일이나 사용자가 띄운 서버와 부딪히지 않는다.\n";
#[cfg(not(target_os = "macos"))]
pub const NOTE: &str = "\n\n[포트]\n- 개발 서버를 띄울 때는 환경 변수 PORT(PowerShell 에서는 $env:PORT)에 적힌 번호를 쓴다. plop 이 이 일에 정해 준 빈 포트라, 다른 일이나 사용자가 띄운 서버와 부딪히지 않는다.\n";

/// 끄라고 한 프로그램이 포트를 놓을 때까지.
const LET_GO: Duration = Duration::from_secs(2);

/// 포트를 듣는 프로그램 하나.
struct Listener {
    port: u16,
    pid: u32,
    name: String,
    /// 사람이 알아볼 이름: 도는 폴더
    label: Option<String>,
    job: Option<i64>,
    /// (번호, 이름)
    term: Option<(String, String)>,
}

impl Listener {
    fn mine(&self) -> bool {
        self.job.is_some() || self.term.is_some()
    }

    fn view(&self) -> Value {
        let mut v = json!({"port": self.port, "pid": self.pid, "proc": self.name, "url": format!("http://localhost:{}", self.port), "mine": self.mine()});
        if let Some(l) = &self.label {
            v["label"] = json!(l);
        }
        if let Some(j) = self.job {
            v["job"] = json!(j);
        }
        if let Some((id, title)) = &self.term {
            (v["term"], v["title"]) = (json!(id), json!(title));
        }
        v
    }
}

/// plop 이 띄운 것 먼저, 그다음은 사람이 제 폴더에서 띄운 것. 윈도우와 깔린 앱의 것은 넣지 않는다.
fn listeners(app: &A) -> Vec<Listener> {
    let all = os::processes();
    let open = os::listening();
    let look = |(port, pid): (u16, u32)| {
        let name = all.iter().find(|p| p.pid == pid)?.name.trim_end_matches(".exe").to_string();
        if pid == std::process::id() || name == "plop" {
            return None;
        }
        let label = os::folder(pid).and_then(|dir| label(&dir, &conf::home()));
        let l = Listener { port, pid, name, label, job: work::owner(app, pid), term: term::owner(app, pid) };
        (l.mine() || l.label.is_some()).then_some(l)
    };
    let mut out: Vec<Listener> = open.into_iter().filter_map(look).collect();
    out.sort_by_key(|l| !l.mine());
    out
}

/// 사람이 띄운 것의 이름. 다른 드라이브에 둔 프로젝트도 사람의 것이다.
fn label(dir: &Path, home: &Path) -> Option<String> {
    const INSTALLED: [&str; 4] = ["windows", "program files", "program files (x86)", "programdata"];
    if dir.starts_with(home) {
        return signals::name_of(dir, home);
    }
    // 보기 plop 에는 이 컴퓨터에서 정말 도는 것이 보이거나 거기서 꺼지지 않게 한다
    if cfg!(feature = "practice") {
        return None;
    }
    if cfg!(target_os = "macos") {
        // 사람의 것은 홈과 따로 꽂은 디스크에만 있다: /Volumes/외장/가게
        let disk = dir.ancestors().find(|a| a.parent() == Some(Path::new("/Volumes")))?;
        return signals::name_of(dir, disk);
    }
    let drive = dir.ancestors().last()?;
    let first = dir.strip_prefix(drive).ok()?.components().next()?.as_os_str().to_string_lossy().to_lowercase();
    if INSTALLED.contains(&first.as_str()) {
        return None;
    }
    signals::name_of(dir, drive)
}

/// 화면이 이름을 보이고 물은 바로 그 프로그램만 끈다. 그사이 다른 것이 그 포트를 잡았으면 끄지 않는다.
fn kill(app: &A, rq: &Rq) -> Res {
    let v = rq.json()?;
    let (Some(port), Some(pid)) = (v["port"].as_u64(), v["pid"].as_u64()) else { return bad(400, "port 와 pid 는 숫자예요.") };
    let Some(l) = listeners(app).into_iter().find(|l| u64::from(l.port) == port) else {
        return bad(404, "그 포트를 쓰는 프로그램이 없어요.");
    };
    if u64::from(l.pid) != pid {
        return bad(409, "그 포트를 쓰는 프로그램이 바뀌었어요. 다시 확인해 주세요.");
    }
    os::end(l.pid).map_err(|e| Bad::new(403, format!("프로그램을 끄지 못했어요: {e}")))?;
    let began = Instant::now();
    while began.elapsed() < LET_GO && os::listening().contains(&(l.port, l.pid)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(json!({"ok": true, "port": l.port, "pid": l.pid}).into())
}

/// 일마다 다른 빈 포트. 번호로 정하므로 이어서 시켜도 같은 주소다.
pub fn env(jid: i64) -> Vec<(String, String)> {
    const FIRST: i64 = 20000;
    const ROOM: i64 = 10000;
    /// 스스로 옆 번호로 옮겨 가는 서버(vite 등)가 다음 일의 포트를 잡지 않게 띄운다
    const APART: i64 = 10;
    let used = os::listening();
    // 윈도우가 따로 잡아 둔 번호(Hyper-V, WSL)는 듣는 것이 없어도 열리지 않아 직접 열어 본다
    let free = |p: &u16| !used.iter().any(|(port, _)| port == p) && TcpListener::bind(("127.0.0.1", *p)).is_ok();
    let port = (0..ROOM / APART).map(|n| (FIRST + (jid + n) * APART % ROOM) as u16).find(free);
    port.map(|p| ["PORT", "PLOP_PORT"].map(|k| (k.to_string(), p.to_string())).to_vec()).unwrap_or_default()
}

pub const PIECE: Piece = Piece {
    name: "ports",
    routes: |r| {
        r.get("/ports", |app, _| Ok(json!({"ports": listeners(app).iter().map(Listener::view).collect::<Vec<_>>()}).into()));
        r.post("/ports/kill", kill);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{without_english, Plop};
    use std::io::BufRead;
    use std::process::{Command, Stdio};

    #[test]
    fn a_job_keeps_its_port_and_neighbours_do_not_touch() {
        let port = |jid| env(jid)[0].1.parse::<i64>().unwrap();
        assert_eq!(port(7), port(7));
        assert!((port(7) - port(8)).abs() >= 10, "{} {}", port(7), port(8));
        let _taken = TcpListener::bind(("127.0.0.1", port(9) as u16)).unwrap();
        assert_ne!(port(9), 20090);
    }

    #[test]
    fn only_programs_a_person_started_get_a_name() {
        let home = Path::new(if cfg!(windows) { r"C:\Users\민지" } else { "/home/민지" });
        let at = |rest: &str| label(&home.join(rest), home);
        assert_eq!(at("일/가게/web").as_deref(), Some("가게"));
        assert_eq!(at("AppData/Local/Spotify"), None);
        if cfg!(windows) {
            assert_eq!(label(Path::new(r"D:\일\가게"), home).as_deref(), Some("가게"));
            assert_eq!(label(Path::new(r"C:\Windows\System32"), home), None);
            assert_eq!(label(Path::new(r"C:\Program Files (x86)\Steam"), home), None);
        }
    }

    /// 다른 프로그램이 되어 포트 하나를 듣는다. 아래 시험이 이 시험 하나만 골라 따로 띄운다.
    #[test]
    #[ignore = "아래 시험이 따로 띄운다"]
    fn a_server() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("\n포트 {}", l.local_addr().unwrap().port());
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn a_program_is_ended_only_when_it_is_the_one_shown() {
        let plop = Plop::new();
        let dir = conf::home().join(format!("plop-가게-{}", token(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let mut server = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture", "ports::tests::a_server"])
            .current_dir(&dir)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let said = std::io::BufReader::new(server.stdout.take().unwrap()).lines().map_while(Result::ok);
        let port: u64 = said.filter_map(|l| l.split_once("포트 ")?.1.parse().ok()).next().unwrap();
        let shown = plop.call("GET", "/ports", Value::Null).unwrap();
        let row = shown["ports"].as_array().unwrap().iter().find(|r| r["port"] == port).cloned().unwrap();
        assert_eq!((&row["pid"], &row["mine"], &row["label"]), (&json!(server.id()), &json!(false), &json!(dir.file_name().unwrap().to_string_lossy())));
        assert_eq!(plop.call("POST", "/ports/kill", json!({"port": port, "pid": server.id() + 1})), Err(409));
        assert!(server.try_wait().unwrap().is_none());
        plop.call("POST", "/ports/kill", json!({"port": port, "pid": server.id()})).unwrap();
        server.wait().unwrap();
        assert_eq!(plop.call("POST", "/ports/kill", json!({"port": port, "pid": server.id()})), Err(404));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refusals_have_english() {
        let said = [
            "port 와 pid 는 숫자예요.",
            "그 포트를 쓰는 프로그램이 없어요.",
            "그 포트를 쓰는 프로그램이 바뀌었어요. 다시 확인해 주세요.",
            "프로그램을 끄지 못했어요: x",
        ];
        assert_eq!(without_english(said), Vec::<String>::new());
    }
}

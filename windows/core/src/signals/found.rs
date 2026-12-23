//! 이 PC 에서 도는데 아직 지켜보지 않는 서버를 찾는다. 사람이 제 폴더에서 띄운 것만 고르고, 윈도우와 앱의 것은 뺀다.
use super::{resting, server, Live};
use crate::prelude::*;
use crate::{guard, os};
use std::path::Path;
use std::time::Duration;

const FRESH: f64 = 600.0;
/// 답이 없는 포트에서 오래 기다리지 않는다
const KNOCK: Duration = Duration::from_secs(2);
const MOST: usize = 24;
/// 이 이름만으로는 무엇인지 알 수 없는 폴더. 위 폴더의 이름을 쓴다
const PLAIN: [&str; 13] = ["server", "web", "app", "backend", "frontend", "src", "dist", "build", "api", "site", "public", "www", "bin"];
/// 잠깐 쓰거나 앱이 제 것을 두는 폴더
const NOT_MINE: [&str; 9] = ["tmp", "temp", "appdata", "$recycle.bin", "node_modules", ".cache", ".trash", "library", "applications"];
const TRIAL: [&str; 4] = ["fake", "test", "tests", "sample"];

/// 찾아 둔 것.
#[derive(Default)]
pub struct Found {
    at: f64,
    rows: Vec<Program>,
    busy: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub port: u16,
    pub label: String,
    /// 실행 파일 이름
    pub name: String,
}

impl Program {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn public(&self) -> Value {
        json!({"port": self.port, "url": self.url(), "label": self.label, "proc": self.name})
    }
}

/// 아직 지켜보지 않는 것들. 찾아 둔 지 오래면 다시 찾는다.
pub fn list(app: &A, fresh: bool) -> Vec<Program> {
    if fresh || old(app) {
        keep(app, scan(app));
    }
    unwatched(app)
}

/// 기다리지 않고 찾아 둔 것만. 오래됐으면 뒤에서 다시 찾는다.
pub fn known(app: &A) -> Vec<Program> {
    let live = app.of::<Live>();
    if old(app) && !resting() && !std::mem::replace(&mut live.found.lock().busy, true) {
        let app = app.clone();
        App::thread("found", move || {
            crate::pieces::safely("signals", "도는 서버 찾기", || keep(&app, scan(&app)));
            app.of::<Live>().found.lock().busy = false;
        });
    }
    unwatched(app)
}

pub fn public(list: &[Program]) -> Value {
    list.iter().map(Program::public).collect()
}

fn old(app: &A) -> bool {
    now() - app.of::<Live>().found.lock().at > FRESH
}

pub(super) fn keep(app: &A, rows: Vec<Program>) {
    let live = app.of::<Live>();
    let mut f = live.found.lock();
    (f.at, f.rows) = (now(), rows);
}

fn unwatched(app: &A) -> Vec<Program> {
    let have: Vec<u16> = server::list(&app.store).iter().filter_map(|x| local_port(&x.url)).collect();
    app.of::<Live>().found.lock().rows.iter().filter(|r| !have.contains(&r.port)).take(12).cloned().collect()
}

/// 이 PC 안의 주소면 그 포트.
fn local_port(url: &str) -> Option<u16> {
    let here = is_local(url);
    let rest = url.split_once("://")?.1.split('/').next()?;
    rest.rsplit_once(':').filter(|_| here)?.1.parse().ok()
}

pub fn is_local(url: &str) -> bool {
    ["127.0.0.1", "localhost", "::1"].contains(&server::host(url))
}

/// 듣고 있는 포트 가운데 사람이 띄운 웹 서버. 폴더로 먼저 거르고, 남은 것만 두드려 본다.
fn scan(app: &A) -> Vec<Program> {
    let all = os::processes();
    let mut ports = os::listeners();
    ports.sort_unstable();
    ports.dedup_by_key(|p| p.0);
    let mine = |(port, pid): (u16, u32)| {
        if port < 1024 || pid == std::process::id() {
            return None;
        }
        let name = all.iter().find(|p| p.pid == pid).map(|p| p.name.trim_end_matches(".exe").to_string())?;
        let label = name_of(&os::folder(pid)?, &conf::home())?;
        (!name.to_lowercase().starts_with("plop") && !guard::is_job(app, pid)).then_some(Program { port, label, name: head(&name, 30) })
    };
    let found: Vec<Program> = ports.into_iter().filter_map(mine).take(MOST).collect();
    let up: Vec<bool> = std::thread::scope(|t| {
        let asked: Vec<_> = found.iter().map(|p| t.spawn(|| server::knock(&p.url(), KNOCK))).collect();
        asked.into_iter().map(|a| a.join().unwrap_or(false)).collect()
    });
    found.into_iter().zip(up).filter(|(_, up)| *up).map(|(p, _)| p).collect()
}

/// 사람이 알아볼 이름은 프로그램 이름보다 폴더 이름이다: Work/shop → shop, Work/blog/server → blog.
/// 내 폴더 아래가 아니거나 잠깐 쓰는 폴더면 None.
pub(super) fn name_of(dir: &Path, home: &Path) -> Option<String> {
    let rest = dir.strip_prefix(home).ok()?;
    let mut parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let skip = |p: &String| {
        let p = p.to_lowercase();
        NOT_MINE.contains(&p.as_str()) || TRIAL.iter().any(|t| p.strip_prefix(t).is_some_and(|r| r.starts_with(['-', '_'])))
    };
    if parts.iter().any(skip) {
        return None;
    }
    while parts.len() > 1 && parts.last().is_some_and(|p| PLAIN.contains(&p.to_lowercase().as_str())) {
        parts.pop();
    }
    parts.last().map(|p| head(p, 30))
}

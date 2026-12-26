//! 터미널: 이 PC 의 껍데기(셸)를 plop 화면에서 쓴다(server/term.py).
//!   shell  어떤 껍데기를 띄울까      tty     열린 터미널 하나
//!   tape   나온 글의 기록            ws      화면과 바로 주고받기
//!   output 맡긴 일이 낸 글           scripts 폴더에 적혀 있는 명령
//!   routes 주소
//! 화면을 닫아도 터미널은 살아 있고, plop 을 껐다 켜면 껍데기는 끝나고 글만 하루 남는다.
mod first;
pub mod output;
mod routes;
mod scripts;
mod shell;
mod tape;
#[cfg(test)]
mod tests;
mod tty;
mod ws;

pub use scripts::list as commands;

use crate::prelude::*;
use parking_lot::RwLock;
use shell::Shell;
use std::path::PathBuf;
use std::sync::Arc;
use tty::{Term, Want};

/// 함께 열어 둘 수 있는 터미널.
const MOST: usize = 20;
/// 끝난 터미널의 글을 남겨 두는 동안(초).
const KEPT: f64 = 86400.0;

#[derive(Default)]
struct Terms(RwLock<Vec<Arc<Term>>>);

fn dir() -> PathBuf {
    conf::data().join("term")
}

fn record(id: &str) -> PathBuf {
    dir().join(format!("{id}.log"))
}

impl Terms {
    fn all(&self) -> Vec<Arc<Term>> {
        self.0.read().clone()
    }

    fn get(&self, id: &str) -> Result<Arc<Term>, Bad> {
        self.0.read().iter().find(|t| t.id == id).cloned().ok_or_else(|| Bad::new(404, "그런 터미널이 없어요."))
    }

    /// 최근에 쓴 것부터.
    fn list(&self) -> Vec<Value> {
        let mut all = self.all();
        all.sort_by(|a, b| b.last().total_cmp(&a.last()));
        all.iter().map(|t| t.view()).collect()
    }

    /// 같은 자리에 열린 터미널의 이름.
    fn names(&self, place: &str) -> Vec<String> {
        self.all().iter().filter(|t| t.place == place && t.alive()).map(|t| t.title()).collect()
    }

    /// 지난번에 연 것들. 껍데기는 plop 과 함께 끝났다.
    fn load(&self) {
        for f in std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|f| f.path()) {
            if f.extension().is_some_and(|x| x == "json") {
                if let Some((t, cut)) = Term::old(&f) {
                    if cut {
                        t.save();
                    }
                    self.0.write().push(Arc::new(t));
                }
            }
        }
    }

    /// 끝난 지 오래된 것을 지운다.
    fn sweep(&self) {
        let old = |t: &Arc<Term>| !t.alive() && now() - t.last() > KEPT;
        for t in self.all().iter().filter(|t| old(t)) {
            t.forget();
        }
        self.0.write().retain(|t| !old(t));
    }
}

/// 그 프로그램을 띄운 터미널의 (번호, 이름).
pub fn owner(app: &A, pid: u32) -> Option<(String, String)> {
    app.of::<Terms>().all().iter().find(|t| t.holds(pid)).map(|t| (t.id.clone(), t.title()))
}

/// 같은 이름이 있으면 차례를 붙인다: 가게, 가게 2, 가게 3
fn numbered(name: &str, taken: &[String]) -> String {
    let with = |n: usize| if n == 1 { name.to_string() } else { format!("{name} {n}") };
    (1..).map(with).find(|t| !taken.contains(t)).unwrap_or_default()
}

/// 새 터미널을 연다.
fn open(app: &A, place: &str, title: &str, size: (u16, u16), shell: Shell, run: &str) -> Result<Arc<Term>, Bad> {
    let terms = app.of::<Terms>();
    let cwd = crate::result::folder_at(app, place)?;
    if terms.all().iter().filter(|t| t.alive()).count() >= MOST {
        return bad(429, format!("열린 터미널이 너무 많아요({MOST}개). 쓰지 않는 것을 닫아 주세요."));
    }
    let id = format!("t{}", token(8));
    let title = match title.trim() {
        "" => numbered(&cwd.file_name().unwrap_or(cwd.as_os_str()).to_string_lossy(), &terms.names(place)),
        t => one_line(t),
    };
    let env = vec![("PLOP_TERM".into(), id.clone()), ("PLOP_URL".into(), app.url())];
    let want = Want { place: place.into(), title: head(&title, 60), size, shell, env, run: head(run, 2000), cwd };
    let t = tty::open(app, id, want).map_err(|e| Bad::new(500, format!("터미널을 열지 못했어요: {e}")))?;
    terms.0.write().push(t.clone());
    Ok(t)
}

/// 시작할 껍데기. 이름이 비면 늘 쓰는 것.
fn shell(name: &str) -> Result<Shell, Bad> {
    shell::pick(name).ok_or_else(|| Bad::new(500, pc!("이 PC 에서 터미널 프로그램을 찾지 못했어요.")))
}

/// 그 자리에서 명령 하나를 돌리는 터미널을 연다. 터미널의 번호를 준다.
pub fn run(app: &A, place: &str, title: &str, cmd: &str) -> Result<String, Bad> {
    open(app, place, title, (100, 30), shell("")?, cmd).map(|t| t.id.clone())
}

fn start(app: &A) {
    let terms = app.of::<Terms>();
    terms.load();
    sweep(app);
}

fn sweep(app: &A) {
    app.of::<Terms>().sweep();
    output::sweep();
}

pub const PIECE: Piece = Piece { name: "term", routes: routes::routes, start, every: 3600, tick: sweep, ..Piece::NONE };

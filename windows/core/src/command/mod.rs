//! 터미널에서 plop 쓰기(server/cli.py). 명령은 client 에 있고, 여기서는 명령을 켜고 끄는 일과 그 명령이 부르는 주소를 맡는다.
//!   GET  /cli, POST /cli {on}               이름만 쳐서 부를 수 있게 켜고 끄기
//!   GET  /cli/where?job=번호 | ?path=폴더     그 일이나 폴더의 스레드
//!   GET  /jobs/N/log?from=&filter=&wait=     일이 낸 글
//!   GET  /jobs/N?wait=초&need=1              끝나거나 사람의 답이 필요할 때까지 붙잡기(work 의 주소가 hold 를 부른다)
pub mod client;
pub mod line;
#[cfg(test)]
mod tests;

use crate::http::Peer;
use crate::os::command as spot;
use crate::prelude::*;
use crate::{term, threads, work};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ENDED: [&str; 3] = ["done", "failed", "canceled"];
/// 한 번에 붙잡고 있는 최대(초).
const HOLD: i64 = 120;
/// 폴더로 스레드를 찾을 때 훑는 일의 수.
const LOOK_BACK: i64 = 300;

fn routes(r: &mut Router) {
    r.get("/cli", look);
    r.post("/cli", turn);
    r.get("/cli/where", whereabouts);
    r.get("/jobs/{n}/log", log);
}

pub fn only_here(rq: &Rq) -> Result<(), Bad> {
    match rq.from {
        Peer::Local(_) => Ok(()),
        Peer::Phone(_) => bad(403, pc!("이 주소는 이 PC 안에서만 쓸 수 있어요.")),
    }
}

// ---------------------------------------------------------------- 켜고 끄기
/// 설치한 명령 파일. 창이 있는 plop 곁의 bin 폴더에 있다.
pub fn program() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("bin").join(format!("plop{}", std::env::consts::EXE_SUFFIX)))
}

const MISSING: &str = "plop 명령이 든 파일이 없어요. plop 을 다시 설치해 주세요.";

fn state(program: &Path) -> Value {
    let l = spot::look(program);
    let hint = match &l {
        _ if !program.is_file() => MISSING.into(),
        l if l.taken => format!("{} 에 다른 파일이 있어 건드리지 않았어요.", l.path.display()),
        l if l.on && !l.ready => r#"터미널에서 plop 이 안 잡히면 ~/.zshrc 에 export PATH="$HOME/.local/bin:$PATH" 한 줄을 추가해 주세요."#.into(),
        l if l.on => "새 터미널에서 plop 을 쓸 수 있어요.".into(),
        _ => String::new(),
    };
    json!({"installed": l.on, "path": l.path.to_string_lossy(), "target": program.to_string_lossy(), "on_path": l.ready, "hint": hint})
}

fn look(_: &A, rq: &Rq) -> Res {
    only_here(rq)?;
    Ok(state(&program().ok_or_else(|| Bad::new(500, MISSING))?).into())
}

fn turn(_: &A, rq: &Rq) -> Res {
    only_here(rq)?;
    let Some(on) = rq.json()?["on"].as_bool() else { return bad(400, "on 은 true 또는 false 여야 해요.") };
    let program = program().filter(|p| p.is_file() || !on).ok_or_else(|| Bad::new(409, MISSING))?;
    let l = spot::look(&program);
    if on && l.taken {
        return bad(409, format!("{} 에 다른 파일이 있어 건드리지 않았어요.", l.path.display()));
    }
    spot::set(&program, on).map_err(|e| Bad::new(500, format!("터미널 명령을 바꾸지 못했어요: {e}")))?;
    Ok(state(&program).into())
}

// ---------------------------------------------------------------- 일과 폴더의 자리
fn whereabouts(app: &A, rq: &Rq) -> Res {
    if let Some(job) = rq.q("job").and_then(|n| n.parse().ok()) {
        return Ok(of_job(app, job).unwrap_or_else(|| json!({"found": false, "job": job})).into());
    }
    let Some(path) = rq.q("path") else { return bad(400, "job 이나 path 를 주세요.") };
    let mut out = of_folder(app, Path::new(path)).unwrap_or_else(|| json!({"found": false}));
    out["path"] = json!(path);
    Ok(out.into())
}

fn of_job(app: &A, job: i64) -> Option<Value> {
    let id = threads::of(&app.store, "job", job)?;
    let t = app.store.one("SELECT project,title FROM threads WHERE id=? AND state<>'hidden'", [id])?;
    Some(json!({"found": true, "job": job, "thread": id, "project": t.s("project"), "title": t.s("title")}))
}

/// 그 폴더(또는 그것을 담은 폴더)에서 가장 최근에 한 일.
fn of_folder(app: &A, dir: &Path) -> Option<Value> {
    let recent = app.store.q("SELECT j.* FROM jobs j JOIN thread_items i ON i.kind='job' AND i.ref=j.id ORDER BY j.id DESC LIMIT ?", [LOOK_BACK]);
    let common = conf::work_dir(); // 폴더를 정하지 않은 일이 모이는 자리
    let here = |j: &&Row| Some(work::folder_of(app, j)).is_some_and(|own| own != common && dir.starts_with(own));
    recent.iter().filter(here).find_map(|j| of_job(app, j.i("id")))
}

// ---------------------------------------------------------------- 일이 낸 글, 기다리기
fn log(app: &A, rq: &Rq) -> Res {
    only_here(rq)?;
    let Some(j) = app.store.job(rq.n(0)) else { return bad(404, "그 일을 찾지 못했어요.") };
    let wait = Duration::from_secs(rq.q_int("wait", 0, 0, 25) as u64);
    let from = rq.q_int("from", 0, 0, i64::MAX) as u64;
    let said = term::output::read(app, j.i("id"), from, wait);
    let filter = head(rq.q("filter").unwrap_or(""), 200).to_lowercase();
    let text = said.as_ref().map_or("", |s| &s.text);
    let lines: Vec<&str> = text.lines().filter(|l| filter.is_empty() || l.to_lowercase().contains(&filter)).collect();
    let status = app.store.job(j.i("id")).map(|j| j.s("status").to_string());
    let running = status.as_deref().is_some_and(|s| !ENDED.contains(&s));
    let (next, alive, exit) = said.as_ref().map_or((0, false, Value::Null), |s| (s.next, s.alive, s.exit.clone()));
    Ok(json!({"lines": lines, "next": next, "exists": said.is_some(), "alive": alive, "exit": exit, "status": status, "running": running}).into())
}

/// 물음에 wait 나 need 가 있으면 끝나거나 사람의 답이 필요할 때까지 기다리고, 필요한 것을 준다.
pub fn hold(app: &A, rq: &Rq, job: i64) -> Option<Value> {
    if rq.q("wait").is_none() && !rq.q_on("need") {
        return None;
    }
    let end = Instant::now() + Duration::from_secs(rq.q_int("wait", 0, 0, HOLD) as u64);
    loop {
        let j = app.store.job(job).filter(|j| !ENDED.contains(&j.s("status")))?;
        let need = need(&app.store, &j);
        if need.is_some() || Instant::now() >= end || app.closing() {
            return need;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// 이 일이나 딸린 일이 사람에게 묻고 있는 것.
fn need(s: &Store, j: &Row) -> Option<Value> {
    let ids: Vec<String> = s.children(j.i("id")).iter().chain([j]).map(|j| j.i("id").to_string()).collect();
    let asks = s.q(&format!("SELECT id,kind,title,blocking,expires FROM asks WHERE status='pending' AND job_id IN ({}) ORDER BY id", ids.join(",")), []);
    let a = asks.iter().find(|a| a.b("blocking") || a.of("expires").is_none_or(|e| now() < e))?;
    let text = [a.s("title"), a.s("kind"), "확인이 필요해요"].into_iter().find(|t| !t.is_empty())?;
    Some(json!({"kind": "ask", "id": a.i("id"), "text": head(text, 120)}))
}

pub const PIECE: Piece = Piece { name: "cli", routes, ..Piece::NONE };

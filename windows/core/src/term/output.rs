//! 맡긴 일이 낸 글. 도는 동안 AI 가 한 말과 쓴 도구를 읽기 좋은 줄로 남긴다(server/cli.py 의 render, server/term.py 의 job_out).
//! 이어서 시키면 같은 글에 이어 적는다.
use super::tape::Tape;
use crate::app::A;
use crate::engines::{Event, Outcome};
use crate::store::{scrub, tool_line};
use crate::util::*;
use parking_lot::{Condvar, Mutex};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// 글을 남겨 두는 동안(초).
const KEPT: f64 = 7.0 * 86400.0;

/// 지금 도는 일의 글. 끝난 일은 파일에서 읽는다.
#[derive(Default)]
struct Outputs {
    live: Mutex<HashMap<i64, Tape>>,
    more: Condvar,
}

/// 읽은 글. next 는 다음에 읽을 자리.
pub struct Said {
    pub text: String,
    pub next: u64,
    pub alive: bool,
    pub exit: Value,
}

fn paper(job: i64) -> PathBuf {
    super::record(&format!("job-{job}"))
}

pub fn begin(app: &A, job: i64, ai: &str) {
    if let Ok(t) = Tape::open(&paper(job), 0) {
        app.of::<Outputs>().live.lock().insert(job, t);
    }
    add(app, job, &format!("시작 · {ai}"));
}

pub fn hear(app: &A, job: i64, ev: &Event) {
    match ev {
        Event::Text(t) if !t.trim().is_empty() => add(app, job, &format!("말 · {}", scrub(&one_line(t), 300))),
        Event::Tool { name, input, .. } => add(app, job, format!("도구 · {name} {}", tool_line(input, 140)).trim_end()),
        _ => {}
    }
}

pub fn end(app: &A, job: i64, out: &Outcome) {
    let text = one_line(&crate::result::spoken(&out.text));
    add(app, job, &format!("끝 · {}", if text.is_empty() { "답 없이 끝났어요".into() } else { scrub(&text, 300) }));
    app.of::<Outputs>().live.lock().remove(&job);
}

fn add(app: &A, job: i64, line: &str) {
    let o = app.of::<Outputs>();
    if let Some(t) = o.live.lock().get_mut(&job) {
        let _ = t.add(format!("{line}\n").as_bytes()); // 디스크가 가득 차도 일은 계속한다
    }
    o.more.notify_all();
}

/// since 부터의 글. 없으면 새 글이 오거나 일이 끝날 때까지 limit 만큼 기다린다. 남긴 글이 없는 일이면 None.
pub fn read(app: &A, job: i64, since: u64, limit: Duration) -> Option<Said> {
    let o = app.of::<Outputs>();
    let until = Instant::now() + limit;
    let mut live = o.live.lock();
    loop {
        let (text, next) = match live.get_mut(&job) {
            Some(t) => t.read(since, u64::MAX),
            None if paper(job).is_file() => Tape::open(&paper(job), 0).ok()?.read(since, u64::MAX),
            None => return None,
        };
        let status = app.store.job(job).map(|j| j.s("status").to_string()).unwrap_or_default();
        let alive = ["planning", "queued", "running"].contains(&status.as_str());
        if !text.is_empty() || !alive || Instant::now() >= until {
            let exit = [("done", 0), ("failed", 1)].iter().find(|(s, _)| *s == status).map(|(_, n)| *n);
            return Some(Said { text, next, alive, exit: json!(exit) });
        }
        // 일이 줄에서 기다리거나 쉬는 동안에는 알리는 글이 없어 가끔 스스로 본다
        o.more.wait_until(&mut live, until.min(Instant::now() + Duration::from_secs(1)));
    }
}

/// 오래된 글을 지운다.
pub fn sweep() {
    for f in std::fs::read_dir(super::dir()).into_iter().flatten().flatten() {
        let job = f.file_name().to_string_lossy().starts_with("job-");
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs_f64() > KEPT));
        if job && old {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

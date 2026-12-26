//! 사용량(server/usage.py, server/aiusage.py). 화면의 state.usage 와 자세한 기록, 다시 읽기.
//! 한도 비율은 그 AI 가 알려 준 것만 적고, 모르면 지어내지 않고 비워 둔다.
mod ask;
pub mod estimate;
pub mod limits;
pub mod meter;
mod pace;
mod plans;
mod runs;
#[cfg(test)]
mod tests;

pub use ask::{look_again, told};
pub use limits::{full_until, heard, is_full, limit, model_limit};
pub use plans::month_start;

use crate::engines;
use crate::prelude::*;
use std::time::Duration;

fn detail(app: &A, rq: &Rq) -> Res {
    Ok(runs::detail(app, rq.q_int("days", 7, 1, 90)).into())
}

/// 쉬게 둔 AI 를 깨우고 한도를 다시 읽는다. 오래 걸리면 뒤에서 마저 하고 먼저 답한다.
fn refresh(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let engine = Some(st(&d["engine"]).trim()).filter(|n| !n.is_empty());
    if let Some(n) = engine.filter(|n| engines::get(n).is_none()) {
        return bad(400, format!("모르는 엔진이에요: {n}"));
    }
    let cleared = if d["clear_cooldown"] == false { json!({"engines": [], "models": [], "paused": false}) } else { wake(app, engine) };
    let (done, wait) = std::sync::mpsc::channel();
    let asker = app.clone();
    App::thread("사용량 묻기", move || {
        let _ = done.send(ask::refresh(&asker));
    });
    let limit = Duration::from_secs(if d["sync"] == true { 60 } else { 8 });
    let refreshed = wait.recv_timeout(limit).unwrap_or(false);
    Ok(json!({"ok": true, "cleared": cleared, "refreshed": refreshed, "refreshing": !refreshed, "usage": plans::build(app)}).into())
}

/// 쉬던 것을 깨우고, 무엇을 깨웠는지 준다. 한도 때문에 서 있던 일도 다시 줄을 본다.
fn wake(app: &A, engine: Option<&str>) -> Value {
    let list: Vec<String> = match engine {
        Some(n) => vec![n.into()],
        None => engines::all().iter().map(|e| e.name().to_string()).collect(),
    };
    let resting: Vec<&String> = list.iter().filter(|n| engines::resting(app, n).is_some()).collect();
    let models: Vec<String> = list.iter().flat_map(|n| engines::resting_models(app, n).into_iter().map(move |(m, _)| format!("{n}:{m}"))).collect();
    let out = json!({"engines": resting, "models": models, "paused": false});
    engines::wake(app, engine);
    crate::work::kick(app);
    out
}

fn report(app: &A, rq: &Rq) -> Res {
    match rq.q("days").map_or(Some(7), |d| d.parse().ok()) {
        Some(days @ (7 | 30 | 90)) => Ok(runs::report(app, days).into()),
        _ => bad(400, "days 는 7, 30, 90 가운데 하나예요."),
    }
}

fn settings(app: &A, _: &Rq) -> Res {
    let off = ask::off(app);
    let say = if off { "사용량을 읽지 않아요. 한도 예측과 AI 나누기는 어림으로 해요." } else { "사용량을 읽어요." };
    Ok(json!({"read": !off, "say": say}).into())
}

fn set_settings(app: &A, rq: &Rq) -> Res {
    let Some(on) = rq.json()?["read"].as_bool() else { return bad(400, "read 는 true 나 false 예요.") };
    app.store.set("usage_read", json!({"off": !on, "at": now()}));
    app.store.changed();
    settings(app, rq)
}

pub const PIECE: Piece = Piece {
    name: "usage",
    also: &[("otel", 1)],
    routes: |r| {
        r.get("/usage/detail", detail);
        r.get("/usage/report", report);
        r.post("/usage/refresh", refresh);
        r.get("/usage/settings", settings);
        r.post("/usage/settings", set_settings);
        meter::routes(r);
    },
    state: |app, out| {
        out.insert("usage".into(), plans::build(app));
    },
    every: 60,
    tick: ask::tick,
    ..Piece::NONE
};

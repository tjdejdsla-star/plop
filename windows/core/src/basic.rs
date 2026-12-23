//! 어느 기능에도 딸리지 않은 기본 주소: 건강 확인, 상태, 흐름.
use crate::app::{A, VERSION};
use crate::http::*;
use crate::pieces::{features, Piece};
use serde_json::{json, Value};

fn health(app: &A, _: &Rq) -> Res {
    Ok(json!({
        "ok": true, "version": VERSION, "api": 1, "platform": std::env::consts::OS, "up": (crate::util::now() - app.born) as i64,
        "features": features(),
    })
    .into())
}

fn state(app: &A, _: &Rq) -> Res {
    Ok(Reply::Json(Value::Object(crate::state::full(app))))
}

/// 열린 화면 하나의 흐름. ?part=1 이면 달라진 칸만, ?pulse=1 이면 살아 있다는 표시를 사건으로.
fn events(app: &A, rq: &Rq) -> Res {
    let seat = app.bus.join(rq.q_on("part"));
    app.bus.state(app.snapshot());
    Ok(Reply::Events(seat, rq.q_on("pulse")))
}

pub const PIECE: Piece = Piece {
    name: "basic",
    routes: |r| {
        r.get("/health", health);
        r.get("/state", state);
        r.get("/events", events);
    },
    ..Piece::NONE
};

//! Mac 화면 보기: 짝지은 폰과 이 Mac 의 화면 공유(127.0.0.1:5900) 사이에서 바이트만 옮긴다(server/macview.py).
//!
//! 그림을 읽고 Mac 암호를 대는 것은 폰과 화면 공유가 직접 한다. 여기서는 암호를 볼 수도, 적을 수도 없다.
//! 볼 수 있는 폰은 설정의 기기 목록에서 하나씩 끄고, 보는 동안은 Mac 화면에 표시(state 의 macview)가 떠서 바로 끊을 수 있다.
//! 중계를 거쳐 온 폰에는 사람이 따로 켰을 때만 연다.
mod clip;
mod sight;
#[cfg(test)]
mod tests;

use crate::http::{Flow, Peer};
use crate::link::{self, Link};
use crate::prelude::*;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sight::{Refusal, Sights};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

/// macOS 의 화면 공유가 듣는 자리
const PORT: u16 = 5900;
const SETTINGS: &str = "x-apple.systempreferences:com.apple.Sharing-Settings.extension";
const FAR: &str =
    "밖에서는 Tailscale 로 볼 수 있어요. 폰과 Mac 에서 Tailscale 을 켜고 plop 앱을 완전히 닫았다 다시 열어 주세요. 같은 Wi-Fi 에서는 그냥 열려요.";
/// 폰이 한 번에 보내는 조각의 가장 큰 크기. 글쇠와 손가락 자리뿐이라 넉넉하다
const PIECE_MOST: usize = 1 << 20;
/// 한 번에 주고받는 글의 길이
const CLIP_MOST: usize = 1_000_000;

fn part() -> Value {
    conf::get()["macview"].clone()
}

/// 시험과 연습에서는 적어 준 자리에만 붙는다. 진짜 화면 공유를 건드리지 않게.
fn port() -> Option<u16> {
    let given = part()["port"].as_u64().and_then(|n| u16::try_from(n).ok()).filter(|n| *n > 0);
    given.or((!cfg!(any(test, feature = "practice"))).then_some(PORT))
}

fn sharing() -> bool {
    port().is_some_and(|p| TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(400)).is_ok())
}

fn relay_ok() -> bool {
    part()["relay"] == true
}

// ---------------------------------------------------------------- 누가 보나
/// 부른 폰. 잠긴 길로 온 요청만 폰이다.
struct Who {
    id: String,
    name: String,
    /// 설정에서 이 폰이 화면을 보게 두었나
    allowed: bool,
    /// 중계를 거치지 않고 왔나
    near: bool,
}

fn who(app: &A, rq: &Rq) -> Result<Who, Bad> {
    let no = || Bad::new(403, "폰 연결로 이은 기기에서만 볼 수 있어요.");
    match &rq.from {
        Peer::Phone(id) => {
            let d = link::of(app).and_then(|l| l.device(id)).ok_or_else(no)?;
            Ok(Who { allowed: d.may_watch(), near: rq.header(link::WAY).is_some_and(|w| w != "relay"), id: d.id, name: d.name })
        }
        // 연습에서는 시뮬레이터가 짝짓지 않고 바로 부른다
        Peer::Local(_) if cfg!(feature = "practice") => Ok(Who { id: "practice".into(), name: "iPhone".into(), allowed: true, near: true }),
        Peer::Local(_) => Err(no()),
    }
}

fn is_phone(rq: &Rq) -> bool {
    matches!(rq.from, Peer::Phone(_)) || cfg!(feature = "practice")
}

// ---------------------------------------------------------------- 폰이 부르는 것
fn status(_: &A, rq: &Rq) -> Res {
    let phone = is_phone(rq);
    let user = if phone { std::env::var("USER").unwrap_or_default() } else { String::new() };
    Ok(json!({"ok": true, "link": phone, "on": sharing(), "user": user, "relay": relay_ok(), "displays": displays()}).into())
}

/// 모니터가 여럿이면 그 자리들. 폰이 하나씩 골라 크게 본다.
fn displays() -> Vec<Value> {
    let all = crate::os::mac_displays::all();
    all.iter().filter(|_| all.len() > 1).map(|p| json!({"x": p.x, "y": p.y, "w": p.width, "h": p.height})).collect()
}

fn open(app: &A, rq: &Rq) -> Res {
    let who = who(app, rq)?;
    rq.body()?;
    let no = |why: &str| Ok(json!({"ok": false, "error": why}).into());
    if !who.allowed {
        return no("not-allowed");
    }
    if !who.near && !relay_ok() {
        return Ok(json!({"ok": false, "error": FAR, "code": "need-tailscale"}).into());
    }
    let Some(port) = port() else { return no("sharing-off") };
    match app.of::<Sights>().open(&who.id, &who.name, port) {
        Ok(sid) => Ok(json!({"ok": true, "sid": sid}).into()),
        Err(Refusal::Often) => no("too-many"),
        Err(Refusal::Full) => no("busy"),
        Err(Refusal::Off) => no("sharing-off"),
        Err(Refusal::Stopped) => no("stopped"),
    }
}

/// 내가 연 화면. 남의 것이나 끝난 것이면 없다고 한다.
fn mine(app: &A, rq: &Rq, sid: &str) -> Result<Arc<sight::Sight>, Bad> {
    let who = who(app, rq)?;
    let found = app.of::<Sights>().find(sid).filter(|s| s.device == who.id && who.allowed && (who.near || relay_ok()));
    found.ok_or_else(|| Bad::new(404, "끝난 화면이에요."))
}

fn stream(app: &A, rq: &Rq) -> Res {
    let sight = mine(app, rq, rq.q("sid").unwrap_or(""))?;
    let Some(tap) = sight::Tap::new(app, sight.clone()) else {
        return bad(409, "이미 받고 있어요.");
    };
    if let Some(link) = link::of(app) {
        link.wrote("Mac 화면을 열었어요", &sight.name);
    }
    app.store.bus.dirty();
    let headers = [("content-type", "application/octet-stream"), ("cache-control", "no-store")];
    Ok(Reply::Flow(Flow { code: 200, headers: headers.map(|(k, v)| (k.into(), v.into())).into(), body: Box::new(tap) }))
}

fn send(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let sight = mine(app, rq, st(&d["sid"]))?;
    let data = d["d"].as_str().filter(|s| s.len() <= PIECE_MOST).and_then(|s| STANDARD.decode(s).ok());
    let (Some(n), Some(data)) = (d["n"].as_u64(), data) else {
        return bad(400, "모양이 맞지 않아요.");
    };
    match sight.put(n, data) {
        Ok(true) => ok(),
        Ok(false) => bad(409, "차례가 맞지 않아요."),
        Err(_) => {
            app.of::<Sights>().drop_one(app, &sight.sid);
            bad(404, "끝난 화면이에요.")
        }
    }
}

/// 이미 끝난 것을 닫아 달라는 말은 그대로 받는다.
fn close(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    if let Ok(sight) = mine(app, rq, st(&d["sid"])) {
        app.of::<Sights>().drop_one(app, &sight.sid);
    }
    ok()
}

/// 로그인하고 그림을 받고 있는 화면이라야 클립보드를 만진다. 짝지은 것만으로는 안 된다.
fn seeing(app: &A, rq: &Rq, sid: &str) -> Result<(), Bad> {
    match mine(app, rq, sid)?.is_in() {
        true => Ok(()),
        false => bad(403, "화면이 열린 뒤에 할 수 있어요."),
    }
}

fn copied(app: &A, rq: &Rq) -> Res {
    seeing(app, rq, rq.q("sid").unwrap_or(""))?;
    let text = clip::read().ok_or_else(|| Bad::new(500, "Mac 의 클립보드를 읽지 못했어요."))?;
    Ok(json!({"ok": true, "text": head(&text, CLIP_MOST)}).into())
}

fn copy(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    seeing(app, rq, st(&d["sid"]))?;
    let Some(text) = d["text"].as_str().filter(|t| !t.is_empty() && t.len() <= CLIP_MOST * 4) else {
        return bad(400, "모양이 맞지 않아요.");
    };
    match clip::write(text) {
        true => ok(),
        false => bad(500, "Mac 의 클립보드에 넣지 못했어요."),
    }
}

// ---------------------------------------------------------------- 이 Mac 이 부르는 것
fn given(d: &Value) -> Result<bool, Bad> {
    d["on"].as_bool().ok_or_else(|| Bad::new(400, "on 은 true 또는 false 여야 해요."))
}

fn found(app: &A) -> Result<Arc<Link>, Bad> {
    link::of(app).ok_or_else(|| Bad::new(404, "그 기기를 찾지 못했어요."))
}

fn now_seen(app: &A, _: &Rq) -> Res {
    Ok(json!({"ok": true, "on": sharing(), "relay": relay_ok(), "watching": app.of::<Sights>().watching()}).into())
}

/// 그 폰이 화면을 볼 수 있게 할지. 끄면 보고 있던 화면도 바로 닫는다.
fn allow(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (id, on) = (st(&d["id"]), given(&d)?);
    if !found(app)?.set_watch(id, on) {
        return bad(404, "그 기기를 찾지 못했어요.");
    }
    if !on {
        app.of::<Sights>().drop_all(app, |s| s.device == id);
    }
    ok()
}

/// 중계를 거쳐 온 폰에도 열지.
fn relay(app: &A, rq: &Rq) -> Res {
    let on = given(&rq.json()?)?;
    conf::patch("macview", json!({"relay": on})).map_err(|e| Bad::new(500, e))?;
    if let Some(link) = link::of(app) {
        link.wrote(if on { "밖에서도 Mac 화면 보기를 켰어요" } else { "밖에서도 Mac 화면 보기를 껐어요" }, "");
    }
    ok()
}

/// 지금 보고 있는 폰을 모두 끊는다. 폰은 저절로 다시 잇지 못하고, 사람이 다시 열어야 한다.
fn stop(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    app.of::<Sights>().stop(app);
    ok()
}

fn settings(_: &A, rq: &Rq) -> Res {
    rq.body()?;
    if !cfg!(any(test, feature = "practice")) {
        crate::os::open(SETTINGS).map_err(|_| Bad::new(500, "시스템 설정을 열지 못했어요."))?;
    }
    ok()
}

// ---------------------------------------------------------------- 끼울 자리
pub const PIECE: Piece = Piece {
    name: "macview",
    routes: |r| {
        r.get("/macview/status", status);
        r.post("/macview/open", open);
        r.get("/macview/stream", stream);
        r.post("/macview/send", send);
        r.post("/macview/close", close);
        r.get("/macview/copied", copied);
        r.post("/macview/copy", copy);
        r.get("/internal/macview", now_seen);
        r.post("/internal/macview/allow", allow);
        r.post("/internal/macview/relay", relay);
        r.post("/internal/macview/stop", stop);
        r.post("/internal/macview/settings", settings);
    },
    state: |app, out| {
        out.insert("macview".into(), json!({"watching": app.of::<Sights>().watching()}));
    },
    every: 10,
    tick: |app| app.of::<Sights>().sweep(app),
    stop: |app| app.of::<Sights>().drop_all(app, |_| true),
    ..Piece::NONE
};

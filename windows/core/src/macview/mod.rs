//! 이 컴퓨터의 화면 보기: 짝지은 폰과 화면이 오는 줄(line) 사이에서 바이트만 옮긴다(server/macview.py).
//!
//! 그림을 읽고 암호를 대는 것은 폰과 화면 쪽이 직접 한다. 여기서는 암호를 볼 수도, 적을 수도 없다.
//! 볼 수 있는 폰은 설정의 기기 목록에서 하나씩 끄고, 보는 동안은 이 컴퓨터에 표시(state 의 macview)가 떠서 바로 끊을 수 있다.
//! 중계를 거쳐 온 폰에는 사람이 따로 켰을 때만 연다.
mod clip;
mod line;
mod sight;
#[cfg(test)]
mod tests;

use crate::http::{Flow, Peer};
use crate::link::{self, Link};
use crate::prelude::*;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sight::{Refusal, Sights};
use std::sync::Arc;

#[cfg(target_os = "macos")]
const SETTINGS: &str = "x-apple.systempreferences:com.apple.Sharing-Settings.extension";
#[cfg(not(target_os = "macos"))]
const FAR: &str = "외부에서는 아직 볼 수 없어요. PC 의 plop 에서 설정 › PC › 기기를 열고 ‘외부에서도 화면 보기’를 켜 주세요. 같은 Wi-Fi 에서는 그냥 열려요.";
#[cfg(target_os = "macos")]
const FAR: &str =
    pc!("외부에서는 Tailscale 로 볼 수 있어요. 폰과 PC 에서 Tailscale 을 켜고 plop 앱을 완전히 닫았다 다시 열어 주세요. 같은 Wi-Fi 에서는 그냥 열려요.");
/// 폰이 한 번에 보내는 조각의 가장 큰 크기. 글쇠와 손가락 자리뿐이라 넉넉하다
const PIECE_MOST: usize = 1 << 20;
/// 한 번에 주고받는 글의 길이
const CLIP_MOST: usize = 1_000_000;

fn relay_ok() -> bool {
    conf::get()["macview"]["relay"] == true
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
    let user = if phone { line::user() } else { String::new() };
    Ok(json!({"ok": true, "link": phone, "on": line::is_on(), "user": user, "relay": relay_ok(), "displays": line::displays(), "keys": keys()}).into())
}

/// 이 컴퓨터의 화면 공유가 ⌘ 와 ⌥ 로 알아듣는 글쇠. 보는 쪽(아이폰 앱·화면 창)이 이 이름대로 보낸다.
/// macOS 는 Alt 를 ⌘ 로, Meta 를 ⌥ 로 읽는다.
fn keys() -> Value {
    json!({"cmd": "super", "opt": if cfg!(target_os = "macos") { "meta" } else { "alt" }})
}

/// 앱 없이 브라우저로 이은 폰이 보는 화면. 다른 곳의 것은 하나도 부르지 못하고, plop 안에만 끼울 수 있다.
fn viewer(_: &A, rq: &Rq) -> Res {
    const ONLY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; \
                        img-src 'self' data: blob:; frame-ancestors 'self'; base-uri 'none'; form-action 'none'; object-src 'none'";
    let mut out = crate::web::page(rq, &format!("macview/{}", rq.s(0)))?;
    if let Reply::Bytes(blob) = &mut out {
        blob.headers.extend([("content-security-policy", ONLY.into()), ("x-content-type-options", "nosniff".into())]);
    }
    Ok(out)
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
    match app.of::<Sights>().open(&who.id, &who.name, || line::open(app)) {
        Ok(sid) => Ok(json!({"ok": true, "sid": sid}).into()),
        Err(Refusal::Off) => no("sharing-off"),
        Err(_) if !line::is_on() => no("sharing-off"), // 껐는데 "잠시 뒤에 다시" 라고 하지 않게
        Err(Refusal::Often) => no("too-many"),
        Err(Refusal::Full) => no("busy"),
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
        link.wrote(pc!("PC 화면을 열었어요"), &sight.name);
    }
    app.of::<Sights>().changed(app);
    let headers = [("content-type", "application/octet-stream"), ("cache-control", "no-store")];
    Ok(Reply::Flow(Flow { code: 200, headers: headers.map(|(k, v)| (k.into(), v.into())).into(), body: Box::new(tap) }))
}

fn send(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let sight = mine(app, rq, st(&d["sid"]))?;
    let data = d["d"].as_str().filter(|s| s.len() <= PIECE_MOST).and_then(|s| STANDARD.decode(s).ok());
    let (Some(n), Some(data)) = (d["n"].as_u64(), data) else {
        return bad(400, "형식이 맞지 않아요.");
    };
    match sight.put(n, data) {
        Ok(true) => ok(),
        Ok(false) => bad(409, "순서가 맞지 않아요."),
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
    let text = clip::read().ok_or_else(|| Bad::new(500, pc!("PC 의 클립보드를 읽지 못했어요.")))?;
    Ok(json!({"ok": true, "text": head(&text, CLIP_MOST)}).into())
}

fn copy(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    seeing(app, rq, st(&d["sid"]))?;
    let Some(text) = d["text"].as_str().filter(|t| !t.is_empty() && t.len() <= CLIP_MOST * 4) else {
        return bad(400, "형식이 맞지 않아요.");
    };
    match clip::write(text) {
        true => ok(),
        false => bad(500, pc!("PC 의 클립보드에 넣지 못했어요.")),
    }
}

// ---------------------------------------------------------------- 이 컴퓨터의 화면이 부르는 것
fn given(d: &Value) -> Result<bool, Bad> {
    d["on"].as_bool().ok_or_else(|| Bad::new(400, "on 은 true 또는 false 여야 해요."))
}

fn found(app: &A) -> Result<Arc<Link>, Bad> {
    link::of(app).ok_or_else(|| Bad::new(404, "그 기기를 찾지 못했어요."))
}

fn now_seen(app: &A, _: &Rq) -> Res {
    #[cfg_attr(target_os = "macos", expect(unused_mut))]
    let mut out = json!({"ok": true, "on": line::is_on(), "relay": relay_ok(), "watching": app.of::<Sights>().watching()});
    // 화면을 plop 이 내주는 컴퓨터에서는 켜고 끄는 것도, 암호도 여기 것이다
    #[cfg(not(target_os = "macos"))]
    {
        out["own"] = json!(true);
        out["password"] = json!(crate::desk::password().filter(|_| line::is_on()));
    }
    Ok(out.into())
}

/// 화면 보기를 켜고 끈다. 끄면 보고 있던 것도 바로 닫는다.
#[cfg(not(target_os = "macos"))]
fn turn(app: &A, rq: &Rq) -> Res {
    let on = given(&rq.json()?)?;
    crate::desk::turn(on).map_err(|e| Bad::new(500, e))?;
    if !on {
        app.of::<Sights>().drop_all(app, |_| true);
    }
    if let Some(link) = link::of(app) {
        link.wrote(if on { pc!("PC 화면 보기를 켰어요") } else { pc!("PC 화면 보기를 껐어요") }, "");
    }
    now_seen(app, rq)
}

/// 새 암호. 옛 암호로 보고 있던 것은 닫는다.
#[cfg(not(target_os = "macos"))]
fn renew(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    crate::desk::renew().map_err(|e| Bad::new(500, e))?;
    app.of::<Sights>().drop_all(app, |_| true);
    now_seen(app, rq)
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
        link.wrote(if on { pc!("외부에서 PC 화면 보기를 켰어요") } else { pc!("외부에서 PC 화면 보기를 껐어요") }, "");
    }
    ok()
}

/// 지금 보고 있는 폰을 모두 끊는다. 폰은 저절로 다시 잇지 못하고, 사람이 다시 열어야 한다.
fn stop(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    app.of::<Sights>().stop(app);
    ok()
}

/// 보고 있는 폰이 달라질 때마다 그 이름들을 받는다. 창 밖에 띄우는 표시가 쓴다.
pub fn follow(app: &A, told: impl Fn(Vec<String>) + Send + Sync + 'static) {
    app.of::<Sights>().follow(Box::new(told));
}

/// 표시에서 끊기를 눌렀다.
pub fn cut(app: &A) {
    app.of::<Sights>().stop(app);
}

#[cfg(target_os = "macos")]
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
        r.get("/macview/{s}", viewer);
        r.get("/internal/macview", now_seen);
        r.post("/internal/macview/allow", allow);
        r.post("/internal/macview/relay", relay);
        r.post("/internal/macview/stop", stop);
        #[cfg(target_os = "macos")]
        r.post("/internal/macview/settings", settings);
        #[cfg(not(target_os = "macos"))]
        r.post("/internal/macview/turn", turn);
        #[cfg(not(target_os = "macos"))]
        r.post("/internal/macview/password", renew);
    },
    state: |app, out| {
        out.insert("macview".into(), json!({"watching": app.of::<Sights>().watching()}));
    },
    every: 10,
    tick: |app| app.of::<Sights>().sweep(app),
    stop: |app| app.of::<Sights>().drop_all(app, |_| true),
    ..Piece::NONE
};

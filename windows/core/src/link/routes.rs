//! 폰 연결 주소. /internal/link* 는 이 PC 의 화면이, /link/devices* 는 폰의 설정 화면도 부른다.
use super::{mail, of, Link};
use crate::http::Peer;
use crate::i18n;
use crate::prelude::*;
use std::sync::Arc;

pub fn routes(r: &mut Router) {
    r.get("/internal/link", status);
    r.post("/internal/link/pair", pair);
    r.post("/internal/link/cancel", cancel);
    r.post("/internal/link/forget", forget);
    r.post("/internal/link/test", test);
    r.post("/internal/link/relay", set_relay);
    r.get("/internal/link/page", page);
    r.get("/link/devices", devices);
    r.post("/link/devices/{s}/forget", forget_one);
}

fn link(app: &A) -> Result<Arc<Link>, Bad> {
    of(app).ok_or_else(|| Bad::new(404, "그런 주소는 없어요."))
}

fn status(app: &A, _: &Rq) -> Res {
    Ok(link(app)?.status().into())
}

/// {for: "computer"} 면 다른 컴퓨터에서 하루 안에 쓸 주소.
fn pair(app: &A, rq: &Rq) -> Res {
    let far = rq.json()?["for"] == "computer";
    Ok(json!({"ok": true, "pairing": link(app)?.start_pairing(app, far)}).into())
}

fn cancel(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    link(app)?.cancel_pairing(app);
    ok()
}

fn forget(app: &A, rq: &Rq) -> Res {
    if !link(app)?.forget(app, st(&rq.json()?["id"])) {
        return bad(404, "그 기기를 찾지 못했어요.");
    }
    ok()
}

fn test(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    let note = mail::Note { title: "plop".into(), body: i18n::note("알림 시험이에요."), collapse: Some("link-test".into()), ..mail::Note::default() };
    Ok(json!({"ok": true, "sent": mail::send(&*link(app)?, &note)}).into())
}

fn set_relay(app: &A, rq: &Rq) -> Res {
    let Some(on) = rq.json()?["on"].as_bool() else {
        return bad(400, "on 은 true 또는 false 여야 해요.");
    };
    let link = link(app)?;
    link.set_relay(app, on).map_err(|e| Bad::new(500, e))?;
    Ok(link.status().into())
}

fn page(_: &A, rq: &Rq) -> Res {
    crate::web::page(rq, "link.html")
}

/// 이 요청을 보낸 폰의 번호. PC 화면이면 빈 글.
fn me(rq: &Rq) -> &str {
    match &rq.from {
        Peer::Phone(id) => id,
        Peer::Local(_) => "",
    }
}

fn list(link: &Link, rq: &Rq) -> Vec<Value> {
    let mut all = link.device_list();
    for d in &mut all {
        d["me"] = (d["id"] == me(rq)).into();
    }
    all
}

fn devices(app: &A, rq: &Rq) -> Res {
    Ok(json!({"devices": list(&*link(app)?, rq)}).into())
}

fn forget_one(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    if rq.s(0) == me(rq) {
        return bad(400, pc!("지금 쓰는 이 기기는 여기서 끊을 수 없어요. 다른 기기나 PC 에서 끊어 주세요."));
    }
    let link = link(app)?;
    if !link.forget(app, rq.s(0)) {
        return bad(404, "그 기기를 찾지 못했어요.");
    }
    Ok(json!({"ok": true, "devices": list(&link, rq)}).into())
}

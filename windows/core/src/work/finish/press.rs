//! 완주에서 누르는 것(server/finish.py 의 pressed·closing·enough·late·fine): 이어서 하기, 지금 결과로 마치기, 직접 봤어요.
use super::book::{self, kept};
use super::{show, snap};
use crate::prelude::*;
use crate::result::files;
use crate::work::desk::desk;
use crate::work::rest;
use crate::work::routes::find;

/// 이어서 하기를 눌렀다. 대화에 남겨 두던 몫도 이제 쓴다.
pub fn pressed(app: &A, jid: i64) {
    if let Some(b) = kept(app, jid) {
        book::add(app, &b, &json!({"t": "go", "by": "user"}));
    }
}

/// plop 을 끄기 직전: 하던 단계를 멈춘 것으로 적어, 다시 켰을 때 까닭 모를 꺼짐으로 세지 않게.
pub fn closing(app: &A) {
    for jid in desk(app).ids() {
        let Some(b) = book::open_now(app, jid) else { continue };
        let cut = {
            let b = b.lock();
            b.t.step.is_some() && b.t.hold.is_none()
        };
        if cut {
            book::add(app, &b, &json!({"t": "hold", "why": "restart"}));
        }
    }
}

/// 지금까지 가장 좋은 결과로 마친다. 하던 것은 거기서 끊고, 마지막 답만 쓴다. 안 되면 까닭.
fn enough(app: &A, jid: i64) -> Result<(), &'static str> {
    let s = &app.store;
    let Some((j, b)) = s.job(jid).zip(kept(app, jid)) else { return Err("찾지 못했어요.") };
    let (ended, ver) = {
        let b = b.lock();
        (b.t.end.is_some(), b.t.ver)
    };
    if ended || !["queued", "running"].contains(&j.s("status")) {
        return Err("이미 끝맺고 있어요.");
    }
    if ver == 0 {
        return Err("아직 나온 결과가 없어요.");
    }
    book::add(app, &b, &json!({"t": "enough"}));
    s.note_quiet(jid, "지금까지 나온 가장 좋은 결과로 마쳐요.");
    rest::forget(s, jid);
    if !desk(app).cut(jid) {
        s.update_job_quiet(jid, json!({"hold": null, "pos": s.top_pos(&j)}));
        desk(app).ring();
    }
    s.changed();
    Ok(())
}

/// 말씀하신 때가 됐다. 그때까지 나온 결과가 있어 마치기 시작했으면 true.
pub fn late(app: &A, jid: i64) -> bool {
    let due = kept(app, jid).is_some_and(|b| {
        let b = b.lock();
        b.until.is_some_and(|t| now() >= t) && b.t.ver > 0 && b.t.end.is_none()
    });
    due && enough(app, jid).is_ok()
}

/// 마지막 답만 남은 일인가. 맡은 AI 가 쉬어도 있는 글로 맺는다.
pub fn ending(app: &A, jid: i64) -> bool {
    kept(app, jid).is_some_and(|b| b.lock().t.end.is_some())
}

/// 직접 보실 것만 남은 일을 보고 좋다고 하셨다: 그것까지 통과로 적으면 완주다. AI 는 더 부르지 않는다.
pub fn fine(app: &A, jid: i64) {
    let Some(b) = kept(app, jid) else { return };
    let yours = {
        let b = b.lock();
        if b.t.end.as_deref() == Some("left") {
            b.yours()
        } else {
            vec![]
        }
    };
    if !yours.is_empty() {
        book::add(app, &b, &json!({"t": "say", "ok": yours}));
        app.store.changed();
    }
}

/// GET /jobs/N/finish
pub fn get(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    Ok(show::public(app, &j).ok_or_else(lost)?.into())
}

/// POST /jobs/N/finish {act: enough|fine}
pub fn post(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let jid = j.i("id");
    kept(app, jid).ok_or_else(lost)?;
    match st(&rq.body()?["act"]) {
        "fine" => fine(app, jid),
        "enough" => enough(app, jid).map_err(|why| Bad::new(400, why))?,
        _ => return Err(Bad::new(400, "act 는 enough 나 fine 이에요.")),
    }
    Ok(json!({"ok": true}).into())
}

/// GET /jobs/N/finish/shot/K
pub fn shot(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let p = show::shot(app, j.i("id"), rq.n(1).max(0) as usize).ok_or_else(lost)?;
    files::send(&files::look(&p.to_string_lossy()).ok_or_else(lost)?, false)
}

fn lost() -> Bad {
    Bad::new(404, "찾지 못했어요.")
}

/// 켤 때 한 번.
pub fn start(app: &A) {
    snap::sweep(app);
}

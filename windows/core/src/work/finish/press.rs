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

const OLD: &str = "확인할 항목이나 결과가 달라졌어요. 최신 완주 기록을 열어 주세요.";
const CHANGED: &str = "확인한 뒤 파일이 바뀌었거나 현재 상태를 대조할 수 없어요. 지금 결과를 다시 확인해 달라고 이어서 알려 주세요.";

/// 확인할 것 목록에서 누르는 예전 단추. 한 건일 때만 대응시킨다.
pub fn fine(app: &A, jid: i64) -> Result<(), Bad> {
    let Some(saved) = kept(app, jid) else { return Ok(()) };
    if saved.lock().t.end.as_deref() != Some("left") {
        return Ok(());
    }
    respond(app, jid, &json!({"act":"fine"}))
}

/// 기준 하나에 대한 당사자의 확인. 일 번호, 결과 판, 기록 순서, 기준 번호가 모두 맞아야 한다.
/// 긴 파일 대조는 잠금 밖에서 하고, 기록과 차례를 바꾸는 순간에 다시 대조한다.
fn respond(app: &A, jid: i64, req: &Value) -> Result<(), Bad> {
    use crate::work::followup::{follow, Once};
    let s = &app.store;
    let old = || Bad::new(409, OLD);
    let saved = kept(app, jid).ok_or_else(lost)?;
    let repair = req["act"] == "repair";
    let (key, no, step, snap) = {
        let b = saved.lock();
        if b.t.end.as_deref() != Some("left") || b.disk != Some(b.t.ver) {
            return Err(old());
        }
        let yours = b.yours();
        let key = if req.get("no").is_none() && req.get("rev").is_none() && req.get("ver").is_none() && !repair && b.t.says == 0 && b.t.ver == 1 {
            let [one] = yours.as_slice() else { return Err(old()) };
            one.clone()
        } else {
            if req["ver"] != b.t.ver || req["rev"] != b.n {
                return Err(old());
            }
            yours.into_iter().find(|k| req["no"] == b.no(k)).ok_or_else(old)?
        };
        let no = b.no(&key);
        (key, no, b.n, b.now().ok_or_else(old)?.snap.clone())
    };
    if !snap.intact() {
        return Err(Bad::new(409, CHANGED));
    }
    let c = s.lock();
    let j = s.job(jid).filter(|j| j.s("status") == "done" && j.s("effort") == crate::route::FINISH).ok_or_else(old)?;
    if saved.lock().n != step || s.n("SELECT MAX(n) FROM finish_log WHERE job_id=?", [jid]) != step {
        return Err(old());
    }
    let error = || Bad::new(500, "확인한 내용을 기록하지 못했어요. 다시 시도해 주세요.");
    let tx = c.unchecked_transaction().map_err(|_| error())?;
    let entry = if repair {
        let text = format!("완주 기준 {no}번을 직접 확인했는데 잘 안 돼요. 이 항목을 다시 고치고 같은 조건에서 확인해 주세요. 이미 된 부분은 유지해 주세요.");
        if !follow(app, &j, &text, &Once::default()) {
            return Err(old());
        }
        // 새 요구를 한 줄 더 만들지 않고 같은 번호의 기준을 다시 연다.
        let turn = crate::store::user_turn(&s.job(jid).ok_or_else(old)?);
        json!({"t":"say","add":[[key,"human"]],"repair":key,"heard":[turn,text],"undone":true})
    } else {
        json!({"t":"say","ok":[key]})
    };
    let next = book::Book::answered(s, jid, step + 1, &entry).ok_or_else(error)?;
    if !repair && !super::close::checked(s, &next) {
        return Err(error());
    }
    if repair || next.yours().is_empty() {
        let status = if repair { "dropped" } else { "done" };
        s.x("UPDATE mine SET status=?,done_at=? WHERE kind='check' AND job_id=? AND status='open'", (status, now(), jid));
    }
    if s.lost() {
        return Err(error());
    }
    tx.commit().map_err(|_| error())?;
    *saved.lock() = next;
    s.changed();
    Ok(())
}

/// GET /jobs/N/finish
pub fn get(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    Ok(show::public(app, &j).ok_or_else(lost)?.into())
}

/// POST /jobs/N/finish {act: enough|fine|repair, ver, no, rev}
pub fn post(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let jid = j.i("id");
    kept(app, jid).ok_or_else(lost)?;
    let body = Value::Object(rq.body()?);
    match st(&body["act"]) {
        "fine" | "repair" => respond(app, jid, &body)?,

        "enough" => enough(app, jid).map_err(|why| Bad::new(400, why))?,
        _ => return Err(Bad::new(400, "act 는 enough, fine, repair 중 하나예요.")),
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

//! 화면이 일을 다루는 주소(server/server.py 의 /jobs·/order·/worker, server/jobctl.py 의 잠시 멈추기).
use super::desk::desk;
use super::followup::{self, Config, Once};
use super::{control, folders, queue, remarks, waits};
use crate::app::A;
use crate::guard;
use crate::http::*;
use crate::store::Row;
use crate::threads::stopped;
use crate::util::*;
use serde_json::{json, Value};

pub fn routes(r: &mut Router) {
    r.get("/jobs/{n}", job);
    r.post("/jobs/{n}/cancel", cancel);
    r.post("/jobs/{n}/retry", retry);
    r.post("/jobs/{n}/followup", followup);
    r.post("/jobs/{n}/config", config);
    r.post("/jobs/{n}/seen", seen);
    r.post("/jobs/{n}/rate", rate);
    r.post("/jobs/{n}/{pause|resume}", freeze);
    r.post("/jobs/{n}/edit", control::edit);
    r.post("/jobs/{n}/now", control::first);
    r.post("/jobs/{n}/change", control::change);
    r.post("/jobs/{n}/terminal", control::terminal);
    r.get("/jobs/{n}/notes", remarks::show);
    r.post("/jobs/{n}/notes", remarks::add);
    r.delete("/jobs/{n}/notes", remarks::clear);
    r.post("/jobs/{n}/notes/send", remarks::send);
    r.post("/order", order);
    r.post("/worker", worker);
    r.get("/worker/stopall", |app, _| Ok(control::all_info(app).into()));
}

pub(super) fn find(app: &A, rq: &Rq) -> Result<Row, Bad> {
    app.store.job(rq.n(0)).ok_or_else(|| Bad::new(404, "그 일을 찾지 못했어요."))
}

/// 일 하나를 펼친 화면: 카드의 모양에 받은 지시, 결과 글, 단계마다의 기록, 쓴 양을 더한다.
fn job(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let need = crate::command::hold(app, rq, find(app, rq)?.i("id"));
    let j = find(app, rq)?;
    let jid = j.i("id");
    let mut d = s.job_public(&j);
    if let Some(n) = need {
        d["need"] = n;
    }
    if let Some(r) = folders::receipt(app, &j) {
        d["requestContext"] = r;
    }
    if rq.q("desktop") == Some("1") {
        d["thread"] = json!(crate::threads::of(s, "job", jid));
    }
    let plan = d["plan"].as_array().cloned().unwrap_or_default();
    let (details, notes) = s.job_step_details(&j, &plan);
    for k in ["status", "body", "result_text", "error"] {
        d[k] = j.v(k).clone();
    }
    d["notes"] = json!(notes);
    if !details.is_empty() {
        d["step_details"] = json!(details);
    }
    if let Some(why) = waits::of(s, jid).filter(|_| j.s("status") == "queued") {
        d["wait_why"] = json!(why);
    }
    if ["planning", "queued"].contains(&j.s("status")) {
        d["estimate"] = crate::usage::estimate::public(s, &j);
    }
    // 미션으로 나눈 일은 딸린 미션이 쓴 것까지
    let mut ids = vec![jid];
    if j.s("kind") == "project" {
        ids.extend(s.children(jid).iter().map(|k| k.i("id")));
    }
    let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    let runs = s.q(
        &format!(
            "SELECT job_id,kind,engine,model,started,finished,input_tokens,output_tokens,cache_read,cache_write,cost,duration_ms,turns,gemini,ok \
             FROM runs WHERE job_id IN ({}) ORDER BY id",
            ids.join(",")
        ),
        [],
    );
    d["runs"] = runs.into_iter().map(|r| Value::Object(r.0)).collect();
    d["meter"] = json!(crate::usage::meter::job(s, jid));
    if let Some(u) = crate::permissions::kept::summary(s, &ids.join(",")) {
        d["super"] = u;
    }
    crate::result::done::job(app, &j, &mut d, rq.q("cards") == Some("3"));
    Ok(json!({"job": d}).into())
}

fn cancel(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    if !super::cancel(app, j.i("id")) {
        return bad(409, "지금은 취소할 수 없어요.");
    }
    ok()
}

fn retry(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    if stopped::barred(&app.store, &j) {
        return bad(409, "지금은 다시 실행할 수 없어요. 필요한 조치를 확인해 주세요.");
    }
    followup::retry(app, j.i("id")).map_err(|why| Bad::new(409, why))?;
    ok()
}

fn followup(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let d = rq.body()?;
    let text = d.get("text").and_then(Value::as_str).unwrap_or("").trim();
    if text.is_empty() {
        return bad(400, "이어서 시킬 말(text)이 비어 있어요.");
    }
    if j.s("status") != "done" {
        return bad(409, "끝난 일에만 이어서 시킬 수 있어요.");
    }
    if let Some(site) = crate::site::mode::check(d.get("site").unwrap_or(&Value::Null))? {
        crate::site::mode::choose(&app.store, j.i("id"), &site);
    }
    if let Some(key) = crate::drafts::heard(app, j.i("id"), text) {
        return Ok(json!({"ok": true, "picked": key}).into());
    }
    let once = Once { by_job: guard::sent_by_job(app, rq), ..Default::default() };
    if !followup::follow(app, &j, text, &once) {
        return bad(409, "그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.");
    }
    ok()
}

fn config(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let d = rq.body()?;
    let word = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let c = Config { engine: word("engine"), model: word("model"), effort: word("effort").to_lowercase(), rerun: d.get("rerun").is_some_and(truthy) };
    followup::configure(app, j.i("id"), &c).map_err(|(code, why)| Bad::new(code, why))?;
    let now = app.store.job(j.i("id")).unwrap_or_default();
    Ok(json!({"ok": true, "job": app.store.job_public(&now)}).into())
}

fn seen(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    Ok(json!({"ok": true, "changed": app.store.done_seen(j.i("id"))}).into())
}

fn rate(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let Some(rate) = rq.body()?.get("rate").and_then(Value::as_i64).filter(|n| (-1..=1).contains(n)) else {
        return bad(400, "rate 는 1(좋아요), -1(별로), 0(지우기) 가운데 하나예요.");
    };
    if j.s("status") != "done" {
        return bad(409, "끝난 일에만 남길 수 있어요.");
    }
    app.store.rate_job(j.i("id"), rate);
    crate::route::learn::forget(app); // 다음 일을 고를 때 이 평가를 바로 본다
    Ok(json!({"ok": true, "rate": rate}).into())
}

/// 도는 일을 잠시 세우거나 다시 돌린다.
fn freeze(app: &A, rq: &Rq) -> Res {
    let jid = find(app, rq)?.i("id");
    if rq.s(1) == "pause" {
        if !followup::freeze(app, jid) {
            return bad(400, "도는 일만 잠시 멈출 수 있어요.");
        }
        return Ok(json!({"ok": true, "paused": true, "until": (now() + followup::FREEZE_SEC) as i64}).into());
    }
    if followup::unfreeze(app, jid) {
        app.store.note(jid, "다시 이어 해요.");
    }
    Ok(json!({"ok": true, "paused": false}).into())
}

fn order(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    let ids: Option<Vec<i64>> = d.get("ids").and_then(Value::as_array).and_then(|a| a.iter().map(Value::as_i64).collect());
    let Some(ids) = ids else { return bad(400, "ids 는 번호 목록이어야 해요.") };
    app.store.reorder(&ids);
    desk(app).ring();
    ok()
}

fn worker(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    match d.get("action").map(st) {
        Some("pause") => queue::pause(app, true),
        Some("resume") => queue::pause(app, false),
        Some("stop_all") => return Ok(control::stop_all(app).into()),
        _ => return bad(400, "action 은 pause, resume, stop_all 가운데 하나여야 해요."),
    }
    Ok(json!({"worker": queue::word(app)}).into())
}

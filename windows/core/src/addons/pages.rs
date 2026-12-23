//! 화면이 부르는 주소. 고치는 요청은 고친 뒤의 목록을 함께 준다.
use super::{book, desk, edit, plan, run};
use crate::prelude::*;

fn listing(app: &A) -> Value {
    let s = &app.store;
    json!({"addons": book::shown(app), "brains": crate::brain::clients(s), "dir": book::root(s).to_string_lossy(), "trash": desk::trash(s)})
}

/// 목록에 한 것을 더해 답한다.
fn with(app: &A, more: Value) -> Res {
    let mut out = listing(app);
    if let (Some(out), Value::Object(more)) = (out.as_object_mut(), more) {
        out.extend(more);
    }
    Ok(out.into())
}

fn r_new(app: &A, rq: &Rq) -> Res {
    let a = desk::create(&app.store, &rq.json()?, json!({}))?;
    with(app, json!({"addon": a.public(app)}))
}

fn r_set(app: &A, rq: &Rq) -> Res {
    let warn = desk::update(&app.store, rq.s(0), &rq.json()?)?;
    let mut a = desk::must(&app.store, rq.s(0))?.public(app);
    if let Some(w) = warn {
        a["warn"] = json!(w);
    }
    // 폰 화면은 바깥 칸에서, 다른 화면은 기능 안에서 읽는다
    with(app, if warn.is_some() { json!({"addon": a, "warn": warn}) } else { json!({"addon": a}) })
}

fn r_run(app: &A, rq: &Rq) -> Res {
    let id = rq.s(0);
    let a = desk::must(&app.store, id)?;
    if let Some(why) = a.error {
        return bad(404, why);
    }
    if a.tool() {
        return bad(400, "도구는 plop 이 일하다 맞을 때 꺼내 써요.");
    }
    if !run::start(app, a, true) {
        return bad(409, "이미 하고 있어요.");
    }
    Ok(json!({"ok": true, "started": id}).into())
}

fn r_delete(app: &A, rq: &Rq) -> Res {
    desk::delete(app, rq.s(0))?;
    with(app, json!({}))
}

fn r_restore(app: &A, rq: &Rq) -> Res {
    let a = desk::restore(&app.store, rq.s(0))?;
    with(app, json!({"addon": a.public(app)}))
}

fn r_purge(app: &A, rq: &Rq) -> Res {
    desk::purge(&app.store, Some(rq.s(0)));
    with(app, json!({"ok": true}))
}

fn r_plan(app: &A, rq: &Rq) -> Res {
    Ok(json!({"plan": plan::start(app, st(&rq.json()?["text"]), "app", None)?.public()}).into())
}

fn r_one(app: &A, rq: &Rq) -> Res {
    match plan::get(&app.store, rq.s(0)) {
        Some(p) => Ok(json!({"plan": p.public()}).into()),
        None => bad(404, "그 안은 없어요."),
    }
}

fn r_attach(app: &A, rq: &Rq) -> Res {
    let as_new = rq.json()?["as_new"] == true;
    let out = plan::attach(app, rq.s(0), as_new)?;
    with(app, out)
}

pub fn routes(r: &mut Router) {
    // /addons/{이름} 보다 먼저 맞게 앞에 둔다
    r.post("/addons/plan", r_plan);
    r.get("/addons/plans", |app, _| Ok(json!({"plans": plan::list(&app.store).iter().map(plan::Plan::public).collect::<Vec<_>>()}).into()));
    r.get("/addons/plan/{s}", r_one);
    r.post("/addons/plan/{s}/revise", |app, rq| Ok(json!({"plan": plan::revise(app, rq.s(0), st(&rq.json()?["text"]))?.public()}).into()));
    r.post("/addons/plan/{s}/attach", r_attach);
    r.post("/addons/plan/{s}/drop", |app, rq| Ok(plan::drop(app, rq.s(0))?.into()));
    r.get("/addons", |app, _| Ok(listing(app).into()));
    r.post("/addons", r_new);
    r.post("/addons/{s}", r_set);
    r.post("/addons/{s}/run", r_run);
    r.post("/addons/{s}/edit", |app, rq| with(app, edit::by_ai(app, rq.s(0), st(&rq.json()?["text"]))?));
    r.post("/addons/{s}/edit/undo", |app, rq| with(app, edit::undo(app, rq.s(0))?));
    r.post("/addons/{s}/delete", r_delete);
    r.post("/addons/{s}/restore", r_restore);
    r.post("/addons/{s}/purge", r_purge);
}

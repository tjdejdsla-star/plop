//! 화면이 부르는 주소.
use super::{connect, items, newer, servers, share, shelf, staged};
use crate::http::Peer;
use crate::prelude::*;

fn r_list(app: &A, rq: &Rq) -> Res {
    if rq.q_on("fresh") {
        servers::refresh(app, true);
    }
    Ok(items::listing(app).into())
}

fn r_set(app: &A, rq: &Rq) -> Res {
    let Some(on) = rq.json()?["on"].as_bool() else { return bad(400, "on 은 true·false 예요.") };
    Ok(json!({"item": items::set_on(app, rq.s(0), on)?}).into())
}

/// 목록의 꾸러미를 받는다. 받아서 살펴본 뒤 붙일지 카드로 묻는다.
fn r_get(app: &A, rq: &Rq) -> Res {
    let id = rq.s(0).to_string();
    let Some(b) = id.strip_prefix("bundle:").and_then(shelf::find) else { return bad(400, "다운로드할 파일이 있는 패키지가 아니에요.") };
    if !cfg!(test) {
        let app = app.clone();
        App::thread("extend-get", move || {
            crate::pieces::safely("extend", "패키지 다운로드", || {
                if let Err(e) = staged::add_book(&app, b) {
                    crate::talk::say(&app, &format!("{} 받지 못했어요. {}", tie(b.name, "을", "를"), e.msg), Value::Null);
                }
            });
        });
    }
    Ok(json!({"ok": true, "started": id}).into())
}

fn r_pick(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let out = servers::pick(st(&d["scope"]), st(&d["name"]), d["use"].as_bool())?;
    app.store.changed();
    Ok(out.into())
}

fn r_add(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    Ok(json!({"staged": staged::add(app, &d, truthy(&d["wait"]))?}).into())
}

fn r_connect(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let service = connect::find(st(&d["service"])).or_else(|| connect::named(st(&d["text"])));
    let Some(s) = service else { return bad(400, "어느 서비스인지 알아보지 못했어요.") };
    Ok(connect::connect(app, s).into())
}

fn r_check(app: &A, rq: &Rq) -> Res {
    let Some(s) = connect::find(rq.s(0)) else { return bad(404, "모르는 서비스예요.") };
    Ok(connect::connect(app, s).into())
}

fn r_later(app: &A, _: &Rq) -> Res {
    newer::later(&app.store);
    ok()
}

fn r_drop(app: &A, rq: &Rq) -> Res {
    connect::drop(app, rq.s(0));
    ok()
}

pub fn routes(r: &mut Router) {
    r.get("/extend", r_list);
    r.get("/extend/mcp/pick", |_, rq| Ok(servers::pick_view(rq.q("scope").unwrap_or("engine:claude")).into()));
    r.post("/extend/mcp/pick", r_pick);
    r.post("/extend/add", r_add);
    r.get("/extend/add/{s}", |app, rq| Ok(json!({"staged": staged::show(&app.store, rq.s(0))?}).into()));
    r.post("/extend/add/{s}/attach", |app, rq| Ok(staged::attach(app, rq.s(0))?.into()));
    r.post("/extend/add/{s}/drop", |app, rq| Ok(staged::drop_it(app, rq.s(0))?.into()));
    r.post("/extend/connect", r_connect);
    r.post("/extend/connect/{s}/check", r_check);
    r.post("/extend/connect/{s}/drop", r_drop);
    r.post("/extend/updates/later", r_later);
    r.post("/extend/{s}", r_set);
    r.post("/extend/{s}/delete", |app, rq| Ok(items::delete(app, rq.s(0))?.into()));
    r.get("/extend/{s}/log", |app, rq| Ok(items::log(app, rq.s(0))?.into()));
    r.post("/extend/{s}/get", r_get);
    r.post("/extend/{s}/update", |app, rq| Ok(json!({"staged": newer::fetch(app, rq.s(0))?}).into()));
    r.get("/extend/{s}/export", |app, rq| share::send(app, rq.s(0), rq.q_on("check")));
    r.get("/addons/{s}/export", |app, rq| share::send(app, rq.s(0), rq.q_on("check")));
    r.post("/addons/{s}/try", |app, rq| share::trial(app, rq.s(0), matches!(rq.from, Peer::Phone(_))));
}

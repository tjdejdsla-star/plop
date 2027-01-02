//! 화면이 부르는 주소. 고치는 요청은 모두 고친 뒤의 목록으로 답해, 화면이 다시 묻지 않아도 되게 한다.
use super::words::Done;
use super::{card, found, hook, server, sources, web, words, Live};
use crate::prelude::*;

/// 도는 서버를 찾았다는 물음을 닫은 때
const OFFER: &str = "server_offer_off";
const RECENT: [&str; 10] = ["id", "source", "title", "ask", "who", "trusted", "state", "thread", "job", "at"];

fn listing(app: &A) -> Value {
    let (s, live) = (&app.store, app.of::<Live>());
    let servers = server::list(s);
    let recent = s.q("SELECT * FROM signals ORDER BY id DESC LIMIT 30", []);
    let down = live.down.lock().clone();
    let shown: Vec<Value> = servers
        .iter()
        .map(|x| {
            let mut d = json!({"id": x.id, "label": x.label, "kind": "url", "do": x.way, "url": x.url});
            if x.mine {
                d["mine"] = json!(true);
            }
            let off = down.get(&x.id).filter(|d| d.key.is_some());
            d["down"] = json!(off.is_some());
            if let Some(off) = off {
                d["since"] = json!(off.since());
            }
            d
        })
        .collect();
    let found = found::known(app);
    json!({
        "sources": sources::IDS.map(|id| source(app, id, &servers)),
        "allow": sources::IDS.map(|id| (id.to_string(), json!(sources::allowed(s, id)))).into_iter().collect::<Map<_, _>>(),
        "recent": recent.iter().map(|r| Value::Object(RECENT.iter().map(|k| (k.to_string(), r.v(k).clone())).collect())).collect::<Vec<_>>(),
        "servers": shown,
        "pages": web::list(s),
        "found": found::public(&found),
        "offer": !found.is_empty() && !truthy(&s.get(OFFER)),
    })
}

fn source(app: &A, id: &'static str, servers: &[server::Server]) -> Value {
    let (s, live) = (&app.store, app.of::<Live>());
    let c = sources::read(s, id);
    let names: Vec<String> = servers.iter().map(|x| x.label.clone()).collect();
    let error = live.errors.lock().get(id).cloned();
    let mut d = json!({
        "id": id, "label": sources::label(id), "short": sources::short(id), "about": sources::about(id, c.run, &names),
        "on": c.on, "do": if c.run { "run" } else { "ask" }, "every": c.raw["every"], "last": live.last.lock().get(id), "error": error, "only": c.only(),
    });
    match id {
        "server" => d["empty"] = json!(servers.is_empty()), // 지켜볼 것이 없으면 화면이 줄을 숨긴다
        "page" => d["empty"] = json!(web::list(s).is_empty()),
        "github" => d["events"] = json!(c.events()),
        "hook" => d["hook"] = hook::info(app),
        _ => {}
    }
    d
}

/// 고친 뒤의 목록에 한 것을 더해 답한다.
fn with(app: &A, more: Value) -> Res {
    let mut out = listing(app);
    for (k, v) in more.as_object().into_iter().flatten() {
        out[k] = v.clone();
    }
    Ok(out.into())
}

fn r_source(app: &A, rq: &Rq) -> Res {
    sources::set(app, rq.s(0), &rq.json()?)?;
    with(app, json!({}))
}

fn r_allow(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    if !sources::allow(&app.store, st(&d["source"]), st(&d["who"]), d["add"] != false) {
        return bad(400, "source 와 who 를 보내 주세요.");
    }
    with(app, json!({}))
}

fn r_act(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let done = match rq.s(1) {
        "go" => card::go(app, id),
        "skip" => card::skip(app, id),
        _ => card::trust(app, id),
    };
    done.map(Into::into).ok_or(Bad::new(409, "이미 처리했거나 없는 신호예요."))
}

/// 그동안 온 신호와 그 끝. 알리지 않은 것도 까닭과 함께 보인다.
fn r_log(app: &A, _: &Rq) -> Res {
    let why = |state: &str| match state {
        "new" => "답을 기다려요",
        "go" => "맡겼어요",
        "skip" => "건너뛰었어요",
        "gone" => "자동으로 해결됐어요",
        _ => "제외 조건에 해당해 알리지 않았어요",
    };
    let rows = app.store.q("SELECT source, title, state, at FROM signals ORDER BY id DESC LIMIT 200", []);
    let items: Vec<Value> = rows.iter().map(|r| json!({"at": r.v("at"), "source": r.s("source"), "what": r.s("title"), "why": why(r.s("state"))})).collect();
    Ok(json!({"items": items}).into())
}

fn r_add(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let port = d["port"].as_u64().filter(|p| (1..65536).contains(p)).map(|p| format!("http://127.0.0.1:{p}"));
    let url = d["url"].as_str().filter(|u| !u.is_empty()).map(String::from).or(port).unwrap_or_default();
    let added = server::add(app, st(&d["label"]), &url, d["project"].as_str())?;
    with(app, json!({"added": added}))
}

fn r_remove(app: &A, rq: &Rq) -> Res {
    let Some(gone) = server::remove(app, rq.s(0)) else { return bad(404, "지켜보는 것 가운데 그런 항목은 없어요.") };
    with(app, json!({"removed": gone}))
}

/// 뺀 것을 되돌릴 때도 쓴다.
fn r_page(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (url, title, want) = (st(&d["url"]), st(&d["title"]), st(&d["want"]));
    let say = match d["every"].as_f64() {
        Some(every) => web::keep(app, url, title, want, every)?,
        None => web::add(app, url, title, want)?,
    };
    with(app, json!({"say": say}))
}

fn r_page_off(app: &A, rq: &Rq) -> Res {
    let Some(gone) = web::remove(&app.store, rq.n(0)) else { return bad(404, "지켜보는 것 가운데 그런 항목은 없어요.") };
    with(app, json!({"removed": gone}))
}

fn r_way(app: &A, rq: &Rq) -> Res {
    if !server::set_way(&app.store, rq.s(0), st(&rq.json()?["do"])) {
        return bad(400, "do 는 notify(알리기만) 또는 ask(맡길지 묻기)여야 하고, 지켜보는 항목이어야 해요.");
    }
    with(app, json!({}))
}

fn r_say(app: &A, rq: &Rq) -> Res {
    let text = head(&one_line(st(&rq.json()?["text"])), 200);
    let Some(Done { say, did, item }) = words::at_page(app, &text) else {
        return bad(400, "어느 서버인지 이름이나 주소를 함께 말해 주세요.");
    };
    with(app, json!({"say": say, "did": did, "item": item}))
}

fn r_found(app: &A, rq: &Rq) -> Res {
    Ok(json!({"found": found::public(&found::list(app, rq.q_on("fresh")))}).into())
}

fn r_offer(app: &A, rq: &Rq) -> Res {
    match truthy(&rq.json()?["on"]) {
        true => app.store.del(OFFER),
        false => app.store.set(OFFER, now() as i64),
    }
    with(app, json!({}))
}

pub fn routes(r: &mut Router) {
    r.get("/signals", |app, _| with(app, json!({})));
    r.get("/signals/log", r_log);
    r.post("/signals/server/add", r_add);
    r.post("/signals/server/say", r_say);
    r.get("/signals/server/found", r_found);
    r.post("/signals/server/offer", r_offer);
    r.post("/signals/server/{s}/remove", r_remove);
    r.post("/signals/server/{s}", r_way);
    r.post("/signals/page", r_page);
    r.post("/signals/page/{n}/remove", r_page_off);
    r.post("/signals/source/{s}", r_source);
    r.post("/signals/allow", r_allow);
    r.get("/signals/hook", |app, _| Ok(hook::info(app).into()));
    r.post("/signals/hook", hook::act);
    r.post("/signals/{n}/{go|skip|trust}", r_act);
    r.post("/signal", hook::receive);
}

//! 어느 컴퓨터인가(이름, 종류, 할 수 있는 것)와, 여러 컴퓨터를 한 목록으로(server/peers.py).
//! 폰은 컴퓨터마다 따로 이어 보고, 앱은 can 을 보고 이 컴퓨터에 없는 기능을 감춘다.
//! 다른 컴퓨터의 연결 화면에 뜬 QR 글로 한 번 붙이면, 그쪽의 내 차례와 새 결과를 함께 보고 일을 그쪽에 맡길 수 있다.
//! 그 컴퓨터의 기기 목록에 이 컴퓨터가 보이고, 거기서 끊으면 바로 끊긴다. book 이 붙여 둔 것을 적는다.
mod book;
#[cfg(test)]
mod tests;

use crate::guard;
use crate::link::far::{self, Far, Miss, Place};
use crate::link::{self, noise, pc_name};
use crate::prelude::*;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// 붙인 컴퓨터를 보러 가는 사이(초). 붙인 것이 없으면 아무 데도 가지 않는다
const EVERY: u64 = 60;
/// 맡긴 말은 그쪽에서 몇 초 뒤에 일이 된다. 다음 차례까지 없는 일처럼 보이지 않게, 맡긴 뒤에는 이만큼씩 쉬며 더 본다
const SOON: [u64; 3] = [2, 6, 20];
const ITEMS: usize = 40;

/// 컴퓨터마다 다를 수 있는 것: 앱이 아는 이름, 그것을 하는 조각. 조각이 들어 있으면 할 수 있다.
const CAN: [(&str, &str); 6] =
    [("screen", "macview"), ("allow", "macask"), ("terminal", "term"), ("awake", "awake"), ("ports", "ports"), ("update", "selfupdate")];

/// 마지막으로 보고 온 모습. 켜져 있는 동안만 기억한다.
#[derive(Default)]
struct Seen {
    all: Mutex<Map<String, Value>>,
    going: AtomicBool,
}

pub fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "mac",
        os => os,
    }
}

fn can() -> Value {
    let have = crate::pieces::features();
    CAN.iter().map(|(name, piece)| (name.to_string(), json!(have.contains_key(*piece)))).collect::<Map<_, _>>().into()
}

/// 이 컴퓨터 한 대(GET /health 의 computer). 폰이 잇고 나서 한 번 읽는다.
pub fn me() -> Value {
    json!({"name": pc_name(), "os": os(), "version": crate::app::VERSION, "can": can()})
}

// ---------------------------------------------------------------- 보고 오기
/// 이어져 있는 동안 물어 온 것. 닿지 않으면 까닭만.
async fn look(mine: noise::Raw, to: &Place) -> (Value, Option<Place>) {
    let mut far = match far::call(mine, to, None).await {
        Ok(far) => far,
        Err(why) => return (json!({"online": false, "at": now(), "error": said(&why)}), None),
    };
    let moved = moved(&far, to);
    let asked = async {
        let (health, inbox) = (far.ask("GET", "/health", None).await?.1, far.ask("GET", "/inbox", None).await?.1);
        let count = |k: &str| inbox[k].as_array().map_or(0, Vec::len);
        let line = |phase: &str, x: &Value| json!({"id": x["id"], "title": x["title"], "phase": phase, "sub": x["sub"]});
        let rows = |k: &'static str| inbox[k].as_array().cloned().unwrap_or_default().into_iter().map(move |x| line(k, &x));
        let running = |x: Value| json!({"id": x["id"], "title": x["title"], "phase": "run", "sub": x["sub"]});
        let runs = inbox["running"].as_array().cloned().unwrap_or_default().into_iter().map(running);
        let items: Vec<Value> = rows("me").chain(runs).chain(rows("new")).take(ITEMS).collect();
        let running = inbox["running"].as_array().map_or_else(|| i64::from(health["worker"] == "busy"), |r| r.len() as i64);
        Ok::<Value, Miss>(json!({
            "online": true, "at": now(), "via": far.via, "version": health["version"], "computer": health["computer"],
            "running": running, "me": count("me"), "new": count("new"), "items": items,
        }))
    }
    .await;
    far.bye().await;
    (asked.unwrap_or_else(|why| json!({"online": false, "at": now(), "error": said(&why)})), moved)
}

/// 그쪽이 악수에서 알려 준 지금의 주소. 달라졌으면 다음부터 그리로 간다(QR 을 다시 찍지 않게). 방금 닿은 주소는 그쪽이 모르는 길일 수 있어 맨 앞에 남긴다.
fn moved(far: &Far, was: &Place) -> Option<Place> {
    let relay = Some(st(&far.hello["relay"]).trim_end_matches('/')).filter(|r| !r.is_empty()).unwrap_or(&was.relay);
    let told = far.hello["lan"].as_array().into_iter().flatten().map(|h| head(st(h), 60)).filter(|h| far.near.as_ref() != Some(h));
    let lan: Vec<String> = far.near.clone().into_iter().chain(told).take(6).collect();
    let new = Place { relay: relay.into(), lan: if lan.is_empty() { was.lan.clone() } else { lan }, ..was.clone() };
    (new != *was).then_some(new)
}

fn said(why: &Miss) -> &'static str {
    match why {
        Miss::Refused(w) if w == "unknown-device" => "그 컴퓨터의 연결 목록에서 지워졌어요",
        Miss::Refused(_) => "그 컴퓨터가 받지 않았어요",
        Miss::Away => "닿지 않아요",
    }
}

/// 한 대를 보고 와서 적어 둔다.
async fn visit(app: &A, name: &str) {
    let s = &app.store;
    let (Some(to), Ok(mine)) = (book::all(s).get(name).and_then(book::place), book::mine(s)) else { return };
    let (seen, moved) = look(mine, &to).await;
    if let Some(new) = moved.filter(|_| book::all(s).contains_key(name)) {
        book::moved(s, name, &new);
    }
    app.of::<Seen>().all.lock().insert(name.into(), seen);
    s.changed();
}

fn tick(app: &A) {
    let seen = app.of::<Seen>();
    if book::all(&app.store).is_empty() || seen.going.swap(true, Ordering::SeqCst) {
        return;
    }
    let a = app.clone();
    app.rt.spawn(async move {
        for name in book::all(&a.store).keys() {
            visit(&a, name).await;
        }
        a.of::<Seen>().going.store(false, Ordering::SeqCst);
    });
}

/// 방금 일을 맡긴 컴퓨터를 몇 번 더 보고 온다.
fn follow(app: &A, name: String) {
    let a = app.clone();
    app.rt.spawn(async move {
        for wait in SOON {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            visit(&a, &name).await;
        }
    });
}

// ---------------------------------------------------------------- 목록
fn list(app: &A) -> Value {
    let seen = app.of::<Seen>().all.lock().clone();
    let line = |name: &String| {
        let mut d = json!({"name": name, "online": false});
        for k in ["online", "at", "running", "me", "new", "via", "error", "version", "computer"] {
            if let Some(v) = seen.get(name).and_then(|c| c.get(k)).filter(|v| !v.is_null()) {
                d[k] = v.clone();
            }
        }
        d
    };
    json!({"me": pc_name(), "computer": me(), "peers": book::all(&app.store).keys().map(line).collect::<Vec<_>>()})
}

fn r_list(app: &A, _: &Rq) -> Res {
    Ok(list(app).into())
}

/// 모든 컴퓨터의 내 차례와 새 결과를 한 목록으로.
fn r_all(app: &A, _: &Rq) -> Res {
    let b = crate::threads::inbox::brief(&app.store);
    let here = |phase: &str, x: &Value| json!({"mac": pc_name(), "here": true, "id": x["id"], "title": x["title"], "phase": phase, "sub": x["sub"]});
    let mut items: Vec<Value> = b.me.iter().map(|x| here("me", x)).chain(b.new.iter().map(|x| here("new", x))).collect();
    let (names, seen) = (book::all(&app.store), app.of::<Seen>().all.lock().clone());
    for name in names.keys() {
        for x in seen.get(name).and_then(|c| c["items"].as_array()).into_iter().flatten() {
            items.push(json!({"mac": name, "here": false, "id": x["id"], "title": x["title"], "phase": x["phase"], "sub": x["sub"]}));
        }
    }
    items.sort_by_key(|x| x["phase"] != "me");
    Ok(json!({"items": items, "macs": std::iter::once(pc_name()).chain(names.keys().cloned()).collect::<Vec<_>>()}).into())
}

/// 붙인 컴퓨터가 있을 때만 상태에 싣는다.
fn state(app: &A, out: &mut Map<String, Value>) {
    let names = book::all(&app.store);
    if names.is_empty() {
        return;
    }
    let seen = app.of::<Seen>().all.lock().clone();
    let line = |n: &String| {
        let c = seen.get(n).cloned().unwrap_or_default();
        json!({"name": n, "online": c["online"] == true, "running": int(&c["running"]), "me": int(&c["me"])})
    };
    out.insert("macs".into(), names.keys().map(line).collect());
}

// ---------------------------------------------------------------- 붙이기, 떼기, 맡기기
/// 사람만 컴퓨터를 붙이고 뗀다. 맡긴 일이 다른 컴퓨터로 손을 뻗지 못하게.
fn person(app: &A, rq: &Rq) -> Result<(), Bad> {
    if guard::sent_by_job(app, rq) {
        return bad(403, "컴퓨터를 붙이고 떼는 것은 plop 화면에서 직접 해 주세요.");
    }
    Ok(())
}

/// POST /peers {qr}
fn r_pair(app: &A, rq: &Rq) -> Res {
    person(app, rq)?;
    let (to, word, called) = book::read_qr(st(&rq.json()?["qr"]))?;
    if link::of(app).is_some_and(|l| l.face() == to.key) {
        return bad(400, "이 컴퓨터의 QR 이에요. 붙일 컴퓨터의 연결 화면에서 복사해 주세요.");
    }
    let mine = book::mine(&app.store).map_err(|e| Bad::new(500, format!("연결 열쇠를 적어 두지 못했어요: {e}")))?;
    let far = app.rt.block_on(far::call(mine, &to, Some(&word))).map_err(|why| match why {
        Miss::Away => Bad::new(502, "그 컴퓨터에 닿지 않아요. 켜져 있는지, 두 컴퓨터가 인터넷에 이어져 있는지 봐 주세요."),
        Miss::Refused(w) if w == "too-many-devices" => Bad::new(403, "그 컴퓨터에 이어 둔 기기가 너무 많아요. 안 쓰는 것을 먼저 끊어 주세요."),
        Miss::Refused(_) => Bad::new(403, "그 컴퓨터가 받지 않았어요. QR 은 10분 안에 한 번만 쓸 수 있어요. 새로 띄워 주세요."),
    })?;
    let name = Some(st(&far.hello["mac"])).filter(|n| !n.is_empty()).unwrap_or(&called).to_string();
    let name = book::add(&app.store, &pc_name(), &name, &moved(&far, &to).unwrap_or(to), &far.hello["device"])?;
    app.rt.block_on(async {
        far.bye().await;
        visit(app, &name).await;
    });
    let peer = list(app)["peers"].as_array().and_then(|all| all.iter().find(|p| p["name"] == name.as_str()).cloned());
    Ok(json!({"ok": true, "peer": peer}).into())
}

/// POST /peers/<이름>/forget
fn r_forget(app: &A, rq: &Rq) -> Res {
    person(app, rq)?;
    if !book::drop(&app.store, rq.s(0)) {
        return bad(404, "그런 컴퓨터는 붙여 두지 않았어요.");
    }
    app.of::<Seen>().all.lock().shift_remove(rq.s(0));
    app.store.changed();
    let mut out = list(app);
    out["ok"] = json!(true);
    Ok(out.into())
}

/// 어디에 맡길까: 이름이면 그 컴퓨터, "auto" 면 여기가 바쁘고 저쪽이 놀 때만. 여기면 None.
fn pick(app: &A, to: &str) -> Result<Option<String>, Bad> {
    let all = book::all(&app.store);
    if to.is_empty() || to == "here" || to == pc_name() {
        return Ok(None);
    }
    if to != "auto" {
        return if all.contains_key(to) { Ok(Some(to.into())) } else { bad(404, "그런 컴퓨터는 붙여 두지 않았어요.") };
    }
    if crate::work::running(app).len() < 2 {
        return Ok(None);
    }
    let seen = app.of::<Seen>().all.lock().clone();
    Ok(all.keys().find(|n| seen.get(*n).is_some_and(|c| c["online"] == true && int(&c["running"]) == 0)).cloned())
}

/// 이 컴퓨터의 번호나 자리를 가리키는 말. 다른 컴퓨터에 넘기면 엉뚱한 스레드나 폴더가 된다.
fn bound(d: &Value) -> bool {
    ["thread", "about", "folder", "to", "refs"].iter().any(|k| truthy(&d[*k]))
}

/// POST /capture 의 mac: 고른 컴퓨터의 plop 에 넘긴다. 여기서 할 것이면 None.
pub fn hand(app: &A, d: &Value) -> Result<Option<Value>, Bad> {
    let Some(name) = pick(app, st(&d["mac"]).trim())? else { return Ok(None) };
    if bound(d) {
        return if d["mac"] == "auto" {
            Ok(None)
        } else {
            bad(409, "이 컴퓨터의 스레드·결과·폴더에 딸린 말은 다른 컴퓨터에 맡길 수 없어요. 새로 맡겨 주세요.")
        };
    }
    let s = &app.store;
    let (Some(to), Ok(mine)) = (book::all(s).get(&name).and_then(book::place), book::mine(s)) else {
        return bad(500, "그 컴퓨터의 열쇠를 읽지 못했어요. 떼었다가 다시 붙여 주세요.");
    };
    let mut body = d.clone();
    for k in ["mac", "preset"] {
        body.as_object_mut().map(|b| b.shift_remove(k)); // 저장해 둔 말의 값은 이미 채워져 있다
    }
    let far = app.rt.block_on(far::call(mine, &to, None)).map_err(|why| Bad::new(502, format!("{name}: {}. 맡기지 않았어요.", said(&why))))?;
    let got = app.rt.block_on(async {
        let mut far = far;
        let got = far.ask("POST", "/capture", Some(&body)).await;
        far.bye().await;
        got
    });
    let lost = |_| Bad::new(502, format!("{name}에서 답이 오지 않았어요. 맡겨졌는지 그 컴퓨터에서 확인해 주세요."));
    let (code, mut out) = got.map_err(lost)?;
    if code >= 400 {
        let why = Some(st(&out["error"])).filter(|e| !e.is_empty()).unwrap_or("그 컴퓨터가 받지 않았어요");
        return Err(Bad::new(u16::try_from(code).unwrap_or(502), why.to_string()));
    }
    out["mac"] = json!(name);
    follow(app, name);
    Ok(Some(out))
}

pub const PIECE: Piece = Piece {
    name: "peers",
    routes: |r| {
        r.get("/peers", r_list);
        r.get("/peers/all", r_all);
        r.post("/peers", r_pair);
        r.post("/peers/{s}/forget", r_forget);
    },
    state,
    every: EVERY,
    tick,
    ..Piece::NONE
};

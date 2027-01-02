//! 어느 컴퓨터인가(이름, 종류, 할 수 있는 것)와, 여러 컴퓨터를 한 목록으로(server/peers.py).
//! 폰은 컴퓨터마다 따로 이어 보고, 앱은 can 을 보고 이 컴퓨터에 없는 기능을 감춘다.
//! 다른 컴퓨터의 연결 화면에 뜬 QR 글로 한 번 붙이면, 그쪽의 내 차례와 새 결과를 함께 보고 일을 그쪽에 맡길 수 있다.
//! 그 컴퓨터의 기기 목록에 이 컴퓨터가 보이고, 거기서 끊으면 바로 끊긴다. book 이 붙여 둔 것을 적고,
//! road 가 그 컴퓨터로 가는 길을 쥐고, screen 이 그 컴퓨터의 화면을 이 컴퓨터에서 열어 주고, watch 가 창에서 쓰는 컴퓨터를 지켜본다.
mod book;
mod road;
pub mod screen;
#[cfg(test)]
mod tests;
pub mod watch;

use crate::guard;
use crate::http::Peer;
use crate::link::far::Miss;
use crate::link::pipe::Pipe;
use crate::link::{self, pc_name};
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
async fn look(app: &A, name: &str) -> Result<Value, Miss> {
    let pipe = road::to(app, name).await?;
    let (health, inbox) = (pipe.json("GET", "/health", None).await?.1, pipe.json("GET", "/inbox", None).await?.1);
    let count = |k: &str| inbox[k].as_array().map_or(0, Vec::len);
    let line = |phase: &str, x: &Value| json!({"id": x["id"], "title": x["title"], "phase": phase, "sub": x["sub"]});
    let rows = |k: &'static str| inbox[k].as_array().cloned().unwrap_or_default().into_iter().map(move |x| line(k, &x));
    let running = |x: Value| json!({"id": x["id"], "title": x["title"], "phase": "run", "sub": x["sub"]});
    let runs = inbox["running"].as_array().cloned().unwrap_or_default().into_iter().map(running);
    let items: Vec<Value> = rows("me").chain(runs).chain(rows("new")).take(ITEMS).collect();
    let running = inbox["running"].as_array().map_or_else(|| i64::from(health["worker"] == "busy"), |r| r.len() as i64);
    Ok(json!({
        "online": true, "at": now(), "via": pipe.via, "version": health["version"], "computer": health["computer"],
        "running": running, "me": count("me"), "new": count("new"), "items": items,
    }))
}

fn said(why: &Miss) -> &'static str {
    match why {
        Miss::Refused(w) if w == "unknown-device" => "그 컴퓨터의 연결 목록에서 지워졌어요",
        Miss::Refused(_) => "그 컴퓨터가 받지 않았어요",
        Miss::Keyless => "연결 키를 읽지 못했어요. 연결을 해제한 뒤 다시 연결해 주세요",
        Miss::Away => "연결되지 않아요",
    }
}

/// 한 대를 보고 와서 적어 둔다.
async fn visit(app: &A, name: &str) {
    let seen = look(app, name).await.unwrap_or_else(|why| json!({"online": false, "at": now(), "error": said(&why)}));
    if book::all(&app.store).contains_key(name) {
        let items = seen["items"].as_array().cloned();
        app.of::<Seen>().all.lock().insert(name.into(), seen);
        app.store.changed();
        if let Some(items) = items {
            watch::seen(app, name, &items);
        }
    }
}

fn tick(app: &A) {
    screen::tidy(app);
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

/// 붙여 둔 컴퓨터의 이름들.
pub fn names(app: &A) -> Vec<String> {
    book::all(&app.store).keys().cloned().collect()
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
        return bad(403, "컴퓨터 연결과 해제는 plop 화면에서 직접 해 주세요.");
    }
    Ok(())
}

/// 주소에 적힌 때는 실패했을 때만 본다. 두 컴퓨터의 시계가 달라도 허용 여부는 발급한 쪽이 정한다.
fn pair_error(why: Miss, qr: &str) -> Bad {
    let expired = || qr.trim().split('&').find_map(|s| s.strip_prefix("until=")?.parse::<u64>().ok()).is_some_and(|t| t <= now() as u64);
    match why {
        Miss::Refused(w) if w == "too-many-devices" => Bad::new(403, "그 컴퓨터에 연결된 기기가 너무 많아요. 사용하지 않는 기기의 연결을 먼저 해제해 주세요."),
        Miss::Away | Miss::Refused(_) if expired() => Bad::new(410, "연결 주소가 만료됐어요. 상대 컴퓨터에서 새 주소를 복사해 주세요"),
        Miss::Away => Bad::new(502, "상대 컴퓨터에 닿지 않아요. plop 설정의 ‘기기’에서 연결을 기다리고 있는지 확인해 주세요"),
        Miss::Refused(w) if w == "pair-expired" => Bad::new(403, "이미 썼거나 취소·만료된 주소예요. 상대 컴퓨터에서 새 주소를 복사해 주세요"),
        Miss::Refused(_) | Miss::Keyless => Bad::new(403, "그 컴퓨터가 받지 않았어요. 연결 주소는 한 번만 쓸 수 있고 때가 지나면 못 써요. 새로 복사해 주세요."),
    }
}

/// POST /peers {qr}
fn r_pair(app: &A, rq: &Rq) -> Res {
    person(app, rq)?;
    let body = rq.json()?;
    let qr = st(&body["qr"]);
    let (to, word, called) = book::read_qr(qr)?;
    if link::of(app).is_some_and(|l| l.face() == to.key) {
        return bad(400, "이 컴퓨터의 연결 주소예요. 연결할 컴퓨터에서 복사해 주세요.");
    }
    let mine = book::mine(&app.store).map_err(|e| Bad::new(500, format!("연결 키를 저장하지 못했어요: {e}")))?;
    let pipe = app.rt.block_on(Pipe::open(mine, &to, Some(&word))).map_err(|why| pair_error(why, qr))?;
    let name = Some(st(&pipe.hello["mac"])).filter(|n| !n.is_empty()).unwrap_or(&called).to_string();
    let name = book::add(&app.store, &pc_name(), &name, &book::now_at(&pipe, &to).unwrap_or(to), &pipe.hello["device"])?;
    drop(pipe);
    road::forget(app, &name);
    app.rt.block_on(visit(app, &name));
    let peer = list(app)["peers"].as_array().and_then(|all| all.iter().find(|p| p["name"] == name.as_str()).cloned());
    Ok(json!({"ok": true, "peer": peer}).into())
}

/// POST /peers/<이름>/forget
fn r_forget(app: &A, rq: &Rq) -> Res {
    person(app, rq)?;
    if !book::drop(&app.store, rq.s(0)) {
        return bad(404, "연결된 컴퓨터가 아니에요.");
    }
    app.of::<Seen>().all.lock().shift_remove(rq.s(0));
    screen::forget(app, rq.s(0));
    road::forget(app, rq.s(0));
    app.store.changed();
    let mut out = list(app);
    out["ok"] = json!(true);
    Ok(out.into())
}

/// POST /peers/<이름>/open → {url}. 그 컴퓨터의 plop 화면으로 들어가는 한 번짜리 주소.
fn r_open(app: &A, rq: &Rq) -> Res {
    person(app, rq)?;
    if !matches!(rq.from, Peer::Local(_)) {
        return bad(403, "다른 컴퓨터의 화면은 이 컴퓨터에서만 열 수 있어요.");
    }
    Ok(json!({"ok": true, "url": screen::open(app, rq.s(0))?}).into())
}

/// 어디에 맡길까: 이름이면 그 컴퓨터, "auto" 면 여기가 바쁘고 저쪽이 놀 때만. 여기면 None.
fn pick(app: &A, to: &str) -> Result<Option<String>, Bad> {
    let all = book::all(&app.store);
    if to.is_empty() || to == "here" || to == pc_name() {
        return Ok(None);
    }
    if to != "auto" {
        return if all.contains_key(to) { Ok(Some(to.into())) } else { bad(404, "연결된 컴퓨터가 아니에요.") };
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
            bad(409, "이 컴퓨터의 스레드·결과·폴더와 관련된 요청은 다른 컴퓨터에 맡길 수 없어요. 새로 맡겨 주세요.")
        };
    }
    let mut body = d.clone();
    for k in ["mac", "preset"] {
        body.as_object_mut().map(|b| b.shift_remove(k)); // 저장해 둔 말의 값은 이미 채워져 있다
    }
    crate::taken::up::inline(&mut body["files"])?;
    let pipe = app.rt.block_on(road::to(app, &name)).map_err(|why| Bad::new(502, format!("{name}: {}. 맡기지 않았어요.", said(&why))))?;
    let got = app.rt.block_on(pipe.json("POST", "/capture", Some(&body)));
    let lost = |_| Bad::new(502, format!("{name}에서 답이 오지 않았어요. 맡겨졌는지 그 컴퓨터에서 확인해 주세요."));
    let (code, mut out) = got.map_err(lost)?;
    if code >= 400 {
        let why = Some(st(&out["error"])).filter(|e| !e.is_empty()).unwrap_or("그 컴퓨터가 받지 않았어요");
        return Err(Bad::new(code, why.to_string()));
    }
    out["mac"] = json!(name);
    follow(app, name);
    Ok(Some(out))
}

pub const PIECE: Piece = Piece {
    name: "peers",
    also: &[("peers_open", 1)],
    routes: |r| {
        r.get("/peers", r_list);
        r.get("/peers/all", r_all);
        r.post("/peers", r_pair);
        r.post("/peers/{s}/forget", r_forget);
        r.post("/peers/{s}/open", r_open);
    },
    start: watch::start,
    state,
    every: EVERY,
    tick,
    ..Piece::NONE
};

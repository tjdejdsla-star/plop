//! 다른 컴퓨터에서 접수한 뒤 답만 사라진 경우. 처음 한 번만 원문을 보낸다.
//! 다음부터는 같은 기기에 번호와 내용 지문만 보내 접수증을 읽는다.
//! 큰 응답은 기존 300건 한도에 따르고, 재전송을 막는 표에는 첨부나 본문을 넣지 않는다.
use super::{book, follow, road, said};
use crate::link::pipe::Pipe;
use crate::prelude::*;
use crate::talk::once;
use std::sync::Arc;
#[cfg(test)]
mod tests;
#[cfg(test)]
type Sim = Arc<dyn Fn(&str, &Value) -> Option<(u16, Value)> + Send + Sync>;
#[cfg(test)]
#[derive(Default)]
struct Fixture(parking_lot::Mutex<Option<Sim>>);

enum Channel {
    Linked(Arc<Pipe>),
    #[cfg(test)]
    Simulated(Sim),
}

impl Channel {
    async fn open(app: &A, name: &str, expected: &str) -> Result<Self, Bad> {
        #[cfg(test)]
        if let Some(send) = app.of::<Fixture>().0.lock().clone() {
            return Ok(Self::Simulated(send));
        }
        let pipe = road::to(app, name).await.map_err(|why| Bad::new(502, format!("{name}: {}.", said(&why))))?;
        if fingerprint(&pipe.destination) != expected {
            return bad(409, "연결한 컴퓨터가 바뀌었어요. 다시 골라 주세요.");
        }
        Ok(Self::Linked(pipe))
    }

    async fn post(&self, path: &str, body: &Value) -> Option<(u16, Value)> {
        match self {
            Self::Linked(p) => p.json("POST", path, Some(body)).await.ok(),
            #[cfg(test)]
            Self::Simulated(send) => send(path, body),
        }
    }
}

const CHECK: &str = "/capture/receipt";
const STALE: &str = "접수 기록을 확인할 수 없어요. 그 컴퓨터의 작업 목록을 먼저 확인해 주세요. 중복을 막기 위해 다시 보내지 않았어요.";
const LIMIT: f64 = 7.0 * 86400.0;

pub(crate) fn init(s: &Store) {
    s.script(
        "CREATE TABLE IF NOT EXISTS capture_routes(
        rid TEXT PRIMARY KEY, digest TEXT NOT NULL, origin TEXT NOT NULL, peer TEXT NOT NULL, target TEXT NOT NULL,
        wire TEXT NOT NULL, state TEXT NOT NULL, sent REAL NOT NULL, next REAL NOT NULL);
        CREATE INDEX IF NOT EXISTS capture_route_check ON capture_routes(state,next);",
    );
}

pub(crate) fn receipt(s: &Store, origin: &str, d: &Value) -> Result<Value, Bad> {
    let (rid, wire) = (st(&d["rid"]), st(&d["digest"]));
    if !once::valid(rid) || wire.len() != 64 || !wire.bytes().all(|b| b.is_ascii_hexdigit()) {
        return bad(400, "보내기 번호와 내용을 확인해 주세요.");
    }
    let row = s.one("SELECT digest,reply FROM capture_receipts WHERE rid=? AND origin=?", (rid, origin));
    match row {
        None => Ok(json!({"state":"missing"})),
        Some(r) if r.s("digest") != wire => bad(409, "같은 번호로 다른 내용이 왔어요."),
        Some(r) if r.v("reply").is_null() => Ok(json!({"state":"receiving"})),
        Some(r) if !r.json("reply").is_object() => Ok(json!({"state":"unknown"})),
        Some(r) => Ok(json!({"state":"received","reply":r.json("reply")})),
    }
}

/// 번호를 넣지 않던 옛 단축어와 클라이언트. 같은 기기에서 같은 내용의 접수를
/// 아직 기다리는 동안만 번호를 공유한다. 접수 확인 뒤의 새 부탁은 별건이다.
pub(crate) fn number_legacy(s: &Store, body: &mut Map<String, Value>, origin: &str) -> Result<Option<(String, String)>, Bad> {
    let mac = body.get("mac").map(st).unwrap_or("").trim();
    if mac.is_empty() || mac == "here" || body.get("rid").is_some_and(|id| !st(id).is_empty()) {
        return Ok(None);
    }
    let key = format!("capture_pending:{origin}:{}", once::digest(body));
    let _guard = s.lock();
    s.x("INSERT OR IGNORE INTO kv(k,v) VALUES(?,?)", (&key, json!(format!("compat-{}", token(32))).to_string()));
    let rid = s.get(&key);
    let id = rid.as_str().filter(|id| once::valid(id)).ok_or_else(|| Bad::new(500, "보내기 번호를 저장하지 못했어요."))?.to_string();
    body.insert("rid".into(), rid);
    Ok(Some((key, id)))
}

pub(crate) fn release_legacy(s: &Store, key: &str, id: &str, received: bool) {
    if received || route(s, id).is_none() {
        s.x("DELETE FROM kv WHERE k=? AND v=?", (key, json!(id).to_string()));
    }
}

fn route(s: &Store, rid: &str) -> Option<Row> {
    s.one("SELECT * FROM capture_routes WHERE rid=?", [rid])
}

fn pending(name: &str) -> Bad {
    Bad::new(503, format!("{name}에 보낸 일의 접수 여부를 확인하고 있어요. 새로 보내지 않아도 돼요."))
}

fn reserve(s: &Store, name: &str, target: &str, body: &Value) -> Result<Row, Bad> {
    let rid = st(&body["rid"]);
    if !once::valid(rid) {
        return bad(400, "다른 컴퓨터에 맡길 때는 보내기 번호가 필요해요.");
    }
    let wire = once::digest(body.as_object().ok_or_else(|| Bad::new(400, "보낼 내용을 확인해 주세요."))?);
    // capture에 먼저 들어온 본문의 지문과 전송 직전(프리셋·첨부를 푼 뒤)의 지문이 다르다.
    let count = s.x(
        "INSERT OR IGNORE INTO capture_routes(rid,digest,origin,peer,target,wire,state,sent,next)
        SELECT rid,digest,COALESCE(origin,''),?,?,?,'checking',?,? FROM capture_receipts WHERE rid=? AND reply IS NULL",
        (name, target, wire, now(), now() + 60.0, rid),
    );
    if count != 1 {
        return bad(409, "전송 기록을 저장하지 못해 새로 보내지 않았어요.");
    }
    route(s, rid).ok_or_else(|| Bad::new(500, "보내기 기록을 읽지 못했어요."))
}

fn fingerprint(key: &[u8; 32]) -> String {
    sha256_hex(key)
}

pub(super) fn send(app: &A, name: &str, body: &Value) -> Result<Value, Bad> {
    let target = book::all(&app.store).get(name).and_then(book::place).ok_or_else(|| Bad::new(404, "연결된 컴퓨터가 아니에요."))?;
    let dest = fingerprint(&target.key);
    let pipe = app.rt.block_on(Channel::open(app, name, &dest))?;
    let r = reserve(&app.store, name, &dest, body)?;
    let answer = app.rt.block_on(pipe.post("/capture", body));
    match accepted(app, &r, answer)? {
        Some(out) => Ok(out),
        None => app.rt.block_on(query(app, &r)),
    }
}

// 타임아웃, 빈 본문, 중계 오류는 수락도 거절도 아니다. 재전송으로 확인하지 않는다.
fn accepted(app: &A, r: &Row, answer: Option<(u16, Value)>) -> Result<Option<Value>, Bad> {
    match answer {
        Some((200..=299, v)) if valid(&v) => complete(app, r, v).map(Some),
        Some((code @ 400..=499, v)) if code != 408 && !st(&v["error"]).is_empty() => {
            manual(&app.store, r);
            bad(code, head(st(&v["error"]), 360))
        }
        _ => Ok(None),
    }
}

fn valid(v: &Value) -> bool {
    let id = |v: &Value| v.as_i64().is_some_and(|n| (1..=9_007_199_254_740_991).contains(&n));
    if !v["error"].is_null() || v.get("ok").is_some_and(|x| x != true) {
        return false;
    }
    if let Some(parts) = v.get("parts") {
        let Some(jobs) = parts.as_array() else { return false };
        if !jobs.is_empty() {
            return jobs.iter().all(|job| id(&job["id"]));
        }
    }
    [("talk", "id"), ("talk", "reply_id"), ("route", "me_id"), ("route", "trace_id"), ("memo", "id"), ("msg", "id")].iter().any(|&(k, n)| id(&v[k][n]))
}

fn manual(s: &Store, r: &Row) {
    s.x("UPDATE capture_routes SET state='manual' WHERE rid=? AND state='checking'", [r.s("rid")]);
}

fn complete(app: &A, r: &Row, mut out: Value) -> Result<Value, Bad> {
    let (s, rid, name) = (&app.store, r.s("rid"), r.s("peer"));
    out["mac"] = json!(name);
    {
        let c = s.lock();
        let tx = c.unchecked_transaction().map_err(|_| pending(name))?;
        let first = s.x("UPDATE capture_routes SET state='received' WHERE rid=? AND state='checking'", [rid]);
        if first == 0 {
            return s
                .one("SELECT reply FROM capture_receipts WHERE rid=? AND digest=? AND origin=?", (rid, r.s("digest"), r.s("origin")))
                .map(|row| row.json("reply"))
                .filter(valid)
                .ok_or_else(|| Bad::new(409, STALE));
        }
        let hit = s.x(
            "INSERT INTO capture_receipts(rid,digest,origin,reply) VALUES(?,?,?,?)
            ON CONFLICT(rid) DO UPDATE SET reply=excluded.reply WHERE digest=excluded.digest AND origin=excluded.origin",
            (rid, r.s("digest"), r.s("origin"), out.to_string()),
        );
        if hit != 1 || tx.commit().is_err() {
            return Err(pending(name));
        }
    }
    once::trim(s);
    s.changed();
    follow(app, name.into());
    Ok(out)
}

pub(crate) fn resume(app: &A, body: &Map<String, Value>, origin: &str) -> Result<Option<Value>, Bad> {
    let Some(rid) = body.get("rid").and_then(Value::as_str).filter(|v| once::valid(v)) else { return Ok(None) };
    let Some(r) = route(&app.store, rid) else { return Ok(None) };
    if r.s("origin") != origin || r.s("digest") != once::digest(body) {
        return bad(409, "앞서 보낸 번호와 내용 또는 보낸 기기가 달라요. 원래 요청을 확인해 주세요.");
    }
    app.rt.block_on(query(app, &r)).map(Some)
}

fn request(r: &Row) -> Value {
    json!({"rid":r.s("rid"),"digest":r.s("wire")})
}

async fn query(app: &A, r: &Row) -> Result<Value, Bad> {
    let (s, name) = (&app.store, r.s("peer"));
    if r.s("state") != "checking" || now() - r.f("sent") > LIMIT {
        manual(s, r);
        return bad(409, STALE);
    }
    let same = book::all(s).get(name).and_then(book::place).is_some_and(|p| fingerprint(&p.key) == r.s("target"));
    if !same {
        return bad(409, format!("{name}의 연결이 바뀌었어요. 원래 기기에서 접수를 확인해 주세요."));
    }
    let pipe = Channel::open(app, name, r.s("target")).await.map_err(|_| pending(name))?;
    recovered(app, r, pipe.post(CHECK, &request(r)).await)
}

fn recovered(app: &A, r: &Row, answer: Option<(u16, Value)>) -> Result<Value, Bad> {
    match answer {
        Some((200, mut v)) if v["state"] == "received" && valid(&v["reply"]) => complete(app, r, v["reply"].take()),
        Some((200, v)) if matches!(st(&v["state"]), "unknown" | "missing") => {
            manual(&app.store, r);
            bad(409, STALE)
        }
        Some((401 | 403 | 404 | 409, _)) => {
            manual(&app.store, r);
            bad(409, STALE)
        }
        _ => Err(pending(r.s("peer"))),
    }
}

/// 다시 켜진 경우에도 통신이 돌아오면 접수 여부만 확인한다. 느린 한 기기가
/// 다른 보통 상태 조회를 가로막지 않도록 한 번에 소수만 조회한다.
pub(super) async fn check_pending(app: &A) {
    let s = &app.store;
    for r in s.q("SELECT * FROM capture_routes WHERE state='checking' AND next<=? ORDER BY next LIMIT 4", [now()]) {
        let wait = ((now() - r.f("sent")) / 2.0).clamp(15.0, 1800.0);
        if s.x("UPDATE capture_routes SET next=? WHERE rid=? AND next=? AND state='checking'", (now() + wait, r.s("rid"), r.f("next"))) == 1 {
            let a = app.clone();
            app.rt.spawn(async move {
                let _ = query(&a, &r).await;
            });
        }
    }
}

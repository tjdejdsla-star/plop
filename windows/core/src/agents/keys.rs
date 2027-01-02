//! 좁은 키: 바깥 프로그램 하나에 주는, 정한 일만 되는 키(server/bridges.py 902). 만들 때 한 번만 보여 주고 지문만 남긴다.
//!
//! 이 PC 안의 프로그램은 키 없이도 부탁할 수 있다. 좁은 키로 온 것은 권한 단계와 폴더를 고르지 못하고,
//! 바깥 AI 의 도구(outside.rs)는 그 키로 맡긴 일만 본다.
use crate::prelude::*;

const KEYS: &str = "extend_keys";
const MARK: &str = "plp_";
const HEADER: &str = "x-plop-key";
const MOST: usize = 20;
/// 앞의 둘은 /capture 와 /signal, 나머지는 바깥 AI 의 도구
pub const SCOPES: [&str; 5] = ["capture", "signal", "status", "result", "answer"];

fn print(key: &str) -> String {
    sha256_hex(format!("plop-scoped:{key}").as_bytes())
}

fn all(s: &Store) -> Map<String, Value> {
    s.get(KEYS).as_object().cloned().unwrap_or_default()
}

/// 이 요청에 든 좁은 키의 이름. 그 범위가 있는 키일 때만.
pub fn owner(s: &Store, rq: &Rq, scope: &str) -> Option<String> {
    let key = rq.header(HEADER).filter(|k| k.starts_with(MARK))?;
    let _one = s.lock();
    let (print, mut keys) = (print(key), all(s));
    let (name, k) = keys.iter_mut().find(|(_, k)| k["hash"] == print.as_str())?;
    if !k["scope"].as_array().is_some_and(|l| l.iter().any(|x| x == scope)) {
        return None;
    }
    let name = name.clone();
    // 부를 때마다 적지 않고 1분에 한 번만
    if now() - num(&k["used"]) > 60.0 {
        k["used"] = json!(now() as i64);
        s.set(KEYS, keys);
    }
    Some(name)
}

/// 좁은 키로 온 요청인가. 키가 틀렸거나 이 범위가 없으면 401.
pub fn narrow(app: &A, rq: &Rq, scope: &str) -> Result<bool, Bad> {
    if !rq.header(HEADER).is_some_and(|k| k.starts_with(MARK)) {
        return Ok(false);
    }
    match owner(&app.store, rq, scope) {
        Some(_) => Ok(true),
        None => bad(401, "키가 맞지 않거나 이 주소에 쓸 수 없는 키예요."),
    }
}

fn list(app: &A, _: &Rq) -> Res {
    let mut keys: Vec<Value> = all(&app.store).iter().map(|(name, k)| json!({"name": name, "scope": k["scope"], "at": k["at"], "used": k["used"]})).collect();
    keys.sort_by(|a, b| st(&a["name"]).cmp(st(&b["name"])));
    Ok(json!({"keys": keys, "scopes": SCOPES}).into())
}

fn make(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let name = st(&d["name"]).trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || ('가'..='힣').contains(&c) || "_.- ".contains(c);
    if !(2..=30).contains(&name.chars().count()) || !name.chars().all(plain) {
        return bad(400, "이름은 2~30자로 적어 주세요. 한글, 영문, 숫자와 _ . - 를 쓸 수 있어요.");
    }
    let scope: Vec<&str> = SCOPES.into_iter().filter(|x| d["scope"].as_array().is_some_and(|l| l.iter().any(|v| v == x))).collect();
    if scope.is_empty() {
        return bad(400, format!("scope 는 {} 가운데 하나 넘게예요.", SCOPES.join("·")));
    }
    let _one = s.lock();
    let mut keys = all(s);
    if keys.contains_key(name) {
        return bad(409, "같은 이름의 키가 있어요.");
    }
    if keys.len() >= MOST {
        return bad(409, format!("키는 {MOST}개까지 만들 수 있어요."));
    }
    let key = format!("{MARK}{}", token(48));
    keys.insert(name.into(), json!({"hash": print(&key), "scope": scope, "at": now() as i64}));
    s.set(KEYS, keys);
    Ok(json!({"name": name, "scope": scope, "key": key, "note": "이 키는 지금 한 번만 표시돼요. 외부 프로그램의 X-Plop-Key 에 입력해 주세요."}).into())
}

fn remove(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let _one = s.lock();
    let mut keys = all(s);
    if keys.shift_remove(rq.s(0)).is_none() {
        return bad(404, "그런 키가 없어요.");
    }
    s.set(KEYS, keys);
    // 같은 이름으로 다시 만든 키가 앞 키로 맡긴 일을 보지 못하게
    s.del(&super::outside::book(rq.s(0)));
    ok()
}

pub fn routes(r: &mut Router) {
    r.get("/keys/scoped", list);
    r.post("/keys/scoped", make);
    r.post("/keys/scoped/{s}/delete", remove);
}

//! 맡긴 키의 목록과 값. 값은 윈도우 자격 증명 관리자(os::secret_*)에만 있고, 저장소에는 이름과 끝 네 글자 같은 겉모습만 둔다.
use crate::os;
use crate::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const LIST: &str = "keybox";
/// 값의 길이(바이트)
const MOST: usize = 4096;
const MOST_HOSTS: usize = 20;
const MOST_LIMIT: i64 = 1_000_000;
/// 키를 붙이는 자리
const AUTHS: [&str; 4] = ["bearer", "x-api-key", "x-goog-api-key", "query-key"];
/// 빌려줄 때 묻는 방식
const ASKS: [&str; 3] = ["once", "job", "always"];

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]{1,40}$").expect("고정된 꼴"));
static HOST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([a-z0-9]([a-z0-9-]{0,62})\.)+[a-z]{2,24}$").expect("고정된 꼴"));

/// 키 하나의 겉모습. 값은 여기에 없다.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Key {
    pub last4: String,
    pub added: f64,
    pub used: Option<f64>,
    pub uses: i64,
    /// 쓸 수 있는 곳. 비어 있으면 빌려주지 않는다
    pub hosts: Vec<String>,
    pub auth: String,
    pub ask: String,
    /// 한 달에 빌려줄 횟수. 0 은 끝없음
    pub limit: i64,
    /// 잔액이 없다고 답한 때
    pub empty_at: Option<f64>,
    /// 마지막 시험의 결과
    pub tested: Option<Value>,
}

impl Key {
    pub fn show(&self, name: &str) -> Value {
        json!({"name": name, "last4": self.last4, "from": "manual", "added": self.added, "used": self.used, "uses": self.uses,
            "hosts": self.hosts, "auth": self.auth, "ask": self.ask, "limit": self.limit, "old_file": false, "tested": self.tested})
    }
}

pub fn all(s: &Store) -> BTreeMap<String, Key> {
    serde_json::from_value(s.get(LIST)).unwrap_or_default()
}

pub fn one(s: &Store, name: &str) -> Option<Key> {
    all(s).remove(name)
}

fn save(s: &Store, all: &BTreeMap<String, Key>) {
    s.set(LIST, json!(all));
}

/// 한 줄을 고친다. 없는 이름이면 None.
pub fn edit<T>(s: &Store, name: &str, f: impl FnOnce(&mut Key) -> T) -> Option<T> {
    let _g = s.lock();
    let mut all = all(s);
    let out = f(all.get_mut(name)?);
    save(s, &all);
    Some(out)
}

/// 자격 증명 관리자에서의 이름.
fn place(name: &str) -> String {
    format!("keybox/{name}")
}

/// 값을 꺼낸다. 화면이나 주소로는 돌려주지 않는다.
pub fn value(name: &str) -> Option<String> {
    os::secret_get(&place(name)).and_then(|v| String::from_utf8(v).ok()).filter(|v| !v.is_empty())
}

/// 쓸 곳을 보고 키를 어디에 붙일지 짐작한다.
pub fn guess_auth(hosts: &[String]) -> &'static str {
    let on = |what: &str| hosts.iter().any(|h| h.contains(what));
    match () {
        () if on("anthropic.com") => "x-api-key",
        () if on("googleapis.com") => "x-goog-api-key",
        () => "bearer",
    }
}

fn check_value(v: &str) -> Result<&str, Bad> {
    match v.trim() {
        "" => bad(400, "키 값이 비어 있어요."),
        v if v.len() > MOST => bad(400, "키 값이 너무 길어요."),
        v if v.contains(['\n', '\r']) => bad(400, "지금은 한 줄짜리 키만 맡길 수 있어요."),
        v => Ok(v),
    }
}

fn hosts(list: &Value) -> Option<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for h in list.as_array()?.iter().map(|h| st(h).trim().to_lowercase()) {
        let h = h.split_once("://").map_or(h.as_str(), |(_, rest)| rest).split('/').next().unwrap_or("").to_string();
        if HOST.is_match(&h) && !out.contains(&h) {
            out.push(h);
        }
    }
    out.truncate(MOST_HOSTS);
    Some(out)
}

/// 화면이 보낸 것(hosts, auth, ask, limit) 가운데 있는 칸만 바꾼다.
fn change(k: &mut Key, d: &Value) -> Result<(), Bad> {
    if let Some(h) = hosts(&d["hosts"]) {
        k.hosts = h;
    }
    if !d["auth"].is_null() {
        k.auth = one_of(&d["auth"], &AUTHS).ok_or_else(|| Bad::new(400, format!("키를 넣는 위치는 {} 중 하나여야 해요.", AUTHS.join(", "))))?;
    }
    if !d["ask"].is_null() {
        let wrong = || Bad::new(400, "묻는 방식은 once(이번만)·job(이 일 동안)·always(늘) 가운데 하나예요.");
        k.ask = one_of(&d["ask"], &ASKS).ok_or_else(wrong)?;
    }
    if !d["limit"].is_null() {
        k.limit = d["limit"].as_i64().ok_or_else(|| Bad::new(400, "한도는 숫자로 적어 주세요."))?.clamp(0, MOST_LIMIT);
    }
    Ok(())
}

fn one_of(v: &Value, list: &[&str]) -> Option<String> {
    v.as_str().filter(|v| list.contains(v)).map(String::from)
}

/// 맡긴다. 같은 이름이면 값을 바꿔 넣는다.
pub fn put(s: &Store, d: &Value) -> Result<Value, Bad> {
    let name = st(&d["name"]).trim();
    if !NAME.is_match(name) {
        return bad(400, "키 이름은 영문·숫자·.-_ 로 40자 이내로 입력해 주세요.");
    }
    let value = check_value(st(&d["value"]))?;
    let _g = s.lock();
    let mut all = all(s);
    // 자격 증명 관리자는 크고 작은 글자를 가리지 않아, 그것만 다른 이름은 같은 키로 친다
    let name = all.keys().find(|k| k.eq_ignore_ascii_case(name)).cloned().unwrap_or_else(|| name.to_string());
    let old = all.remove(&name);
    let new = old.is_none();
    let mut k = old.unwrap_or_else(|| Key { added: now(), ask: "job".into(), ..Key::default() });
    change(&mut k, d)?;
    if new && d["auth"].is_null() {
        k.auth = guess_auth(&k.hosts).into();
    }
    // 새 값은 다시 시험하고, 잔액이 없던 것도 잊는다
    (k.last4, k.tested, k.empty_at) = (tail(value), None, None);
    os::secret_set(&place(&name), value.as_bytes()).map_err(|e| {
        note!("키를 넣지 못했어요: {e}");
        Bad::new(503, pc!("윈도우 자격 증명 관리자에 키를 넣지 못했어요."))
    })?;
    let row = k.show(&name);
    all.insert(name, k);
    save(s, &all);
    Ok(row)
}

fn tail(v: &str) -> String {
    let n = v.chars().count();
    v.chars().skip(n.saturating_sub(4)).collect()
}

pub fn policy(s: &Store, d: &Value) -> Result<Value, Bad> {
    let name = st(&d["name"]).trim();
    edit(s, name, |k| {
        let mut new = k.clone();
        change(&mut new, d)?;
        *k = new;
        Ok(k.show(name))
    })
    .unwrap_or_else(|| bad(400, "그런 이름의 키가 없어요."))
}

pub fn remove(s: &Store, name: &str) -> Result<(), Bad> {
    let _g = s.lock();
    let mut all = all(s);
    if all.remove(name.trim()).is_none() {
        return bad(400, "그런 이름의 키가 없어요.");
    }
    os::secret_del(&place(name.trim()));
    save(s, &all);
    Ok(())
}

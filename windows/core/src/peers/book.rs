//! 붙여 둔 컴퓨터들과 이 컴퓨터가 거는 쪽일 때의 열쇠. 열쇠는 폰 연결 열쇠와 같은 보관소에만 두고, 저장소에는 찾는 번호만 적는다.
use crate::link::far::Place;
use crate::link::noise::{self, Raw};
use crate::link::pipe::Pipe;
use crate::os;
use crate::prelude::*;

/// {이름: {k, room, relay, lan, device, added}}
const KEY: &str = "peers";
/// {id}: 열쇠를 찾는 번호
const ME: &str = "peers_me";
const MOST: usize = 12;

pub fn all(s: &Store) -> Map<String, Value> {
    s.get(KEY).as_object().cloned().unwrap_or_default()
}

pub fn place(v: &Value) -> Option<Place> {
    let lan = v["lan"].as_array().into_iter().flatten().map(|h| st(h).to_string()).collect();
    Some(Place { key: noise::raw32(st(&v["k"]))?, room: st(&v["room"]).into(), relay: st(&v["relay"]).into(), lan })
}

/// 이 컴퓨터의 거는 열쇠. 없으면 새로 만든다.
pub fn mine(s: &Store) -> Result<Raw, String> {
    let had = st(&s.get(ME)["id"]).to_string();
    let kept = Some(had).filter(|id| !id.is_empty()).and_then(|id| os::secret_get(&format!("peers/{id}")));
    if let Some(key) = kept.and_then(|k| Raw::try_from(k.as_slice()).ok()) {
        return Ok(key);
    }
    let (id, key): (String, Raw) = (token(16), noise::random());
    os::secret_set(&format!("peers/{id}"), &key)?;
    s.set(ME, json!({"id": id}));
    Ok(key)
}

/// 새로 붙인 컴퓨터를 적는다 → 부를 이름. 같은 컴퓨터면 새 것으로 바꾸고, 다른 컴퓨터나 이 컴퓨터(mine)와 이름이 같으면 번호를 붙인다.
pub fn add(s: &Store, mine: &str, name: &str, to: &Place, device: &Value) -> Result<String, Bad> {
    let _g = s.lock();
    let mut all = all(s);
    let key = noise::b64(&to.key);
    all.retain(|_, v| v["k"] != key.as_str());
    if all.len() >= MOST {
        return bad(409, format!("컴퓨터는 {MOST}대까지 연결할 수 있어요."));
    }
    let name = match head(&one_line(&name.replace('/', " ")), 40) {
        n if n.is_empty() => pc!("PC").to_string(),
        n => n,
    };
    let mut names = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} {i}")));
    let name = names.find(|n| n != mine && !all.contains_key(n)).unwrap_or(name);
    all.insert(name.clone(), json!({"k": key, "room": to.room, "relay": to.relay, "lan": to.lan, "device": device, "added": now() as i64}));
    s.set(KEY, Value::Object(all));
    Ok(name)
}

/// 그쪽이 악수에서 알려 준 지금의 주소. 달라졌으면 다음부터 그리로 간다(QR 을 다시 찍지 않게). 방금 닿은 주소는 그쪽이 모르는 길일 수 있어 맨 앞에 남긴다.
pub fn now_at(pipe: &Pipe, was: &Place) -> Option<Place> {
    let relay = Some(st(&pipe.hello["relay"]).trim_end_matches('/')).filter(|r| !r.is_empty()).unwrap_or(&was.relay);
    let told = pipe.hello["lan"].as_array().into_iter().flatten().map(|h| head(st(h), 60)).filter(|h| pipe.near.as_ref() != Some(h));
    let lan: Vec<String> = pipe.near.clone().into_iter().chain(told).take(6).collect();
    let new = Place { relay: relay.into(), lan: if lan.is_empty() { was.lan.clone() } else { lan }, ..was.clone() };
    (new != *was).then_some(new)
}

/// 그쪽의 주소가 바뀌었다.
pub fn moved(s: &Store, name: &str, to: &Place) {
    let _g = s.lock();
    let mut all = all(s);
    if let Some(v) = all.get_mut(name).filter(|v| v["k"] == noise::b64(&to.key).as_str()) {
        (v["relay"], v["lan"]) = (json!(to.relay), json!(to.lan));
        s.set(KEY, Value::Object(all));
    }
}

pub fn drop(s: &Store, name: &str) -> bool {
    let _g = s.lock();
    let mut all = all(s);
    let had = all.shift_remove(name).is_some();
    if had {
        s.set(KEY, Value::Object(all));
    }
    had
}

/// 다른 컴퓨터의 연결 화면에서 복사한 글 → (갈 곳, 한 번 쓰는 말, 이름). 앱을 위한 것(plop://)과 브라우저를 위한 것(https://)은 # 뒤가 같다.
pub fn read_qr(text: &str) -> Result<(Place, String, String), Bad> {
    // 나란히 깔린 판은 plop-next:// 처럼 다른 앞말을 쓴다
    let ours = |at: &str| at.starts_with("https://") || at.strip_suffix("://pair").is_some_and(|scheme| scheme.starts_with("plop"));
    let whole = text.trim().split_once('#').filter(|(at, _)| ours(at));
    let Some(rest) = whole.map(|(_, rest)| rest).filter(|r| r.split('&').any(|p| p == "v=1")) else {
        return bad(400, "plop 의 연결 주소가 아니에요. 연결할 컴퓨터의 plop 에서 복사한 것을 그대로 붙여 넣어 주세요.");
    };
    let part = |k: &str| rest.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).map(plain).unwrap_or_default();
    let room = Some(part("r")).filter(|r| r.len() == 26 && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
    let (Some(key), Some(room), word) = (noise::raw32(&part("k")), room, part("t")) else {
        return bad(400, "연결 주소가 잘렸어요. 처음부터 끝까지 복사해 주세요.");
    };
    if word.is_empty() {
        return bad(400, "연결 주소가 잘렸어요. 처음부터 끝까지 복사해 주세요.");
    }
    let lan = part("l").split(',').filter(|h| !h.is_empty()).take(6).map(String::from).collect();
    Ok((Place { key, room, relay: part("u").trim_end_matches('/').into(), lan }, word, part("n")))
}

/// %EB%B9%B5 → 빵. 꼴이 틀린 것은 그대로 둔다.
fn plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

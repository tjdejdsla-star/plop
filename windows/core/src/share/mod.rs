//! 결과를 기한 있는 보기 전용 링크로(server/share.py).
//!
//! 글을 이 PC 에서 잠가 중계에 맡기고, 여는 열쇠는 링크의 # 뒤에만 넣는다: https://<중계>/s/<번호>#<열쇠>.
//! 중계는 잠긴 글만 들고 있다. 기한이 지나면 중계가 지우고, 언제든 거둘 수 있다.
//! 열쇠는 자격 증명 관리자에 두고 저장소에는 번호와 제목만 적는다.
mod content;

use crate::link::{self, noise};
use crate::prelude::*;
use crate::{os, outside};
use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use parking_lot::Mutex;
use std::time::Duration;

/// 화면(FEAT.share)이 이 이름으로 단추를 보인다.
pub const PIECE: Piece = Piece { name: "share", routes, ..Piece::NONE };

const KEY: &str = "shares";
const KEEP: usize = 50;
/// 중계가 받는 가장 긴 글.
const BIG: usize = 1_400_000;
const OFF: &str = "폰 연결(중계)이 꺼져 있어 링크를 만들 수 없어요";

/// 읽고 고쳐 쓰는 사이에 다른 요청의 것이 끼지 않게.
#[derive(Default)]
struct Writing(Mutex<()>);

/// 새 열쇠로 잠근다. (잠긴 글, 열쇠). 여는 쪽은 브라우저라 브라우저에 있는 방식(AES-GCM)을 쓴다.
fn seal(what: &Value) -> Option<(String, String)> {
    let (key, nonce): ([u8; 32], [u8; 12]) = (noise::random(), noise::random());
    let lock = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).ok()?);
    let mut text = what.to_string().into_bytes();
    lock.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(b"plop-share/1"), &mut text).ok()?;
    Some((noise::b64(&[&nonce[..], &text].concat()), noise::b64(&key)))
}

fn room(app: &A) -> Result<link::Room, Bad> {
    link::of(app).and_then(|l| l.room()).ok_or_else(|| Bad::new(503, OFF))
}

/// 중계에 이 방의 주인으로 말한다. ok 가 아닌 답은 그대로 오류다.
fn tell(room: &link::Room, what: &str, mut body: Value) -> Result<Value, Bad> {
    body["room"] = json!(room.name);
    let far = |e: ureq::Error| Bad::new(502, format!("중계 서버에 연결하지 못했어요({}).", outside::why(&e)));
    let ask = outside::agent(0, Duration::from_secs(20)).post(format!("{}/v1/share/{what}", room.relay));
    let got: Value = ask.header("authorization", format!("Bearer {}", room.token)).send_json(&body).map_err(far)?.body_mut().read_json().map_err(far)?;
    match st(&got["error"]) {
        _ if got["ok"] == true => Ok(got),
        "gone" => Ok(got), // 기한이 지나 중계가 벌써 지웠다. 거둔 것과 같다
        why => bad(503, format!("중계가 받지 않았어요({})", head(why, 40))),
    }
}

fn load(s: &Store) -> Vec<Value> {
    s.get(KEY).as_array().cloned().unwrap_or_default()
}

fn place(id: &str) -> String {
    format!("share/{id}")
}

fn live(x: &Value) -> bool {
    x["stopped"].is_null() && num(&x["until"]) > now()
}

/// 적는다. 더는 열리지 않는 링크와 오래되어 목록에서 빠지는 것의 열쇠는 지운다.
fn save(s: &Store, mut all: Vec<Value>) {
    let over = all.len().saturating_sub(KEEP);
    let gone: Vec<Value> = all.drain(..over).collect();
    for x in gone.iter().chain(all.iter().filter(|x| !live(x))) {
        os::secret_del(&place(st(&x["id"])));
    }
    s.set(KEY, json!(all));
}

/// 옛 plop 이 보낸 링크(shares.json)를 이어받는다. 이것이 없으면 아직 열리는 링크를 거둘 수 없다. 옛것은 열쇠를 주소에 붙여 적어 두었다.
pub fn brought(s: &Store, old: &Value) {
    let apart = |x: &Value| {
        let (url, key) = st(&x["url"]).split_once('#').filter(|_| shaped(st(&x["id"])))?;
        if live(x) {
            os::secret_set(&place(st(&x["id"])), key.as_bytes()).ok()?;
        }
        let mut row = x.clone();
        row["url"] = json!(url);
        Some(row)
    };
    if load(s).is_empty() {
        save(s, old.as_array().into_iter().flatten().filter_map(apart).collect());
    }
}

fn make(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let job = d["job"].as_i64().unwrap_or(0);
    let Some(what) = content::of(&app.store, job) else { return bad(400, "그 결과를 찾지 못했어요.") };
    let days = d["days"].as_i64().unwrap_or(7).clamp(1, 30);
    let Some((sealed, key)) = seal(&what) else { return bad(500, "글을 잠그지 못했어요.") };
    if sealed.len() > BIG {
        return bad(400, "결과가 너무 커서 링크로 보낼 수 없어요");
    }
    let room = room(app)?;
    let got = tell(&room, "put", json!({"c": sealed, "days": days}))?;
    let id = st(&got["id"]);
    if !shaped(id) {
        return bad(502, "중계의 답을 알아듣지 못했어요.");
    }
    let base = format!("{}/s/{id}", room.relay);
    let until = Some(num(&got["until"])).map(|t| if t > 1e11 { t / 1000.0 } else { t }).filter(|t| *t > 0.0).unwrap_or_else(|| now() + days as f64 * 86400.0);
    if let Err(e) = os::secret_set(&place(id), key.as_bytes()) {
        note!("공유한 링크의 키를 저장하지 못했어요: {e}"); // 링크는 이미 열려 있다. 다시 복사할 수만 없다
    }
    let row = json!({"id": id, "job": job, "title": what["title"], "url": base, "until": until as i64, "at": now() as i64});
    let writing = app.of::<Writing>();
    let _one = writing.0.lock();
    let mut all = load(&app.store);
    all.push(row.clone());
    save(&app.store, all);
    let mut said = row;
    said["ok"] = json!(true);
    said["url"] = json!(format!("{base}#{key}"));
    Ok(said.into())
}

fn shaped(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn stop(app: &A, rq: &Rq) -> Res {
    let id = rq.s(0);
    if !load(&app.store).iter().any(|x| x["id"] == id) {
        return bad(404, "그런 링크가 없어요.");
    }
    tell(&room(app)?, "stop", json!({"id": id}))?;
    let writing = app.of::<Writing>();
    let _one = writing.0.lock();
    let mut all = load(&app.store);
    if let Some(x) = all.iter_mut().find(|x| x["id"] == id) {
        x["stopped"] = json!(now() as i64);
    }
    save(&app.store, all);
    ok()
}

fn list(app: &A, _: &Rq) -> Res {
    let row = |mut x: Value| {
        let on = live(&x);
        let key = if on { os::secret_get(&place(st(&x["id"]))) } else { None };
        if let Some(key) = key.and_then(|k| String::from_utf8(k).ok()) {
            x["url"] = json!(format!("{}#{key}", st(&x["url"])));
        }
        x["live"] = json!(on);
        x
    };
    Ok(json!({"items": load(&app.store).into_iter().rev().map(row).collect::<Vec<_>>()}).into())
}

fn routes(r: &mut Router) {
    r.get("/shares", list);
    r.post("/share", make);
    r.post("/share/{s}/stop", stop);
}

#[cfg(test)]
mod tests;

//! 내 Google 계정으로 로그인하기(server/direct_google.py, direct.py). Gmail 로 보내기와 Drive 에 올리기만 허락받는다.
//! 캘린더를 보고 메일을 읽는 것은 AI 에 이어 둔 연결이 한다(connectors).
//!
//!   net   Google 에 보내는 요청
//!   book  이은 계정과 "데스크톱 앱" 등록
//!   flow  브라우저로 로그인하기
//!   send  일이 부탁한 메일과 파일을 확인받고 보내기
mod book;
mod flow;
mod net;
mod send;
#[cfg(test)]
mod tests;
use crate::connectors;
use crate::direct::here;
use crate::prelude::*;
use book::{Account, Book, SERVICES};
use net::{Places, Trouble};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use send::{drive_upload, gmail_send};

/// 켜져 있는 동안만 기억하는 것.
#[derive(Default)]
struct Live {
    pending: Mutex<Option<Arc<flow::Flow>>>,
    last: Mutex<Option<flow::Last>>,
    /// 화면에 보일 마지막 말
    notice: Mutex<String>,
    /// Google 이 새로 고쳐 주지 않는 연결. 다시 로그인해야 한다
    stale: Mutex<HashSet<String>>,
    /// 연결마다 받아 둔 접근 토큰과 쓸 수 있는 때
    access: Mutex<HashMap<String, (Instant, String)>>,
    /// 계정 목록은 한 번에 하나만 고친다
    book: Mutex<()>,
    places: Mutex<Places>,
}

impl Live {
    fn tell(&self, last: flow::Last) {
        *self.notice.lock() = last.say.clone();
        *self.last.lock() = Some(last);
    }

    fn say(&self, text: impl Into<String>) {
        *self.notice.lock() = text.into();
    }
}

fn broken(t: Trouble) -> Bad {
    Bad::new(400, t.say)
}

fn status(app: &A) -> Result<Value, Trouble> {
    let live = app.of::<Live>();
    let book = Book::load()?;
    let stale = live.stale.lock().clone();
    let row = |a: &Account| {
        json!({
            "uid": a.uid, "email": a.email, "label": a.label, "services": a.services,
            "default": a.uid == book.default, "stale": stale.contains(&a.grant),
        })
    };
    let services: Vec<&str> = SERVICES.iter().map(|(k, _, _)| *k).filter(|k| book.accounts.iter().any(|a| a.has(k))).collect();
    let main = book.accounts.iter().find(|a| a.uid == book.default);
    let last = live.last.lock().clone();
    Ok(json!({
        "connected": main.is_some(), "registered": book::client()?.is_some(), "email": main.map_or("", |a| a.email.as_str()), "services": services,
        "accounts": book.accounts.iter().map(row).collect::<Vec<_>>(), "pending": live.pending.lock().is_some(), "message": *live.notice.lock(),
        "last": last.map(|l| json!({"id": l.id, "state": l.state, "message": l.say})),
    }))
}

/// 읽지 못해도 화면은 까닭을 보이고 남은 줄을 그린다.
fn shown(app: &A) -> Value {
    status(app).unwrap_or_else(|t| json!({"error": t.say}))
}

/// AI 계정 목록에 함께 싣는 것. 주소는 이 PC 앞에서만 보인다.
pub fn brief(app: &A, local: bool) -> Value {
    let mut v = shown(app);
    v["local"] = json!(local);
    if local {
        return v;
    }
    for k in ["email", "message"] {
        v.as_object_mut().map(|m| m.shift_remove(k));
    }
    if v["last"].is_object() {
        v["last"] = json!({"state": v["last"]["state"]});
    }
    for a in v["accounts"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        a.shift_remove("email");
        a.shift_remove("uid");
    }
    v
}

fn register(app: &A, doc: &Value) -> Result<(), Trouble> {
    let new = book::client_of(doc)?;
    let live = app.of::<Live>();
    let _one = live.book.lock();
    if live.pending.lock().is_some() || !Book::load()?.accounts.is_empty() || book::own_client()?.is_some() {
        return Err(Trouble::new("진행 중인 연결이나 기존 등록을 먼저 확인해 주세요."));
    }
    book::put_client(&new)?;
    if book::own_client()?.as_ref() != Some(&new) {
        return Err(Trouble::new("데스크톱 앱 등록을 확인하지 못했어요."));
    }
    live.say("이 PC에 등록했어요. 사용할 기능을 선택하고 Google을 연결하세요.");
    Ok(())
}

fn forget(app: &A) -> Result<(), Trouble> {
    let live = app.of::<Live>();
    let _one = live.book.lock();
    if live.pending.lock().is_some() || !Book::load()?.accounts.is_empty() {
        return Err(Trouble::new("Google 계정 연결을 먼저 모두 해제하세요."));
    }
    if !book::drop_client() {
        return Err(Trouble::new("이 PC에 등록해 둔 앱이 없어요."));
    }
    live.say("이 PC에서 데스크톱 앱 등록을 지웠어요.");
    Ok(())
}

/// Google 에서도 거두고 이 PC 에서도 지운다.
fn disconnect(app: &A, uid: &str) -> Result<(), Trouble> {
    flow::cancel(app);
    let live = app.of::<Live>();
    let _one = live.book.lock();
    let mut book = Book::load()?;
    if book.accounts.is_empty() {
        live.say("Google 연결을 해제했어요.");
        return Ok(());
    }
    let gone = book.one(uid)?.clone();
    net::revoke(&live.places.lock().clone(), &gone.refresh)?;
    book.accounts.retain(|a| a.uid != gone.uid);
    book.save()?;
    live.access.lock().remove(&gone.grant);
    live.stale.lock().remove(&gone.grant);
    live.say(format!("{} 연결을 해제했어요.", gone.email));
    Ok(())
}

fn change(app: &A, uid: &str, f: impl FnOnce(&mut Account) -> Option<String>) -> Result<(), Trouble> {
    let live = app.of::<Live>();
    let _one = live.book.lock();
    let mut book = Book::load()?;
    let main = f(book.one(uid)?);
    if let Some(main) = main {
        book.default = main;
    }
    book.save()?;
    live.say("");
    Ok(())
}

fn act(app: &A, d: &Value) -> Result<Value, Trouble> {
    let uid = st(&d["uid"]);
    match st(&d["action"]) {
        "connect" => return flow::begin(app, d),
        "register" => register(app, &d["desktop"])?,
        "forget" => forget(app)?,
        "disconnect" => disconnect(app, uid)?,
        "default" => change(app, uid, |a| Some(a.uid.clone()))?,
        "rename" => {
            let label = book::label(&d["label"])?;
            change(app, uid, |a| {
                a.label = label;
                None
            })?;
        }
        "cancel" => flow::cancel(app),
        _ => return Err(Trouble::new("지원하지 않는 설정이에요.")),
    }
    app.store.changed();
    Ok(json!({"ok": true}))
}

// ---------------------------------------------------------------- 일이 쓰기
/// 이 기능을 켠 계정이 있고 쉬게 해 두지 않았나.
pub fn ready(service: &str) -> bool {
    !connectors::paused(service) && Book::load().is_ok_and(|b| b.accounts.iter().any(|a| a.has(service)))
}

/// 보내기와 올리기를 이 길로 하라는 지시. 그 일이 아니거나 이은 계정이 없으면 None.
pub fn job_note(service: &str, out: bool, upload: bool) -> Option<String> {
    let how = match service {
        "mail" if out => "plop_gmail_send로 명시한 수신자와 내용만 발송한다. 초안 요청에는 쓰지 않는다.",
        "drive" if upload => "plop_drive_upload로 내 Drive 최상위에 새 파일을 만든다. 다른 폴더나 공유 요청을 이 동작으로 대체하지 않는다.",
        _ => return None,
    };
    if !ready(service) {
        return None;
    }
    let mut line = format!(
        "[플롭 직접 연결] {how} 플롭이 제출한 확인에 사용자가 답할 때까지 기다린다. 성공 번호가 있어야 완료다. \
         거절·응답 누락·실패 시 멈추고 다른 도구로 다시 보내지 않는다."
    );
    let book = Book::load().ok()?;
    let rows: Vec<&Account> = book.accounts.iter().filter(|a| a.has(service)).collect();
    if rows.len() > 1 {
        let name = |a: &&Account| format!("{}{}", a.brief(), if a.uid == book.default { " (기본)" } else { "" });
        line += &format!(
            " 연결된 Google 계정: {}. 사용자가 계정을 말했으면 account 에 그 별칭이나 주소를 넣고, 말하지 않았으면 account 를 빼서 기본 계정을 쓴다.",
            rows.iter().map(name).collect::<Vec<_>>().join(", ")
        );
    }
    Some(line)
}

/// 이 연결로 쓸 접근 토큰. grant 는 허락받을 때의 연결이라, 그사이 계정이 바뀌었으면 쓰지 않는다.
fn access(app: &A, service: &str, grant: &str) -> Result<String, Trouble> {
    let live = app.of::<Live>();
    let a = Book::load()?.accounts.into_iter().find(|a| a.grant == grant && a.has(service));
    let a = a.ok_or(Trouble::new("승인할 때와 Google 연결이 달라졌어요."))?;
    if let Some((_, t)) = live.access.lock().get(grant).filter(|(until, _)| *until > Instant::now()) {
        return Ok(t.clone());
    }
    let form = [("client_id", a.id.as_str()), ("client_secret", &a.secret), ("refresh_token", &a.refresh), ("grant_type", "refresh_token")];
    let got = net::token(&live.places.lock().clone(), &form).inspect_err(|t| {
        if t.kind == "invalid_grant" && live.stale.lock().insert(grant.into()) {
            note!("Google 연결이 풀렸어요: {}", t.kind);
            app.store.changed();
        }
    })?;
    live.stale.lock().remove(grant);
    let token = flow::access_of(&got)?.to_string();
    if got["scope"].as_str().is_some_and(|s| !s.split_whitespace().any(|x| x == book::scope(service))) {
        return Err(Trouble::new("필요한 Google 접근 권한이 없어요."));
    }
    let left = (int(&got["expires_in"]).clamp(0, 3600) - 90).max(0) as u64;
    live.access.lock().insert(grant.into(), (Instant::now() + Duration::from_secs(left), token.clone()));
    Ok(token)
}

// ---------------------------------------------------------------- 주소
fn r_state(app: &A, rq: &Rq) -> Res {
    here(rq, false)?;
    let paused: Vec<&str> = SERVICES.iter().map(|(k, _, _)| *k).filter(|k| connectors::paused(k)).collect();
    Ok(json!({"mac": {}, "google": shown(app), "paused": paused}).into())
}

fn r_google(app: &A, rq: &Rq) -> Res {
    here(rq, false)?;
    Ok(shown(app).into())
}

fn r_act(app: &A, rq: &Rq) -> Res {
    here(rq, true)?;
    act(app, &rq.json()?).map(Into::into).map_err(broken)
}

fn routes(r: &mut Router) {
    r.get("/internal/direct/state", r_state);
    r.get("/internal/direct/google", r_google);
    r.get("/internal/direct/panel.js", |_, rq| here(rq, false).and_then(|()| crate::web::page(rq, "direct_panel.js")));
    r.post("/internal/direct", r_act);
}

pub const PIECE: Piece = Piece { name: "google", routes, ..Piece::NONE };

//! 사용자의 Chrome 과 잇는 plop 확장 프로그램(extension/). Claude 의 Chrome 확장이 없는 AI(Codex, Gemini)도 로그인된 웹을 다루게 한다.
//!
//!   meet    웹 스토어에서 깐 확장을 처음 만나 서로의 열쇠를 주고받는 자리
//!   line    확장이 이어 오는 줄(웹소켓). 서로 같은 열쇠를 아는지 보이고 나서야 말을 나눈다
//!   folder  확장의 파일을 관리자만 고칠 수 있는 곳에 두고, 그대로인지 본다
//!   act     일이 부르는 도구(plop_chrome). 누르기마다 문(permissions/chrome)을 지난 뒤에만 확장에 시킨다
//!   glance  지켜보는 페이지를 한 번 읽는다(signals/web)
//!   hand    사용자가 보던 페이지와 거기에 적은 한 줄을 받는다. 확장이 먼저 거는 말은 이것뿐이다
//!   bar     열지 않는 곳: plop 자신의 화면. 거기서는 제 허용 카드를 누를 수 있다
//!   words   페이지에서 읽은 것을 문과 AI 가 읽는 줄로 적는다
//!
//! Chrome 에 디버깅 문을 열지 않는다. 문을 열어 두면 셸을 쓰는 일이 plop 을 거치지 않고 거기에 바로 붙어 문(permissions/chrome)이 소용없다.
//! 여기서는 확장이 먼저 plop 을 찾아오고, 폰과 잇는 것과 같은 잠금(link/noise)으로 서로를 알아본다. 확장은 plop 의 공개 열쇠를
//! 관리자만 고칠 수 있는 제 폴더에서 읽거나(폴더의 확장) 사람이 숫자를 보고 확인한 것만 쓰므로(스토어의 확장), 사이에 끼거나
//! plop 이 꺼진 사이 그 포트에 앉은 프로그램은 아무것도 시키지 못한다.
mod act;
mod bar;
mod folder;
mod glance;
mod hand;
mod line;
mod meet;
mod words;

use crate::direct::here;
use crate::link::noise::Raw;
use crate::prelude::*;
use crate::store::Finish;
use crate::{guard, os};
pub use act::call;
pub use bar::{Doors, Own};
pub use folder::possible;
pub use glance::{glance, shut, Glance};
use line::Line;
use meet::Gate;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use x25519_dalek::StaticSecret;

/// manifest.json 의 key 에서 나온 번호. 어느 컴퓨터에 깔아도 같다
const ORIGIN: &str = "chrome-extension://kgknfcdbcbnhkoipdpbkcohfhhinbigi";
/// 웹 스토어가 준 번호. 시험에서는 열쇠를 아는 번호를 쓴다(check/chrome/store.mjs)
const STORE: &str = if cfg!(any(test, feature = "practice")) { "bpecfmeclanlenabbpenkmefidnefmgn" } else { "ocjioaigobecdkbnleoejpkgmlicgfhi" };
/// 스토어에 공개되어 누구나 깔 수 있나. 공개되면 켠다. 그 전에도 이미 깐 확장은 받는다
const LISTED: bool = cfg!(any(test, feature = "practice"));
/// 확장이 찾아오는 자리
const DOOR: &str = "/chrome/link";
/// 스토어의 확장이 처음 만나는 자리
const MEET: &str = "/chrome/meet";
/// 이은 확장의 공개 열쇠. 스토어의 것이면 뒤에 1 을 붙인다
const KEY: &str = "chrome:link";
/// 확장과 이을 때 쓰는 plop 의 열쇠
const HOME: &str = "chrome:home";
/// 마지막으로 이어진 때(settings 표)
const SEEN: &str = "chrome:linked";
const LATELY: f64 = 7.0 * 86400.0;
/// '연결하기'를 누르고 이만큼(초) 새 확장을 받는다
const OPEN: f64 = 600.0;

#[derive(Default)]
struct Link {
    line: Mutex<Option<Arc<Line>>>,
    gate: Mutex<Gate>,
    /// 스토어의 확장이 연결 화면을 열고 plop 을 찾은 때
    knocked: Mutex<f64>,
    jobs: Mutex<HashMap<i64, Arc<Mutex<act::Seen>>>>,
}

/// 어디에서 깐 확장인가.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    /// plop 이 관리자만 고칠 수 있는 폴더에 둔 것
    Folder,
    /// 웹 스토어. 글은 Chrome 이 스토어의 서명으로 지킨다
    Store,
}

/// 이은 확장의 열쇠와, 어디에서 깐 것인지.
fn paired() -> Option<(Raw, Way)> {
    let kept = os::secret_get(KEY)?;
    match kept.len() {
        32 => Some((kept.try_into().ok()?, Way::Folder)),
        33 if kept[32] == 1 => Some((kept[..32].try_into().ok()?, Way::Store)),
        _ => None,
    }
}

/// 이은 확장의 글이 그대로인가.
fn sound() -> bool {
    matches!(paired(), Some((_, Way::Store))) || folder::whole()
}

/// 확장이 이어져 있나.
pub fn linked(app: &A) -> bool {
    app.of::<Link>().line.lock().is_some()
}

/// 맡겨도 되나: 이어져 있거나, 얼마 전까지 이어져 있었고 지금은 Chrome 이 꺼져 있을 뿐이다(켜면 저절로 이어진다).
/// Chrome 이 켜져 있는데 이어지지 않으면 확장을 뺀 것이다. plop 을 막 켰으면 확장이 다시 찾아올 틈을 준다.
pub fn ready(app: &A) -> bool {
    let lately = || now() - num(&app.store.get(SEEN)) < LATELY;
    possible() && sound() && (linked(app) || lately() && (now() - app.born < 60.0 || !running()))
}

/// 확장과 이을 때 쓰는 plop 의 열쇠.
fn home() -> Option<StaticSecret> {
    let raw: Raw = os::secret_get(HOME)?.try_into().ok()?;
    Some(StaticSecret::from(raw))
}

/// 지금 줄을 끊는다.
fn cut(link: &Link) {
    if let Some(line) = link.line.lock().take() {
        line.end();
    }
}

fn running() -> bool {
    os::processes().iter().any(|p| ["google chrome", "chrome.exe", "chrome"].contains(&p.name.to_lowercase().as_str()))
}

/// 확장이 보낸 것인가. 다른 웹페이지를 막는 문(guard)이 이 하나만 들인다.
pub fn from_extension(rq: &Rq) -> bool {
    matches!((rq.path.as_str(), way(rq)), (DOOR, Some(_)) | (MEET, Some(Way::Store)))
}

fn way(rq: &Rq) -> Option<Way> {
    match rq.header("origin")? {
        ORIGIN => Some(Way::Folder),
        o => o.strip_prefix("chrome-extension://").filter(|id| *id == STORE).map(|_| Way::Store),
    }
}

fn door(app: &A, rq: &Rq) -> Res {
    let Some(way) = way(rq).filter(|_| from_extension(rq)) else {
        return bad(403, "plop 의 Chrome 확장만 쓰는 자리예요.");
    };
    // 맡긴 일은 확장인 척 새로 이을 수 없다. 이미 이은 열쇠를 아는 것은 확장뿐이다
    let job = guard::sent_by_job(app, rq);
    let app = app.clone();
    if rq.path == MEET {
        let link = app.of::<Link>();
        if !job {
            *link.knocked.lock() = now();
        }
        if job || !link.gate.lock().waiting() {
            return bad(409, "plop 에서 연결하기를 눌러 주세요.");
        }
        return Ok(Reply::Socket(Box::new(move |socket| Box::pin(meet::talk(app, socket)))));
    }
    Ok(Reply::Socket(Box::new(move |socket| Box::pin(line::talk(app, socket, job, way)))))
}

fn look(app: &A) -> Value {
    if !possible() {
        return json!({"have": false});
    }
    let link = app.of::<Link>();
    let here = now() - *link.knocked.lock() < 15.0;
    let (waiting, code) = {
        let gate = link.gate.lock();
        (gate.waiting(), gate.code())
    };
    json!({
        "have": folder::browser(), "on": linked(app), "paired": paired().is_some(), "laid": sound(),
        "waiting": waiting, "store": LISTED || here, "here": here, "code": code.as_ref().map(|c| &c.0), "sure": code.as_ref().is_some_and(|c| c.1),
    })
}

fn set(app: &A, rq: &Rq) -> Res {
    here(rq, true)?;
    let link = app.of::<Link>();
    let fail = |e: String| Bad::new(500, e);
    match st(&rq.json()?["action"]) {
        "start" => *link.gate.lock() = Gate::open(OPEN, false),
        "meet" => *link.gate.lock() = Gate::open(OPEN, true),
        "store" => {
            os::open_with("Google Chrome", &format!("https://chromewebstore.google.com/detail/plop/{STORE}")).map_err(fail)?;
            *link.gate.lock() = Gate::open(OPEN, true);
        }
        "same" => {
            if !link.gate.lock().same(st(&rq.json()?["code"])) {
                return bad(409, "숫자가 바뀌었어요. 다시 견주어 주세요.");
            }
        }
        "lay" => {
            folder::lay(app.port()).map_err(fail)?;
            cut(&link); // 확장이 새 판을 읽고 다시 이어 온다
        }
        "page" => os::open_with("Google Chrome", "chrome://extensions").map_err(fail)?,
        "show" => os::reveal(&folder::place()).map_err(fail)?,
        "off" => {
            os::secret_del(KEY);
            app.store.set(SEEN, 0);
            *link.gate.lock() = Gate::default();
            cut(&link);
        }
        _ => return bad(400, "모르는 부탁이에요."),
    }
    Ok(look(app).into())
}

/// 확장 노릇을 하는 새 상대를 받아도 되나. 스토어의 것은 숫자를 보고 고른 그 확장만이다. 받으면 그 열쇠를 적고 더 받지 않는다.
fn welcome(link: &Link, who: &Raw, way: Way) -> bool {
    let mut gate = link.gate.lock();
    let kept = match (way, gate.home) {
        _ if !gate.waiting() => false,
        (Way::Folder, None) => os::secret_fresh(KEY, who).is_ok(),
        (Way::Store, Some(home)) if gate.chose(who) => os::secret_fresh(HOME, &home).and_then(|()| os::secret_fresh(KEY, &[&who[..], &[1]].concat())).is_ok(),
        _ => false,
    };
    if kept {
        *gate = Gate::default();
    }
    kept
}

/// 끝난 일의 탭은 사용자의 것이 된다.
fn finished(app: &A, j: &Row, _: &Finish) {
    let link = app.of::<Link>();
    let had = link.jobs.lock().remove(&j.i("id")).is_some();
    let line = link.line.lock().clone();
    if let Some(line) = line.filter(|_| had) {
        line.tell(&json!({"do": "release", "job": j.i("id")}));
    }
}

pub const PIECE: Piece = Piece {
    name: "chrome",
    routes: |r| {
        r.get("/internal/direct/chrome", |app, rq| here(rq, false).map(|()| look(app).into()));
        if !possible() {
            return;
        }
        r.get(DOOR, door);
        r.get(MEET, door);
        r.post("/internal/direct/chrome", set);
    },
    finished,
    ..Piece::NONE
};

/// 다른 묶음의 시험이 쓰는, 확장이 이어진 plop.
#[cfg(test)]
pub fn pretend(app: &A) {
    folder::lay(0).unwrap();
    let (to, out) = tokio::sync::mpsc::unbounded_channel();
    std::mem::forget(out);
    *app.of::<Link>().line.lock() = Some(Arc::new(Line::new(to)));
}

#[cfg(test)]
mod live;
#[cfg(test)]
mod tests;

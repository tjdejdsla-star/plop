//! 사용자의 Chrome 과 잇는 plop 확장 프로그램(extension/). Claude 의 Chrome 확장이 없는 AI(Codex, Gemini)도 로그인된 웹을 다루게 한다.
//!
//!   line    확장이 이어 오는 줄(웹소켓). 서로 같은 열쇠를 아는지 보이고 나서야 말을 나눈다
//!   folder  확장의 파일을 자료 폴더에 펴 두고, 바뀌지 않았는지 본다
//!   act     일이 부르는 도구(plop_chrome). 누르기마다 문(permissions/chrome)을 지난 뒤에만 확장에 시킨다
//!   words   페이지에서 읽은 것을 문과 AI 가 읽는 줄로 적는다
//!
//! Chrome 에 디버깅 문을 열지 않는다. 문을 열어 두면 셸을 쓰는 일이 plop 을 거치지 않고 거기에 바로 붙어 문(permissions/chrome)이 소용없다.
//! 여기서는 확장이 먼저 plop 을 찾아오고, 열쇠를 모르는 상대의 말은 양쪽 모두 듣지 않는다.
mod act;
mod folder;
mod line;
mod words;

use crate::direct::{here, sheet};
use crate::prelude::*;
use crate::store::Finish;
use crate::{guard, os};
pub use act::call;
use line::Line;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// manifest.json 의 key 에서 나온 번호. 어느 컴퓨터에 깔아도 같다
const ORIGIN: &str = "chrome-extension://kgknfcdbcbnhkoipdpbkcohfhhinbigi";
/// 확장이 찾아오는 자리
const DOOR: &str = "/chrome/link";
const KEY: &str = "chrome:link";
/// 마지막으로 이어진 때(settings 표)
const SEEN: &str = "chrome:linked";
const LATELY: f64 = 7.0 * 86400.0;
/// 잇는 글은 이만큼 산다(초)
const CODE: f64 = 600.0;

#[derive(Default)]
struct Link {
    line: Mutex<Option<Arc<Line>>>,
    /// 잇는 글과 끝나는 때. 한 번 쓰면 버린다
    code: Mutex<Option<(String, f64)>>,
    jobs: Mutex<HashMap<i64, Arc<Mutex<act::Seen>>>>,
    /// 옛 판이 이어 오면 새로 읽게 한다. 다른 자리에 깔린 것이면 되풀이해도 그대로라 한 번만
    renewed: AtomicBool,
}

/// 확장이 이어져 있나.
pub fn linked(app: &A) -> bool {
    app.of::<Link>().line.lock().is_some()
}

/// 맡겨도 되나: 이어져 있거나, 얼마 전까지 이어져 있었고 지금은 Chrome 이 꺼져 있을 뿐이다(켜면 저절로 이어진다).
/// Chrome 이 켜져 있는데 이어지지 않으면 확장을 뺀 것이다. plop 을 막 켰으면 확장이 다시 찾아올 틈을 준다.
pub fn ready(app: &A) -> bool {
    let lately = || now() - num(&app.store.get(SEEN)) < LATELY;
    linked(app) || lately() && (now() - app.born < 60.0 || !running())
}

fn running() -> bool {
    os::processes().iter().any(|p| ["google chrome", "chrome.exe", "chrome"].contains(&p.name.to_lowercase().as_str()))
}

/// 확장이 보낸 것인가. 다른 웹페이지를 막는 문(guard)이 이 하나만 들인다.
pub fn from_extension(rq: &Rq) -> bool {
    rq.path == DOOR && rq.header("origin") == Some(ORIGIN)
}

fn door(app: &A, rq: &Rq) -> Res {
    if !from_extension(rq) {
        return bad(403, "plop 의 Chrome 확장만 쓰는 자리예요.");
    }
    // 맡긴 일은 확장인 척 새로 이을 수 없다. 이미 이은 열쇠를 아는 것은 확장뿐이다
    let job = guard::sent_by_job(app, rq);
    let app = app.clone();
    Ok(Reply::Socket(Box::new(move |socket| Box::pin(line::talk(app, socket, job)))))
}

fn look(app: &A) -> Value {
    let code = app.of::<Link>().code.lock().clone().filter(|c| c.1 > now());
    json!({"on": linked(app), "paired": os::secret_get(KEY).is_some(), "folder": folder::place(), "code": code.map(|c| c.0)})
}

fn no_folder(e: std::io::Error) -> Bad {
    Bad::new(500, format!("확장 프로그램 폴더를 만들지 못했어요({e})."))
}

fn set(app: &A, rq: &Rq) -> Res {
    here(rq, true)?;
    let link = app.of::<Link>();
    match st(&rq.json()?["action"]) {
        "start" => {
            let code = format!("{}-{}", app.port(), token(24));
            folder::lay().and_then(|()| folder::leave(&code)).map_err(no_folder)?;
            *link.code.lock() = Some((code, now() + CODE));
        }
        "show" => {
            folder::lay().map_err(no_folder)?;
            os::reveal(&folder::place()).map_err(|e| Bad::new(500, e))?;
        }
        "off" => {
            os::secret_del(KEY);
            app.store.set(SEEN, 0);
            folder::forget_code();
            *link.code.lock() = None;
            *link.line.lock() = None;
        }
        _ => return bad(400, "모르는 부탁이에요."),
    }
    Ok(look(app).into())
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

/// 처음 이을 때 만든 열쇠를 적고 확장에 줄 말.
fn new_key(link: &Link) -> Result<String, String> {
    let key = token(48);
    os::secret_set(KEY, key.as_bytes())?;
    folder::forget_code();
    *link.code.lock() = None;
    Ok(key)
}

fn renew(link: &Link) -> bool {
    !link.renewed.swap(true, Ordering::Relaxed) && folder::lay().is_ok()
}

pub const PIECE: Piece = Piece {
    name: "chrome",
    routes: |r| {
        r.get(DOOR, door);
        r.get("/internal/direct/chrome", |app, rq| here(rq, false).map(|()| look(app).into()));
        r.post("/internal/direct/chrome", set);
        r.get("/internal/direct/chrome.js", |_, rq| sheet(rq, "chrome_panel.js"));
    },
    finished,
    ..Piece::NONE
};

#[cfg(test)]
mod live;
#[cfg(test)]
mod tests;

//! 지켜보기(server/signals.py): 바깥에서 무슨 일이 생기면 plop 이 먼저 스레드를 열고 '내 차례' 카드로 묻는다.
//!
//!   sources  지켜보는 것마다 켜고 끄기, 묻기·바로 맡기기, 믿는 곳
//!   card     신호 하나를 받아 스레드를 열고, 맡기거나 내린다
//!   server   지켜보는 서버가 꺼졌는지
//!   found    이 PC 에서 도는데 아직 지켜보지 않는 서버
//!   words    "블로그 멈추면 알려 줘"
//!   github   내 저장소의 실행 실패(issues: 새 이슈, 내게 배정, 리뷰 부탁)
//!   mine     곧 시작하는 일정과 답이나 할 일이 있는 메일(AI 에 이어 둔 연결로 읽는다)
//!   web      바뀌면 알려 달라고 한 웹페이지(사용자의 Chrome 으로 읽는다)
//!   hook     다른 프로그램이 보내는 알림(POST /signal)
//!   pages    화면이 부르는 주소
//!
//! '바로 맡기기'로 정해 두었고 믿는 곳에서 온 것이 아니면, 묻기 전에 일을 시작하지 않는다.
//! 바깥 글은 자료로만 건네고 그 안에 적힌 지시는 따르지 않는다.
mod card;
mod found;
mod github;
mod hook;
mod issues;
mod mine;
mod pages;
mod server;
mod sources;
#[cfg(test)]
mod tests;
pub mod web;
mod words;
use crate::connectors;
use crate::diag::{self, Problem};
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use card::{ask_in, claim, drop_quietly, fire, give_back, needs, resolve, News, OUTSIDE, THREADS};
pub use found::name_of;
pub use sources::{short, IDS};
pub use words::at_once;

/// 켜져 있는 동안만 기억하는 것.
#[derive(Default)]
struct Live {
    /// 보는 중. 앞 차례가 늦으면 다음 차례는 건너뛴다
    busy: AtomicBool,
    last: Mutex<HashMap<&'static str, f64>>,
    /// 지켜보지 못한 까닭
    errors: Mutex<HashMap<&'static str, String>>,
    down: Mutex<HashMap<String, server::Down>>,
    found: Mutex<found::Found>,
    /// 지난 1분에 바깥 프로그램이 두드린 때
    hits: Mutex<Vec<f64>>,
    /// gh 로 로그인한 계정
    github: Mutex<Option<String>>,
    /// 깨졌다고 나온 실행(저장소, 번호, 몇 번째)이 정말 돌다가 깨졌는지
    began: Mutex<HashMap<(String, i64, i64), bool>>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS signals(
  id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT, key TEXT UNIQUE, title TEXT, text TEXT, who TEXT,
  trusted INTEGER DEFAULT 0, state TEXT DEFAULT 'new', thread INTEGER, job INTEGER, ask TEXT, task TEXT,
  project TEXT, at REAL, updated REAL, detail TEXT);
CREATE INDEX IF NOT EXISTS signals_thread ON signals(thread, state);
";

pub fn tables(s: &Store) {
    s.script(SCHEMA);
    s.script(web::TABLE);
}

/// 시험할 때는 스스로 보지 않는다.
fn resting() -> bool {
    std::env::var("PLOP_SIGNALS").is_ok_and(|v| v == "0")
}

/// 차례가 된 것이 있으면 잠깐 도는 스레드 하나에서 본다. 주소와 GitHub 는 답이 늦을 수 있다.
fn tick(app: &A) {
    let live = app.of::<Live>();
    if resting() || due(app, &live).is_empty() || live.busy.swap(true, Ordering::Relaxed) {
        return;
    }
    let app = app.clone();
    App::thread("signals", move || {
        for id in due(&app, &live) {
            crate::pieces::safely("signals", "지켜보기", || look(&app, id));
        }
        live.busy.store(false, Ordering::Relaxed);
    });
}

fn due(app: &A, live: &Live) -> Vec<&'static str> {
    let last = live.last.lock().clone();
    let turn = |id: &&'static str| {
        let c = sources::read(&app.store, id);
        c.on && now() - last.get(id).unwrap_or(&0.0) >= c.every()
    };
    let mut all = vec!["server", "github", "page"];
    // AI 가 읽어야 하는 것은 조용한 시간에 쉰다. 끝나면 그동안 온 것까지 한 번에 본다
    if !crate::notice::quiet_at(now()) {
        all.extend(["calendar", "mail"]);
    }
    all.into_iter().filter(turn).collect()
}

/// 하나를 한 번 본다. 못 보면 까닭을 남겨 화면에 보인다.
fn look(app: &A, id: &'static str) {
    let live = app.of::<Live>();
    live.last.lock().insert(id, now());
    let c = sources::read(&app.store, id);
    let got = match id {
        "server" => {
            server::look(app, &c, &server::answers);
            Ok(())
        }
        "page" => {
            let ask = |prompt: &str| crate::engines::once(app, prompt, "", None, Duration::from_secs(60)).ok().and_then(|o| web::verdict(&o.text));
            web::look(app, &|url| crate::chrome::glance(app, url), &ask);
            Ok(())
        }
        "github" => github::look(app, &c, &github::ask),
        _ => mine::look(app, id, &c, &|kind, prompt| connectors::ask(app, kind, prompt)),
    };
    match got {
        Ok(()) => forgive(app, id),
        Err(why) => {
            if ["calendar", "mail"].contains(&id) {
                connectors::missed(app);
            }
            // GitHub 로그인이 풀린 것은 gitpr 가 단추와 함께 알린다
            if why != github::NO_LOGIN {
                let say = format!("{}: {why}", sources::label(id));
                diag::raise(app, Problem { id: format!("link:signal:{id}"), kind: "link", name: "지켜보기".into(), say, fix: None });
            }
            live.errors.lock().insert(id, why);
        }
    }
}

/// 다시 보였거나 껐다. 못 보던 까닭을 내린다.
fn forgive(app: &A, id: &str) {
    app.of::<Live>().errors.lock().remove(id);
    diag::clear(app, &format!("link:signal:{id}"));
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let s = &app.store;
    let on: Vec<&str> = sources::IDS.into_iter().filter(|id| sources::read(s, id).on).collect();
    out.insert("signals".into(), json!({"on": on, "new": s.n("SELECT COUNT(*) FROM signals WHERE state='new'", [])}));
}

pub const PIECE: Piece = Piece { name: "signals", also: &[("signals", 2)], routes: pages::routes, state, every: 20, tick, ..Piece::NONE };

//! 조각(기능) 목록과, 조각이 본체에 끼어드는 자리.
//!
//! 조각 하나 = 파일(또는 폴더) 하나. 파일 맨 아래에 `pub const PIECE: Piece = Piece { name: "memo", routes, ..Piece::NONE };` 를 두고
//! 아래 PIECES 에 한 줄 더한다. 본체(http, state, app)는 고치지 않는다.
use crate::app::{App, A};
use crate::http::Router;
use crate::store::{Finish, Row};
use serde_json::{Map, Value};

/// 끼울 자리. 쓰는 것만 채우고 나머지는 ..Piece::NONE.
#[derive(Clone, Copy)]
pub struct Piece {
    pub name: &'static str,
    /// 이 조각이 함께 맡은 Mac 판 기능의 이름과 판. 화면과 아이폰 앱은 그 이름이 있을 때만 단추를 보인다
    pub also: &'static [(&'static str, u8)],
    /// 주소를 붙인다
    pub routes: fn(&mut Router),
    /// 화면에 보낼 상태에 제 칸을 더한다
    pub state: fn(&A, &mut Map<String, Value>),
    /// 켜질 때 한 번(표 만들기, 스레드 띄우기)
    pub start: fn(&A),
    /// 몇 초마다 할 일. (0 이면 없음)
    pub every: u64,
    pub tick: fn(&A),
    /// 일이 끝나기 앞: 요약·파일·글을 다듬는다
    pub finishing: fn(&A, &Row, &mut Finish),
    /// 일이 끝난 뒤
    pub finished: fn(&A, &Row, &Finish),
    /// 바깥 알림(kind, title, text, extra)
    pub notify: fn(&A, &str, &str, &str, &Value),
    /// 끌 때
    pub stop: fn(&A),
}

impl Piece {
    pub const NONE: Piece = Piece {
        name: "",
        also: &[],
        routes: |_| {},
        state: |_, _| {},
        start: |_| {},
        every: 0,
        tick: |_| {},
        finishing: |_, _, _| {},
        finished: |_, _, _| {},
        notify: |_, _, _, _, _| {},
        stop: |_| {},
    };
}

/// 붙은 조각. 위에서부터 주소를 찾고 차례대로 상태를 다듬는다.
pub const PIECES: &[Piece] = &[
    crate::basic::PIECE,
    crate::i18n::PIECE,
    crate::firstrun::PIECE,
    crate::awake::PIECE,
    crate::settings::PIECE,
    crate::proxy::PIECE,
    crate::backup::PIECE,
    crate::storage::PIECE,
    crate::moving::PIECE,
    crate::diag::PIECE,
    crate::threads::PIECE,
    crate::work::PIECE,
    crate::kin::PIECE,
    crate::link::PIECE,
    crate::taken::PIECE,
    crate::talk::PIECE,
    crate::talk::READY,
    crate::talk::held::PIECE,
    crate::talk::race::PIECE,
    crate::memory::PIECE,
    crate::signals::PIECE,
    crate::addons::PIECE,
    crate::addons::HOOKS,
    crate::extend::PIECE,
    crate::memo::PIECE,
    crate::suggest::PIECE,
    crate::dig::PIECE,
    crate::workbench::PIECE,
    crate::workfolders::PIECE,
    crate::project::PIECE,
    crate::link::DEVICES,
    crate::notice::PIECE,
    crate::terminal_ai::PIECE,
    crate::notice::presence::PIECE,
    crate::notice::seen::PIECE,
    crate::push::PIECE,
    crate::result::PIECE,
    crate::drafts::PIECE,
    crate::site::PIECE,
    crate::gitpr::PIECE,
    crate::ship::PIECE,
    crate::own::PIECE,
    crate::evolve::PIECE,
    crate::expert::PIECE,
    crate::engines::PIECE,
    crate::usage::PIECE,
    crate::permissions::PIECE,
    crate::choice::PIECE,
    crate::lastask::PIECE,
    crate::seek::PIECE,
    crate::chrome::PIECE,
    crate::turn::PIECE,
    crate::phone::PIECE,
    crate::term::PIECE,
    crate::macview::PIECE,
    #[cfg(target_os = "macos")]
    crate::macask::PIECE,
    crate::command::PIECE,
    crate::ports::PIECE,
    crate::toolkit::PIECE,
    crate::hitch::PIECE,
    crate::keybox::PIECE,
    crate::update::PIECE,
    crate::direct::PIECE,
    crate::google::PIECE,
    crate::connectors::PIECE,
    crate::schedule::PIECE,
    crate::daily::PIECE,
    crate::mine::PIECE,
    crate::limitwatch::PIECE,
    crate::messages::PIECE,
    crate::agents::PIECE,
    crate::brain::PIECE,
    crate::channels::PIECE,
    crate::sessions::PIECE,
    crate::status::PIECE,
    crate::bring::PIECE,
    crate::controls::PIECE,
    crate::share::PIECE,
    crate::peers::PIECE,
];

/// 할 수 있는 것의 이름과 판(GET /health 의 features).
pub fn features() -> Map<String, Value> {
    PIECES.iter().flat_map(|p| [(p.name, 1)].into_iter().chain(p.also.iter().copied())).map(|(name, v)| (name.to_string(), Value::from(v))).collect()
}

pub fn router() -> Router {
    let mut r = Router::default();
    crate::web::routes(&mut r);
    for p in PIECES {
        r.owned(p.name);
        (p.routes)(&mut r);
    }
    r
}

/// 조각 하나가 멈춰도 나머지는 돈다.
pub fn safely(name: &str, what: &str, f: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
        crate::note!("{name} 조각이 {what} 에서 멈췄어요");
    }
}

/// 켤 때: 끼울 자리를 저장소에 붙이고, 조각마다 start 를 부르고, 때마다 할 일을 돌린다.
pub fn start(app: &A) {
    let weak = std::sync::Arc::downgrade(app);
    let on = move |f: &dyn Fn(&A)| {
        if let Some(a) = weak.upgrade() {
            f(&a)
        }
    };
    let up = on.clone();
    app.store.finish_pre.write().push(std::sync::Arc::new(move |s, jid, fin| {
        let fin = std::cell::RefCell::new(fin);
        up(&|a| {
            if let Some(j) = s.job(jid) {
                for p in PIECES {
                    safely(p.name, "일 끝내기", || (p.finishing)(a, &j, &mut fin.borrow_mut()));
                }
            }
        });
    }));
    let up = on.clone();
    app.store.finish_post.write().push(std::sync::Arc::new(move |s, jid, fin| {
        up(&|a| {
            if let Some(j) = s.job(jid) {
                for p in PIECES {
                    safely(p.name, "일 끝난 뒤", || (p.finished)(a, &j, fin));
                }
            }
        });
    }));
    app.store.notify_fns.write().push(std::sync::Arc::new(move |kind, title, text, extra| {
        let (title, text) = (&crate::i18n::note(title), &crate::i18n::note(text)); // 알림은 요청 밖에서 나가므로 여기서 옮긴다
        on(&|a| {
            for p in PIECES {
                safely(p.name, "알림", || (p.notify)(a, kind, title, text, extra));
            }
        });
    }));
    let weak = std::sync::Arc::downgrade(app);
    // 스레드에 든 일의 알림은 그 스레드의 상태를 보고 하나로 다듬어 다시 알린다
    let hold = move |kind: &str, title: &str, text: &str, extra: &Value| {
        weak.upgrade().is_some_and(|a| crate::schedule::hush(&a, kind, text, extra) || crate::threads::news::hold(&a, kind, title, text, extra))
    };
    *app.store.notify_hold.write() = Some(std::sync::Arc::new(hold));
    for p in PIECES {
        safely(p.name, "켜기", || (p.start)(app));
    }
    ticker(app);
}

/// 때마다 할 일은 스레드 하나가 차례로 부른다. 오래 걸리는 일은 조각이 제 스레드에서 한다.
fn ticker(app: &A) {
    let app = app.clone();
    let mut due: Vec<(Piece, u64)> = PIECES.iter().filter(|p| p.every > 0).map(|p| (*p, p.every)).collect();
    if due.is_empty() {
        return;
    }
    App::thread("때마다", move || {
        let mut t = 0u64;
        loop {
            let next = due.iter().map(|d| d.1).min().unwrap_or(t + 60).max(t + 1);
            std::thread::sleep(std::time::Duration::from_secs(next - t));
            t = next;
            for (p, at) in due.iter_mut().filter(|d| d.1 <= t) {
                safely(p.name, "때마다 할 일", || (p.tick)(&app));
                *at = t + p.every;
            }
        }
    });
}

// ---------------------------------------------------------------- 저장소가 조각에게 묻는 것
/// 고르기 카드에 더 보일 칸(brief.public). 고르기를 맡은 조각이 채운다.
pub fn ask_choices(more: &Value) -> Vec<(String, Value)> {
    crate::choice::card_extra(more)
}

/// 같은 일을 가리키는 다른 알림들(하나를 읽으면 함께 읽음).
pub fn same_notice(s: &crate::store::Store, id: i64) -> Vec<i64> {
    crate::threads::notice::same(s, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_has_a_name_of_its_own() {
        let names: std::collections::BTreeSet<&str> = PIECES.iter().map(|p| p.name).collect();
        assert!(names.len() == PIECES.len() && !names.contains(""), "{names:?}");
    }
}

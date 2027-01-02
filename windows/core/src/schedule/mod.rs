//! 예약과 되풀이(server/schedule.py, workmore.py 의 예약 덧칸, keep.py 의 일정).
//! 읽기(when, line) → 적기(row, book, talked) → 때가 되면(run, check) → 보이기(card, history, routes).
mod book;
mod calendar;
mod card;
mod check;
mod command;
mod event;
mod history;
mod inbox;
mod line;
mod marks;
mod routes;
pub mod row;
mod run;
mod talked;
#[cfg(test)]
mod tests;
pub mod when;
mod words;

pub use event::{remind, unremind, waits};
pub use inbox::{hush, replied};
pub use line::asks_time;
pub use routes::cards;
pub use talked::{first, Heard};
pub use words::brief;

use crate::prelude::*;
use crate::talk::hand::Slip;
use run::{AGENT, LABEL};
use std::sync::atomic::{AtomicU64, Ordering};

/// 예약이나 바깥 글에서 온 말은 스스로 새 예약을 만들지 못한다. 사람 없이 도는 일이 저절로 늘지 않게.
fn by_itself(src: &str) -> bool {
    matches!(src, "schedule" | "signal")
}

/// 대화 AI 가 `[예약]` 으로 맡긴 줄(talk/hand.rs) → 답할 글. 못 알아들었으면 None.
pub fn book(app: &A, slip: &Slip) -> Option<String> {
    let from = row::From {
        src: slip.src,
        want: slip.want,
        effort: slip.here["effort"].as_str(),
        att: slip.att,
        thread: slip.here["thread"].as_i64(),
        capped: truthy(&slip.here["capped"]),
    };
    if by_itself(slip.src) {
        return None;
    }
    book::book(app, slip.line, slip.said, from)
}

/// 맡은 일이 도구로 부탁한 예약(agents/tools.rs) → {"item", "say"}. src 는 그 일을 맡긴 말이 온 곳, capped 는 그 일에 붙은 상한.
pub fn later(app: &A, text: &str, when: &str, src: &str, capped: bool) -> Result<Value, Bad> {
    if by_itself(src) {
        return bad(403, "예약이나 외부 알림으로 시작한 작업은 새 예약을 만들 수 없어요. 결과에 적어 두면 사용자가 정해요.");
    }
    routes::write(&app.store, &json!({"text": text, "when": when}), row::From { src: "hub", capped, ..Default::default() })
}

/// 사람이 할 일을 적은 말에 때가 있으면 일정에 적고 어떻게 적었는지 말한다. 때가 없으면 None(메모 몫).
pub fn appoint(app: &A, line: &str, src: &str) -> Option<String> {
    event::appoint(&app.store, line, "", src)
}

/// 일이 결과에 적은 일정("일정 적기: 무엇 | 설명 | 때"). 때를 못 읽으면 None.
pub fn plan(app: &A, what: &str, when: &str) -> Option<String> {
    event::appoint(&app.store, what, when, "job")
}

/// 다른 곳에서 돌던 되풀이를 옮겨 적는다. 원래 것과 겹쳐 돌지 않게 멈춘 채로(row.rs from_outside). 못 적으면 거짓.
pub fn bring(s: &Store, text: &str, at: &str) -> bool {
    let from = row::From { src: "import", ..Default::default() };
    let told = line::remind_text(text);
    let kind = if told.is_some() { row::REMIND } else { row::RUN };
    line::with_when(s, at, told.as_deref().unwrap_or(text), kind, now()).is_some_and(|new| row::add(s, &new, from).is_ok())
}

/// 사람이 카드에서 만들기로 고른 예약(agents/left.rs) → {"item", "say"}. 그 스레드에 이어 붙는다.
pub fn by_card(app: &A, text: &str, when: &str, thread: Option<i64>, capped: bool) -> Result<Value, Bad> {
    routes::write(&app.store, &json!({"text": text, "when": when}), row::From { src: "hub", thread, capped, ..Default::default() })
}

/// 그 스레드에 같은 일을 하는 예약이 이미 있나.
pub fn has(s: &Store, text: &str, thread: Option<i64>) -> bool {
    row::live(s).iter().any(|b| b.text == text && b.more.thread() == thread)
}

/// 때로 읽히는 말인가.
pub fn reads_when(at: &str) -> bool {
    when::read(&line::phrase(at), now()).is_some()
}

/// 예약으로 읽히는 줄인가. AI 가 쉴 때 낱말 규칙이 가르는 데 쓴다.
pub fn reads(s: &Store, line: &str, src: &str) -> bool {
    !by_itself(src) && line::read(s, line, false, now()).is_some()
}

fn state(app: &A, m: &mut Map<String, Value>) {
    m.insert("schedule".into(), json!(routes::cards(&app.store)));
    if let Some(today) = m.get_mut("today") {
        calendar::dress(&app.store, today);
    }
    for key in ["jobs", "done"] {
        if let Some(cards) = m.get_mut(key) {
            marks::dress(app, cards);
        }
    }
}

fn start(app: &A) {
    let s = &app.store;
    row::table(s);
    let words = json!([{"cmd": "예약 목록", "desc": "예약해 둔 것 보기"}, {"cmd": "하루 정리", "desc": "오늘 정리를 지금 보기"}]);
    s.agent_touch(AGENT, Some(LABEL));
    s.x("UPDATE agents SET commands=? WHERE id=?", (words.to_string(), AGENT));
}

const EVERY: u64 = 10;
/// 몇 번째로 살피는가.
#[derive(Default)]
struct Turns(AtomicU64);

fn tick(app: &A) {
    run::due(app);
    inbox::read(app);
    inbox::forward(app);
    inbox::give_up(app);
    let n = app.of::<Turns>().0.fetch_add(1, Ordering::Relaxed);
    if n.is_multiple_of(60 / EVERY) {
        app.store.agent_touch(AGENT, Some(LABEL)); // 메신저에 플롭이 자리에 있는 것으로 보이게
    }
    if n.is_multiple_of(86400 / EVERY) {
        row::sweep(&app.store, now());
    }
}

pub const PIECE: Piece = Piece { name: "schedule", routes: routes::routes, state, start, every: EVERY, tick, ..Piece::NONE };

//! 폰으로 보내는 알림(server/channels/apns.py). 저장소가 알릴 일이 생겼다고 하면 보낼지 정하고(plan), 잠가서 중계로 보낸다(link/mail).
//!
//! 이 PC 에는 Apple 열쇠가 없어 곧바로 보내지 않는다. 폰이 중계에 제 번호를 맡기고 그 자리를 잠긴 길로 알려 주면 그리로 보낸다.
mod gate;
mod journal;
mod plan;

use crate::link::{self, mail};
use crate::prelude::*;
use crate::{i18n, notice, os};
use parking_lot::Mutex;
pub use plan::hidden;
use plan::{Around, Event, Memory};
use std::sync::OnceLock;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

pub const PIECE: Piece = Piece { name: "push", routes, start, every: 60, tick, notify, ..Piece::NONE };

/// 이 PC 를 이만큼 만지지 않았으면 자리에 없는 것으로 본다.
const AWAY: f64 = 120.0;
/// 허용 카드가 닫히기 이만큼 앞서 한 번 더 알린다.
const CLOSING: f64 = 300.0;

#[derive(Default)]
struct Push {
    line: OnceLock<UnboundedSender<Event>>,
    memory: Mutex<Memory>,
    log: journal::Journal,
}

// ---------------------------------------------------------------- 줄 세우기
fn start(app: &A) {
    let (tx, queue) = unbounded_channel();
    if app.of::<Push>().line.set(tx).is_ok() {
        app.rt.spawn(work(app.clone(), queue));
    }
}

/// 저장소 자물쇠를 쥔 채 불리기도 하므로 줄에만 세운다.
fn notify(app: &A, kind: &str, title: &str, text: &str, extra: &Value) {
    put(app, Event { kind: kind.into(), title: title.into(), text: text.into(), extra: extra.clone() });
}

fn put(app: &A, ev: Event) {
    if let Some(line) = app.of::<Push>().line.get() {
        let _ = line.send(ev); // 끄는 중이면 받는 쪽이 없다
    }
}

async fn work(app: A, mut queue: UnboundedReceiver<Event>) {
    while let Some(ev) = queue.recv().await {
        let app = app.clone();
        let _ = tokio::task::spawn_blocking(move || send(&app, &ev)).await;
    }
}

// ---------------------------------------------------------------- 보내기
fn away() -> bool {
    os::idle().is_none_or(|s| s >= AWAY)
}

/// 앱 그림에 붙는 숫자. 내 차례가 몇 개인지는 받은 일 화면이 정한다.
fn badge(app: &A) -> Option<i64> {
    crate::state::full(app).get("inbox").and_then(|v| v["count"].as_i64())
}

/// 하나를 정하고 보낸다. 보낸 폰의 수.
fn send(app: &A, ev: &Event) -> usize {
    let Some(link) = link::of(app) else { return 0 };
    let phones: Vec<String> = link.listening().into_iter().map(|(id, _)| id).collect();
    if phones.is_empty() {
        return 0;
    }
    let kept = app.of::<Push>();
    let away = away();
    let around = Around {
        now: now(),
        away,
        watching: notice::presence::watching(app, away),
        quiet: notice::quiet_at(now()),
        place: notice::place(&app.store, &ev.kind, &ev.extra),
        prefs: notice::prefs(),
    };
    let planned = plan::plan(&mut kept.memory.lock(), ev, &around);
    let mut letter = match planned {
        Ok(l) => l,
        Err(skip) => {
            kept.log.add(ev, skip.key.as_deref(), around.place.1, 0, skip.why);
            return 0;
        }
    };
    if letter.level >= 3 {
        letter.note.only = Some(phones.into_iter().filter(|p| !around.prefs.only_mine.contains(p)).collect());
    }
    if !letter.note.silent {
        letter.note.badge = badge(app);
        letter.note.title = i18n::note(&letter.note.title);
        letter.note.body = letter.note.body.lines().map(i18n::note).collect::<Vec<_>>().join("\n");
    }
    let sent = mail::send(&link, &letter.note);
    if ev.kind != "clear" {
        kept.log.add(ev, Some(&letter.key), around.place.1, sent, if sent > 0 { "" } else { "보내지 못함" });
    }
    sent
}

/// 설정 화면의 아이폰 알림 줄.
pub fn status(app: &A) -> Value {
    let n = link::of(app).map(|l| l.listening().len()).unwrap_or(0);
    let say = if n > 0 { format!("켜짐 · 새 연결 {n}대") } else { "아이폰 앱을 한 번 열면 켜져요".into() };
    json!({"on": n > 0, "say": say, "devices": n, "can_test": n > 0})
}

// ---------------------------------------------------------------- 1분마다
fn tick(app: &A) {
    let quiet = notice::quiet_at(now());
    let (night, warned) = {
        let kept = app.of::<Push>();
        let mut m = kept.memory.lock();
        let ended = std::mem::replace(&mut m.was_quiet, quiet) && !quiet;
        (ended.then(|| m.night()).flatten(), m.warned.clone())
    };
    if let Some(ev) = night.filter(|_| away()) {
        put(app, ev);
    }
    let soon = app.store.q("SELECT id, title, more, expires FROM asks WHERE status='pending' AND expires IS NOT NULL", []);
    app.of::<Push>().memory.lock().warned.retain(|id| soon.iter().any(|r| r.i("id") == *id));
    for r in soon {
        let (id, left, more) = (r.i("id"), r.f("expires") - now(), r.json("more"));
        // plop 밖 세션의 카드(src)는 끝 시각이 늘 짧게 밀려 늘 곧 닫힐 것처럼 보인다
        if warned.contains(&id) || !(0.0..=CLOSING).contains(&left) || !more["src"].is_null() {
            continue;
        }
        app.of::<Push>().memory.lock().warned.insert(id);
        let extra = json!({"id": id, "level": 1, "open": format!("ask:{id}"), "nid": format!("ask-{id}"), "closing": true, "say": st(&more["say"])});
        put(app, Event { kind: "ask".into(), title: r.s("title").into(), text: String::new(), extra });
    }
}

// ---------------------------------------------------------------- 주소
fn routes(r: &mut Router) {
    r.post("/push/register", r_register);
    r.post("/push/test", r_test);
    r.post("/push/live", r_live);
    r.get("/push/log", r_log);
}

fn hex(v: &Value, min: usize, max: usize) -> bool {
    let s = st(v);
    (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 앱이 켜질 때마다 알려 주는 Apple 기기 번호. 여기서는 쓸 데가 없어 적어 두지 않고 형편만 답한다.
fn r_register(app: &A, rq: &Rq) -> Res {
    if !hex(&rq.json()?["token"], 64, 200) {
        return bad(400, "기기 번호 모양이 맞지 않아요.");
    }
    Ok(json!({"ok": true, "push": status(app)}).into())
}

fn r_test(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    if status(app)["can_test"] != true {
        return bad(409, "아이폰 앱을 한 번 열면 켜져요.");
    }
    let ev = Event { kind: "test".into(), title: String::new(), text: String::new(), extra: json!({"level": 2, "open": "set", "nid": "test"}) };
    Ok(json!({"ok": true, "sent": send(app, &ev)}).into())
}

/// 잠금 화면에 떠 있는 진행 표시(Live Activity)의 번호. 이것은 Apple 열쇠로만 고칠 수 있고 중계도 받지 않는다.
/// 되지 않는다고 답하면 앱이 스스로 고치고 닫는다.
fn r_live(_: &A, rq: &Rq) -> Res {
    if !hex(&rq.json()?["token"], 32, 400) {
        return bad(400, "Live Activity 토큰 모양이 맞지 않아요.");
    }
    Ok(json!({"ok": false}).into())
}

fn r_log(app: &A, rq: &Rq) -> Res {
    let days = match rq.q("days") {
        None => 7,
        Some(d) => d.parse::<i64>().map_err(|_| Bad::new(400, "days 는 1~30 사이 숫자여야 해요."))?.clamp(1, journal::KEEP_DAYS),
    };
    Ok(app.of::<Push>().log.summary(days).into())
}

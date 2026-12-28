//! 폰으로 보내는 알림(server/channels/apns.py). 저장소가 알릴 일이 생겼다고 하면 보낼지 정하고(plan), 잠가서 중계로 보낸다(link/mail).
//!
//! Apple 발송 설정이 있는 개인용 본체는 직접 보내고, 그 밖에는 폰이 중계에서 받아 온 번호로 보낸다.
mod again;
pub(crate) mod direct;
mod gate;
mod journal;
mod live;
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
        live::start(app);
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
    let kept = app.of::<Push>();
    if phones.is_empty() {
        if ev.kind == "ask" {
            kept.log.add(ev, None, notice::place(&app.store, &ev.kind, &ev.extra).1, 0, "알림을 받을 기기가 없어요");
        }
        return 0;
    }
    let (at, away) = (now(), away());
    let place = notice::place(&app.store, &ev.kind, &ev.extra);
    let prefs = notice::prefs();
    let card = (ev.kind == "ask").then(|| app.store.ask(int(&ev.extra["id"]))).flatten();
    if card.as_ref().is_some_and(|a| a.s("status") != "pending") {
        kept.log.add(ev, None, place.1, 0, "이미 답한 카드"); // 저절로 허용됐거나 보내기 앞서 답했다
        return 0;
    }
    let same = card.filter(|_| prefs.ask_once).and_then(|a| again::key(place.1, a.oi("job_id")));
    let hush = same.as_ref().is_some_and(|k| ev.extra["hush"].as_bool().unwrap_or_else(|| again::rang_lately(&app.store, k, at)));
    let around = Around { now: at, away, watching: notice::presence::watching(app, away), quiet: notice::quiet_at(at), place, same, hush, prefs };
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
    let ends: Vec<i64> = ev.extra["ends"].as_array().into_iter().flatten().map(int).collect();
    let grouped = around.same.is_some() || ev.kind == "turn" && around.place.1.is_some();
    if sent > 0 && !hush && grouped {
        again::mark(&app.store, Some(&letter.key), &ends, at);
    }
    let why = match sent {
        0 => "보내지 못함",
        _ if hush => "같은 일이라 소리 없이",
        _ if !ends.is_empty() => "10분 답 없어 다시 울림",
        _ => "",
    };
    if ev.kind != "clear" {
        kept.log.add(ev, Some(&letter.key), around.place.1, sent, why);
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
    let night = {
        let kept = app.of::<Push>();
        let mut m = kept.memory.lock();
        let ended = std::mem::replace(&mut m.was_quiet, quiet) && !quiet;
        ended.then(|| m.night()).flatten()
    };
    let away = away();
    if let Some(ev) = night.filter(|_| away) {
        put(app, ev);
    }
    // 화면을 보고 있으면 다음에 다시 살핀다
    if link::of(app).is_some_and(|l| !l.listening().is_empty()) && !notice::presence::watching(app, away) {
        remind(app, now());
    }
}

/// 답을 기다리는 확인 카드를 다시 알린다.
fn remind(app: &A, at: f64) {
    let (s, once, kept) = (&app.store, notice::prefs().ask_once, app.of::<Push>());
    let mut rows = s.q("SELECT * FROM asks WHERE status='pending' ORDER BY id DESC", []);
    let mut m = kept.memory.lock();
    m.warned.retain(|id| rows.iter().any(|r| r.i("id") == *id));
    let first = !std::mem::replace(&mut m.looked, true);
    // plop 밖 세션의 카드(src)는 끝 시각이 늘 짧게 밀려 늘 곧 닫힐 것처럼 보인다
    rows.retain(|r| r.json("more")["src"].is_null());
    let key = |r: &Row| again::key(notice::place(s, "ask", &json!({"id": r.i("id")})).1, r.oi("job_id")).filter(|_| once);
    let cards = rows.iter().map(|r| again::Card { id: r.i("id"), key: key(r), created: r.f("created"), expires: r.of("expires") }).collect();
    let mut rung = false;
    for one in again::due(s, cards, &m.warned, at) {
        if one.closing {
            m.warned.insert(one.id);
        }
        let loud = !one.ends.is_empty();
        if loud && first && std::mem::replace(&mut rung, true) {
            again::mark(s, None, &one.ends, at); // 막 켜졌다. 그사이 밀린 카드가 한꺼번에 울리지 않게 하나만 울린다
            continue;
        }
        let Some(r) = rows.iter().find(|r| r.i("id") == one.id) else { continue };
        let mut extra = s.ask_extra(r);
        (extra["closing"], extra["hush"], extra["ends"]) = (one.closing.into(), one.hush.into(), json!(one.ends));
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
    let ev = Event { kind: "test".into(), title: String::new(), text: String::new(), extra: json!({"level": 2, "open": "set:notify", "nid": "test"}) };
    let sent = send(app, &ev);
    Ok(json!({"ok": true, "sent": sent, "why": if sent > 0 { None } else { Some(why(link::of(app).and_then(|l| l.unsent()))) }}).into())
}

/// 한 대에도 가지 않은 까닭과 다음에 할 일.
fn why(unsent: Option<&str>) -> String {
    match unsent {
        Some(w) => format!("{w}. 아이폰에서 plop 을 한 번 연 뒤 다시 보내 주세요"),
        None => "알림을 전하는 곳에 닿지 않아요. 잠시 뒤 다시 보내 주세요".into(),
    }
}

fn r_live(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    if !hex(&d["token"], 32, 400) {
        return bad(400, "Live Activity 토큰 모양이 맞지 않아요.");
    }
    Ok(json!({"ok": live::register(app, &d)}).into())
}

fn r_log(app: &A, rq: &Rq) -> Res {
    let days = match rq.q("days") {
        None => 7,
        Some(d) => d.parse::<i64>().map_err(|_| Bad::new(400, "days 는 1~30 사이 숫자여야 해요."))?.clamp(1, journal::KEEP_DAYS),
    };
    Ok(app.of::<Push>().log.summary(days).into())
}

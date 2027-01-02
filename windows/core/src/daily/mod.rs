//! 하루 정리(server/daily.py). 저녁에 한 번, 오늘 끝난 일과 기다리는 것, 남은 한도, 내일까지의 예약을 한 장으로 알린다.
//! 보내는 때는 예약 한 줄(kind=daily)이라 "예약 목록"에 보이고 같은 방법으로 멈추거나 때를 바꾼다. 알릴 것이 없는 날은 보내지 않는다.
mod digest;
mod page;
#[cfg(test)]
mod tests;

use crate::prelude::*;
use crate::schedule::row::{self, Booked, From, New, DAILY};
use crate::schedule::when::{self, say, Rule, When};
use crate::store::NewMsg;
use digest::Digest;
use fancy_regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

const DEFAULT_AT: (u32, u32) = (21, 0);
/// 처음 한 번 만들었다는 표시. 사람이 지운 것을 되살리지 않는다
const MADE_KEY: &str = "daily_made";
const LAST_KEY: &str = "daily_last";
const NOTHING: &str = "오늘은 아직 끝난 일도, 기다리는 것도, 내일 예약도 없어요.";

/// 켜져 있거나 멈춰 둔 하루 정리.
fn booked(s: &Store) -> Option<Booked> {
    row::live(s).into_iter().filter(|b| b.kind == DAILY).min_by_key(|b| b.id)
}

fn when_at(at: (u32, u32)) -> Option<When> {
    let rule = Rule::daily(at);
    rule.next(now()).map(|next| When { rule, next })
}

fn make(s: &Store, at: (u32, u32)) -> Option<Booked> {
    let new = New::of("하루 정리", when_at(at)?, DAILY);
    row::add(s, &new, From { src: "plop", ..From::default() }).ok()
}

fn start(app: &A) {
    let (s, c) = (&app.store, conf::get());
    if truthy(&s.get(MADE_KEY)) || truthy(&c["daily"]["off"]) || booked(s).is_some() {
        return;
    }
    let at = c["daily"]["at"].as_str().and_then(when::rule::hm).unwrap_or(DEFAULT_AT);
    if make(s, at).is_some() {
        s.set(MADE_KEY, 1);
    }
}

fn dir() -> PathBuf {
    conf::data().join("daily")
}

/// 정리를 만들어 두고 메신저로 보낸다 → (적어 둘 말, 생긴 것).
pub fn send(app: &A) -> (String, Value) {
    let (s, d) = (&app.store, Digest::build(app, now()));
    if d.empty() {
        return ("오늘은 알릴 것이 없어 보내지 않음".into(), Value::Null);
    }
    let file = dir().join(format!("{}.html", d.day()));
    if let Err(e) = std::fs::create_dir_all(dir()).and_then(|_| write_file(&file, page::page(&d).as_bytes())) {
        crate::note!("하루 정리를 저장하지 못했어요: {e}");
    }
    let text = d.text();
    // 소식을 하루 한 장으로 받기로 했으면 이 카드가 그날의 소식 한 줄이다. 아니면 소리 없이 모은다
    let id = s.msg_send(NewMsg {
        agent: "plop".into(),
        text: text.clone(),
        kind: "report".into(),
        label: Some("플롭".into()),
        card: d.card(),
        quiet: !d.brief,
        nid: d.brief.then(|| format!("brief-{}", d.day())),
        ..Default::default()
    });
    let last = json!({
        "day": d.day(), "title": d.title, "at": d.made, "url": format!("/daily/{}", d.day()), "text": text,
        "done": d.done.len(), "waiting": d.wait.count(), "ahead": d.ahead.len(), "msg": id,
    });
    s.set(LAST_KEY, last);
    s.changed();
    (String::new(), json!({"msg": id, "day": d.day()}))
}

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{}{}", $pat, r"[\s.!~?？요]*$")).unwrap());)* };
}

rx! {
    SHOW = r"^(오늘\s*)?하루\s*정리(\s*지금)?(\s*(해|보여|알려)\s*(줘|주세요))?";
    OFF = r"^하루\s*정리\s*(는|은|를|을)?\s*(이제\s*)?(꺼|끄|그만|그만해|멈춰|보내지\s*마)\s*(줘|주세요)?";
    ON = r"^하루\s*정리\s*(는|은|를|을)?\s*(다시\s*)?(켜|시작해|보내)\s*(줘|주세요)?";
    MOVE = concat!(
        r"^하루\s*정리\s*(?:는|은|를|을)?\s*(?:시간\s*)?(?:을|를)?\s*(.{2,40}?)\s*(?:으로|로|에)\s*",
        r"(?:바꿔|옮겨|해|맞춰|보내|받을래|받고\s*싶어)\s*(?:줘|주세요)?"
    );
}

/// 하루 정리를 다루는 말이면 하고 답할 글.
pub fn command(app: &A, t: &str) -> Option<String> {
    let s = &app.store;
    let is = |re: &Regex| re.is_match(t).unwrap_or(false);
    if is(&SHOW) {
        let d = Digest::build(app, now());
        return Some(if d.empty() { NOTHING.into() } else { d.text() });
    }
    if is(&OFF) {
        if let Some(b) = booked(s).filter(|b| b.status == "on") {
            row::set_status(s, &b, "paused", None);
        }
        return Some("하루 정리를 보내지 않을게요. \"하루 정리 켜 줘\"라고 하면 다시 보내요.".into());
    }
    if is(&ON) {
        let b = match booked(s) {
            Some(b) => {
                row::set_status(s, &b, "on", None);
                b
            }
            None => make(s, DEFAULT_AT)?,
        };
        return Some(format!("하루 정리를 {}에 보낼게요.", say::rule(&b.rule)));
    }
    let at = MOVE.captures(t).ok().flatten().map(|c| c[1].to_string())?;
    Some(change(s, &at))
}

fn change(s: &Store, at: &str) -> String {
    use chrono::Timelike;
    let clock = when::read(at, now()).and_then(|w| match w.rule.kind {
        when::rule::Kind::Once => Some(when::Zone::Here.wall(w.next)).map(|t| (t.hour(), t.minute())),
        when::rule::Kind::Daily => Some(w.rule.clock()),
        _ => None,
    });
    let Some(new) = clock.and_then(when_at) else {
        return "하루 정리를 받을 때를 알아듣지 못했어요. \"하루 정리 저녁 8시로 바꿔 줘\"처럼 말해 주세요.".into();
    };
    let said = say::rule(&new.rule);
    match booked(s) {
        Some(b) => {
            row::set_when(s, b.id, &new, &said);
            row::set_next(s, b.id, Some(new.next)); // 멈춰 두었어도 때를 정했으면 다시 보낸다
            s.changed();
        }
        None => drop(make(s, new.rule.clock())),
    }
    format!("하루 정리를 이제 {said}에 보낼게요.")
}

fn state(app: &A, m: &mut Map<String, Value>) {
    let (b, last) = (booked(&app.store), app.store.get(LAST_KEY));
    let mut out = json!({"on": b.as_ref().is_some_and(|b| b.status == "on")});
    if let Some(b) = &b {
        out["at"] = json!(b.rule.at);
    }
    if let Some(last) = last.as_object() {
        out["last"] = Value::Object(last.iter().filter(|(k, _)| *k != "text").map(|(k, v)| (k.clone(), v.clone())).collect());
    }
    m.insert("daily".into(), out);
}

fn html(body: String) -> Res {
    let headers = vec![
        ("cache-control", "no-store".into()),
        ("content-security-policy", page::CSP.into()),
        ("x-content-type-options", "nosniff".into()),
        ("referrer-policy", "no-referrer".into()),
    ];
    Ok(Reply::Bytes(crate::http::Blob { ctype: "text/html; charset=utf-8".into(), body: body.into(), headers }))
}

fn one_day(_: &A, rq: &Rq) -> Res {
    // 날짜로 읽히는 이름만 파일로 찾는다
    let day = rq.s(0).parse::<chrono::NaiveDate>().ok();
    match day.and_then(|d| std::fs::read_to_string(dir().join(format!("{d}.html"))).ok()) {
        Some(page) => html(page),
        None => bad(404, "그날의 하루 정리는 없어요."),
    }
}

pub const PIECE: Piece = Piece {
    name: "daily",
    routes: |r| {
        r.get("/daily", |app, _| html(page::page(&Digest::build(app, now()))));
        r.get("/daily.txt", |app, _| Ok(Reply::Text(Digest::build(app, now()).text() + "\n")));
        r.get("/daily.json", |app, _| Ok(Digest::build(app, now()).json().into()));
        r.get("/daily/{s}", one_day);
    },
    state,
    start,
    ..Piece::NONE
};

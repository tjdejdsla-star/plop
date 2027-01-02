//! 예약 주소(server/schedule.py install, workmore.py w_sched).
use super::book::{change, Change};
use super::command::{act, Act};
use super::row::{self, Booked, Checks, Follow, From, New, MAX_TEXT, REMIND, RUN};
use super::when::{self, say};
use super::{card, history, line, words};
use crate::prelude::*;
use crate::{rules, threads};
use regex::Regex;
use std::sync::LazyLock;

/// 자동화 예시 꾸러미. 고르면 말로 만들기 칸에 채워 넣는다
const TEMPLATES: &str = include_str!("templates.json");
/// 한 번에 가져올 줄 수
const IMPORT: usize = 40;
const GONE: &str = "그 예약은 없어요.";

fn list(app: &A, _: &Rq) -> Res {
    Ok(json!({"schedule": cards(&app.store)}).into())
}

pub fn cards(s: &Store) -> Vec<Value> {
    row::live(s).iter().map(|b| card::card(s, b)).collect()
}

fn said<'a>(d: &'a Value, k: &str) -> Option<&'a str> {
    d[k].as_str().map(str::trim).filter(|t| !t.is_empty())
}

/// {"text", "when"} 또는 때가 든 {"text"} 를 읽는다.
fn read(s: &Store, d: &Value) -> Result<New, Bad> {
    let text = d["text"].as_str().map(str::trim).unwrap_or("");
    if text.chars().count() < 2 {
        return bad(400, "무엇을 할지(text)가 비어 있어요.");
    }
    if text.chars().count() > MAX_TEXT {
        return bad(413, format!("글이 너무 길어요. {MAX_TEXT}자까지 받아요."));
    }
    let Some(at) = said(d, "when") else {
        return line::read(s, text, true, now())
            .ok_or_else(|| Bad::new(400, "글에서 때를 찾지 못했어요. when 을 따로 보내거나 \"내일 아침 8시에 …\"처럼 적어 주세요."));
    };
    let told = line::remind_text(text);
    let kind = if told.is_some() { REMIND } else { RUN };
    match line::with_when(s, &head(at, 200), told.as_deref().unwrap_or(text), kind, now()) {
        Some(new) => Ok(new),
        None => bad(400, "언제인지(when) 알아듣지 못했어요. \"내일 아침 8시\", \"매주 월요일 8시\", \"2026-12-01T08:00\"처럼 적어 주세요."),
    }
}

/// 언제까지: 숫자나 글("12월 31일까지", "다음 주 금요일") → 그날의 끝.
fn until(v: &Value) -> Result<Option<f64>, Bad> {
    if !truthy(v) {
        return Ok(None);
    }
    let end = match v.as_str() {
        Some(t) => when::day_end(t, now()),
        None => v.as_f64(),
    };
    match end {
        None => bad(400, "끝(until)을 알아듣지 못했어요. '12월 31일까지'나 2026-12-31 처럼 적어 주세요."),
        Some(t) if t < now() => bad(400, "끝(until)이 이미 지났어요."),
        t => Ok(t),
    }
}

/// 요청에 적은 덧칸을 고친다. 적지 않은 칸은 그대로 두고, null 이면 뗀다.
fn more(s: &Store, d: &Value, mut m: row::More) -> Result<row::More, Bad> {
    if let Some(v) = d.get("max_runs") {
        m.max_runs = match v.as_i64() {
            _ if !truthy(v) => None,
            Some(n) if (1..=1000).contains(&n) => Some(n),
            _ => return bad(400, "max_runs 는 1~1000 사이 숫자예요."),
        };
    }
    if let Some(v) = d.get("until") {
        m.until = until(v)?;
    }
    if let Some(v) = d.get("thread") {
        m.follow = match v.as_i64() {
            _ if !truthy(v) => None,
            _ if *v == true => Some(Follow::First(None)),
            Some(t) if s.n("SELECT COUNT(*) FROM threads WHERE id=?", [t]) > 0 => Some(Follow::Fixed(t)),
            Some(_) => return bad(404, "그 스레드가 없어요."),
            None => return bad(400, "thread 는 true(첫 차례의 줄로 이어 받기)나 줄 번호예요."),
        };
    }
    Ok(m)
}

fn checks(v: &Value) -> Result<Checks, Bad> {
    let text = |k: &str| said(v, k).filter(|t| t.len() < 500).map(String::from);
    let c = Checks { file: text("file"), url: text("url"), mail: v["mail"] == true };
    match &c.url {
        Some(u) if !u.starts_with("http://") && !u.starts_with("https://") => bad(400, "주소(url)는 http 로 시작해야 해요."),
        _ => Ok(c),
    }
}

fn project(s: &Store, v: &Value) -> Result<Option<String>, Bad> {
    match v.as_str().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => threads::project(s, p, false).map(Some).ok_or_else(|| Bad::new(404, "그 프로젝트는 없어요.")),
        None => Ok(None),
    }
}

fn found(s: &Store, id: i64) -> Result<Booked, Bad> {
    row::one(s, id).ok_or_else(|| Bad::new(404, GONE))
}

fn make(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    static AI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,40}$").unwrap());
    let from = From { src: "hub", want: d["engine"].as_str().filter(|e| AI.is_match(e)), ..From::default() };
    write(&app.store, &d, from).map(Into::into)
}

/// 예약 하나를 적는다 → 화면에 줄 카드와 알리는 말.
pub(super) fn write(s: &Store, d: &Value, from: From) -> Result<Value, Bad> {
    let mut new = read(s, d)?;
    new.more = more(s, d, new.more)?;
    if d.get("checks").is_some() {
        new.checks = checks(&d["checks"])?;
    }
    if d.get("project").is_some() {
        new.project = project(s, &d["project"])?;
    }
    new.quiet = d.get("quiet").map_or(new.quiet, truthy);
    let b = row::add(s, &new, from).map_err(|e| Bad::new(409, e))?;
    Ok(json!({"item": card::card(s, &b), "say": words::made(&b)}))
}

fn edit(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let b = found(s, rq.n(0))?;
    if !b.live() {
        return bad(404, GONE);
    }
    // 틀린 칸이 하나라도 있으면 아무것도 바꾸지 않게 먼저 다 읽는다
    more(s, &d, b.more.clone())?;
    let checks = d.get("checks").map(checks).transpose()?;
    let project = d.get("project").map(|p| self::project(s, p)).transpose()?;
    let text = |k: &str| said(&d, k).map(one_line).unwrap_or_default();
    change(s, &b, Change { at: &head(&text("when"), 200), text: &text("text"), kind: None }, now()).map_err(|e| Bad::new(400, e))?;
    // 새 때에 적힌 "10번만"은 위에서 적혔다. 따로 보낸 칸은 그 위에 얹는다
    let kept = found(s, b.id)?.more;
    let more = more(s, &d, kept.clone())?;
    if more != kept {
        row::set_more(s, b.id, &more);
    }
    if let Some(q) = d.get("quiet") {
        row::set_quiet(s, b.id, truthy(q));
    }
    if let Some(c) = checks {
        row::set_checks(s, b.id, &c);
    }
    if let Some(p) = project {
        row::set_project(s, b.id, p.as_deref());
    }
    s.changed();
    Ok(json!({"ok": true, "item": card::card(s, &found(s, b.id)?)}).into())
}

fn button(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let action = Act::read(rq.s(1)).ok_or_else(|| Bad::new(404, GONE))?;
    let item = found(&app.store, id)?;
    // 예전 앱도 지운 항목의 되돌리기에는 resume을 보낸다.
    let say = if action == Act::Resume && (item.status == "cancelled" || rq.json()?["undo"] == true) {
        if !row::undo_cancel(&app.store, &item) {
            return bad(409, "이미 바뀐 예약이에요. 목록을 다시 확인해 주세요.");
        }
        "지운 예약을 되돌렸어요.".to_string()
    } else {
        act(app, id, action).ok_or_else(|| Bad::new(404, GONE))?
    };
    Ok(json!({"ok": true, "say": say, "item": card::card(&app.store, &found(&app.store, id)?)}).into())
}

/// 만들기 전에 어떻게 읽었는지 보여 준다.
fn preview(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let new = read(s, &d)?;
    let m = more(s, &d, new.more.clone())?;
    let ask = ["물어", "확인받", "확인 받", "허락"].iter().any(|w| new.text.contains(w));
    let tell = match () {
        _ if m.thread().is_some() => "이 스레드에 이어서 진행해요",
        _ if new.kind == REMIND => "알림으로 보내요",
        _ => "끝나면 plop 알림으로 알려요",
    };
    Ok(json!({
        "when": say::when(&new.when.rule, new.when.next, now()), "what": rules::tidy(&new.text), "kind": new.kind, "tell": tell,
        "ask": if ask { "하기 전에 물어봐요" } else { "묻지 않고 해요(되돌릴 수 없는 일만 물어요)" },
        "until": m.until.map(|t| say::until(t, now())),
    })
    .into())
}

/// 다른 비서 앱의 예약 목록을 붙여 넣은 글: 어떻게 옮길지 보이고, apply 면 꺼 둔 채로 만든다.
fn import(app: &A, rq: &Rq) -> Res {
    static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[-*•]|\d+[.)])\s*").unwrap());
    let (s, d) = (&app.store, rq.json()?);
    let Some(text) = said(&d, "text") else {
        return bad(400, "가져올 글(text)이 비어 있어요. 다른 앱의 예약·규칙 목록을 붙여 넣어 주세요.");
    };
    let (mut items, mut made) = (vec![], vec![]);
    for l in text.lines().map(|l| BULLET.replace(l, "").trim().to_string()).filter(|l| l.chars().count() > 3).take(IMPORT) {
        let short = head(&l, 120);
        let Some(new) = line::read(s, &head(&l, MAX_TEXT), true, now()) else {
            items.push(json!({"line": short, "ok": false, "say": "때를 못 찾아 건너뛰어요"}));
            continue;
        };
        let mut it = json!({"line": short, "ok": true, "what": rules::tidy(&new.text), "when": say::when(&new.when.rule, new.when.next, now())});
        if d["apply"] == true {
            match row::add(s, &new, From { src: "import", ..From::default() }) {
                Ok(b) => {
                    row::set_status(s, &b, "paused", Some(row::BROUGHT_IS_OFF));
                    it["id"] = json!(b.id);
                    made.push(b.id);
                }
                Err(e) => (it["ok"], it["say"]) = (json!(false), json!(e)),
            }
        }
        items.push(it);
    }
    let n = items.iter().filter(|i| i["ok"] == true).count();
    let say = match (made.len(), n) {
        (0, 0) => "때가 적힌 줄을 찾지 못했어요.".into(),
        (0, n) => format!("{n}개를 이렇게 옮길게요. 가져오기를 누르면 꺼 둔 채로 만들어요."),
        (m, _) => format!("{m}개를 꺼 둔 채로 가져왔어요. 예약 목록에서 켜 주세요."),
    };
    Ok(json!({"items": items, "made": made, "say": say}).into())
}

fn why(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let (reasons, b) = history::why(s, rq.n(0));
    let b = b.ok_or_else(|| Bad::new(404, GONE))?;
    Ok(json!({"say": reasons.join(" "), "reasons": reasons, "item": card::card(s, &b)}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/schedule", list);
    r.post("/schedule", make);
    r.get("/schedule/templates", |_, _| Ok(json!({"groups": parse(TEMPLATES)}).into()));
    r.post("/schedule/preview", preview);
    r.post("/schedule/import", import);
    // Mac 에 걸린 정기 작업(launchd)을 보는 자리다. 윈도우에는 그런 것을 걸지 않으니 늘 비어 있다
    r.get("/schedule/mac", |_, _| Ok(json!({"items": []}).into()));
    r.post("/schedule/{n}", edit);
    r.post("/schedule/{n}/{cancel|pause|resume|run}", button);
    r.get("/schedule/{n}/runs", |app, rq| Ok(history::list(&app.store, &found(&app.store, rq.n(0))?).into()));
    r.get("/schedule/{n}/why", why);
    r.get("/days", super::calendar::days);
}

//! 받은 말이 대화·일 가운데 어디로 갔는지 알리고, 잘못 갔으면 옮기고, 옮긴 것을 기억한다(server/talkroute.py).
//!
//! 화면은 POST /capture 의 답에서 route.to 가 pending 이면 물방울만 생각하게 두고 `route` 사건을 기다린다.
//! 그래서 어떤 길로 끝나든(답, 넘김, 실패) 말 하나에 꼭 한 번 보낸다.
use super::sort::Mode;
use super::{hand, plan, reply, split, tasks, Line, Talks, Turn, ATT_MARK};
use crate::prelude::*;
use crate::{rules, threads, work};
use parking_lot::Mutex;
use std::collections::HashSet;

/// 사람이 옮긴 말 [{text, to, at, was?}]
const FIXES: &str = "route_fixes";
/// 말마다 처음 간 곳 [{at, to, by, n, ids, final?, fixed?}]
const LOG: &str = "route_log";
/// 끝나기를 기다리는 일 {일 번호: 대화 줄 번호}
const TRACES: &str = "route_traces";
const MOST_FIXES: usize = 60;
const MOST_LOG: usize = 3000;
const LOG_DAYS: f64 = 15.0;
const MOST_TRACES: usize = 200;
const WEEK: f64 = 7.0 * 86400.0;

/// 답할 자리마다의 표시.
#[derive(Default)]
pub(super) struct Marks {
    /// 어디로 갈지 아직 알리지 않은 자리
    open: Mutex<HashSet<i64>>,
    /// 사람이 이미 다른 쪽으로 옮긴 자리. 뒤늦게 오는 답은 버린다
    moved: Mutex<HashSet<i64>>,
}

// ---------------------------------------------------------------- 알리기
/// 이 답 자리는 어디로 갈지 아직 모른다. 정해지면 tell 이 한 번 알린다.
pub(super) fn open(app: &A, reply: i64) {
    app.of::<Talks>().route.open.lock().insert(reply);
}

/// 이 답 자리의 말이 어디로 갔는지 한 번만 알린다.
pub(super) fn tell(app: &A, reply: i64, to: &str, jobs: &[i64]) {
    if !app.of::<Talks>().route.open.lock().remove(&reply) {
        return;
    }
    let mut ev = json!({"reply_id": reply, "to": to});
    if !jobs.is_empty() {
        ev["jobs"] = json!(jobs);
    }
    if to == "talk" {
        ev["unsure"] = json!(false); // '일로 맡기기'는 답이 끝난 뒤 권한다(offer). 아직 그것을 모르는 앱이 아무 말에나 띄우지 않게
    }
    app.store.emit("route", ev);
    mark(&app.store, &format!("t{reply}"), "final", to);
}

/// 이 자리에는 더 적지 않는다. 뒤늦게 오는 답은 버리고, 기다리던 답은 시작하지 않는다.
pub(super) fn shut(app: &A, reply: i64) {
    app.of::<Talks>().route.moved.lock().insert(reply);
}

pub(super) fn moved(app: &A, reply: i64) -> bool {
    app.of::<Talks>().route.moved.lock().contains(&reply)
}

/// 답 자리에 글을 넣는다. 처음 넣기 직전에 갈 곳을 알리고, 사람이 옮긴 말이면 버린다.
pub(super) fn put(app: &A, reply: i64, text: &str, done: bool, failed: bool, extra: Option<Value>) {
    if moved(app, reply) {
        return;
    }
    if !text.is_empty() || done {
        let to = extra.as_ref().map(|e| &e["moved"]).filter(|m| m.is_object());
        let jobs: Vec<i64> = to.and_then(|m| m["jobs"].as_array()).into_iter().flatten().map(int).collect();
        tell(app, reply, to.map(|m| st(&m["to"])).unwrap_or("talk"), &jobs);
    }
    app.store.set_talk(reply, text, done, failed, extra);
}

/// /capture 의 답에 route 를 달고, 일로 간 말도 대화 기록에 남긴다. open: 대화 AI 가 아직 정할 것이 남았다.
pub(super) fn label(app: &A, line: &Line, out: &mut Value, auto: bool, by: &str, open: bool) {
    let s = &app.store;
    let jobs: Vec<Value> = out["parts"].as_array().cloned().unwrap_or_default();
    let reply = out["talk"]["reply_id"].as_i64();
    let to = match reply {
        Some(_) if !jobs.is_empty() => "mixed",
        Some(_) if open => "pending",
        Some(_) => "talk",
        None if !jobs.is_empty() => "task",
        None => "other",
    };
    let mut r = json!({"to": to, "by": by});
    if by == "you" {
        r["why"] = json!("예전에 이렇게 옮겼어요");
    }
    if let Some(id) = reply {
        r["reply_id"] = json!(id);
    }
    if auto && line.src != "schedule" {
        let ids = jobs.iter().map(|p| int(&p["id"]).to_string()).chain(reply.map(|r| format!("t{r}"))).take(12).collect::<Vec<_>>();
        log(s, json!({"at": now() as i64, "to": to, "by": by, "n": jobs.len(), "ids": ids}));
    }
    // 때가 되어 저절로 시작한 일은 내가 방금 한 말이 아니니 대화에 적지 않는다
    if !jobs.is_empty() && line.src != "schedule" {
        let me = reply.is_none().then(|| s.add_talk("me", &format!("{}{}", line.text.trim(), line.att), true, line.extra()));
        let trace = trace(s, &jobs, me);
        // 끝난 일에 이어 시킨 말은 바로 그 일의 스레드에서 보인다. 새 일의 말은 스레드가 정해질 때 붙는다
        let on = jobs.iter().find(|p| p["followup"] == true).and_then(|p| threads::of(s, "job", int(&p["id"])));
        let thread = line.here["thread"].as_i64().or(on);
        for (key, id) in [("me_id", me), ("trace_id", trace)] {
            if let Some(id) = id {
                r[key] = json!(id);
                if let Some(t) = thread {
                    threads::attach(s, "talk", id, t);
                }
            }
        }
        s.changed();
    }
    if let Some(t) = line.here["thread"].as_i64() {
        out["thread"] = json!(t);
    }
    out["route"] = r;
}

// ---------------------------------------------------------------- 흔적 줄
fn names(jobs: &[Value], n: usize) -> String {
    jobs.iter().take(n).map(|p| cut(st(&p["title"]), 30)).collect::<Vec<_>>().join(", ")
}

/// "일로 맡겼어요 · 제목" 글.
pub(super) fn handed(jobs: &[Value]) -> String {
    let more = if jobs.len() > 3 { format!(" 외 {}개", jobs.len() - 3) } else { String::new() };
    format!("일로 맡겼어요 · {}{more}", names(jobs, 3))
}

/// 일로 간 말을 대화 기록에 남긴다. 말이 통째로 일이 됐으면(me) 그 말의 답이 되어 일의 스레드에 함께 붙고,
/// 답은 따로 있고 일부만 일이 됐으면 "일로 맡겼어요 · 제목" 한 줄이 되어 끝나면 "끝났어요"로 바뀐다.
pub(super) fn trace(s: &Store, jobs: &[Value], me: Option<i64>) -> Option<i64> {
    if conf::get()["talk_trace"] == json!(false) {
        return None;
    }
    let list: Vec<Value> = jobs.iter().map(|p| json!({"id": p["id"], "title": p["title"]})).collect();
    let mut extra = json!({"trace": {"to": "task", "jobs": list}});
    let mut text = handed(jobs);
    if let Some(me) = me {
        text = if jobs.iter().any(|p| p["followup"] == true) { split::GO_ON } else { split::START }.into();
        extra["ack"] = json!({"text": text, "by": "default", "v": 1});
        extra["reply_to"] = json!(me);
    }
    let id = s.add_talk("hub", &text, true, extra);
    wait_for(s, jobs.iter().map(|p| int(&p["id"])), id);
    Some(id)
}

/// 이 일들이 끝나면 고칠 줄을 적어 둔다.
pub(super) fn wait_for(s: &Store, jobs: impl Iterator<Item = i64>, line: i64) {
    let _one = s.lock();
    let mut all = s.get(TRACES).as_object().cloned().unwrap_or_default();
    all.extend(jobs.map(|j| (j.to_string(), json!(line))));
    let from = all.len().saturating_sub(MOST_TRACES);
    s.set(TRACES, Value::Object(all.into_iter().skip(from).collect()));
}

/// 그 일을 맡겼다고 적은 대화 줄.
pub(super) fn line_of(s: &Store, job: i64) -> Option<i64> {
    s.get(TRACES)[job.to_string()].as_i64()
}

/// 이 줄이 기다리던 일이 다른 일에 합쳐졌다: 합쳐진 일이 끝나기를 기다린다.
pub(super) fn swap(s: &Store, line: i64, from: i64, to: &Row) {
    let _one = s.lock();
    let mut all = s.get(TRACES).as_object().cloned().unwrap_or_default();
    all.remove(&from.to_string());
    s.set(TRACES, Value::Object(all));
    let (Some(row), mut ex) = (s.one("SELECT text FROM talk WHERE id=?", [line]), s.talk_extra(line)) else { return };
    let key = if ex["trace"].is_object() { "trace" } else { "moved" };
    for j in ex[key]["jobs"].as_array_mut().into_iter().flatten().filter(|j| **j == from || j["id"] == from) {
        *j = json!({"id": to.i("id"), "title": to.s("title")});
    }
    s.set_talk_quiet(line, row.s("text"), true, false, Some(ex));
    wait_for(s, std::iter::once(to.i("id")), line);
}

/// 기다리던 일이 끝났으면 그 줄에 끝남을 적는다.
pub(super) fn settle(s: &Store) {
    let _one = s.lock();
    let mut all = s.get(TRACES).as_object().cloned().unwrap_or_default();
    if all.is_empty() {
        return;
    }
    let state = |k: &String| k.parse().ok().and_then(|id: i64| s.one("SELECT id,status,title FROM jobs WHERE id=?", [id]));
    let ended: Vec<(String, Option<Row>)> =
        all.keys().map(|k| (k.clone(), state(k))).filter(|(_, r)| r.as_ref().is_none_or(|r| ["done", "canceled", "failed"].contains(&r.s("status")))).collect();
    if ended.is_empty() {
        return;
    }
    for (k, row) in ended {
        let line = all.remove(&k).map(|v| int(&v)).unwrap_or(0);
        if let Some(r) = row {
            end_line(s, line, &r);
        }
    }
    s.set(TRACES, Value::Object(all));
    s.changed();
}

fn end_line(s: &Store, line: i64, job: &Row) {
    let Some(row) = s.one("SELECT text FROM talk WHERE id=?", [line]) else { return };
    let mut ex = s.talk_extra(line);
    let key = if ex["trace"].is_object() { "trace" } else { "moved" };
    let mut jobs: Vec<Value> = ex[key]["jobs"].as_array().into_iter().flatten().map(|j| if j.is_object() { j.clone() } else { json!({"id": j}) }).collect();
    for j in jobs.iter_mut().filter(|j| j["id"] == job.i("id")) {
        j["status"] = json!(job.s("status"));
        if !truthy(&j["title"]) {
            j["title"] = json!(job.s("title"));
        }
        if job.s("status") == "done" {
            j["done"] = json!(true);
        }
    }
    let done: Vec<Value> = jobs.iter().filter(|j| truthy(&j["done"])).cloned().collect();
    let left = jobs.iter().any(|j| !truthy(&j["status"]));
    let ack = truthy(&ex["ack"]);
    let text = if !left && !done.is_empty() && !ack { format!("끝났어요 · {}", names(&done, 3)) } else { row.s("text").to_string() };
    ex[key]["jobs"] = json!(jobs);
    s.set_talk_quiet(line, &text, true, false, Some(ex));
}

// ---------------------------------------------------------------- 기억과 맞힌 비율
fn words(t: &str) -> HashSet<String> {
    let clean: String = t.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { ' ' }).collect();
    clean.split_whitespace().filter(|w| w.chars().count() >= 2).map(String::from).collect()
}

/// 두 말이 같은 부탁으로 보이나(다듬은 제목이 같거나 낱말이 열에 여섯은 겹친다).
fn similar(a: &str, b: &str) -> bool {
    if rules::tidy(a) == rules::tidy(b) {
        return true;
    }
    let (a, b) = (words(a), words(b));
    a.len() >= 2 && b.len() >= 2 && a.intersection(&b).count() as f64 / a.union(&b).count() as f64 >= 0.6
}

/// 예전에 사람이 옮긴 말이면 그때 옮긴 쪽. exact 면 같은 말일 때만(비슷한 말은 대화 AI 가 보기로 읽는다).
pub(super) fn fixed(s: &Store, text: &str, exact: bool) -> Option<Mode> {
    let same = |f: &Value| if exact { rules::tidy(text) == rules::tidy(st(&f["text"])) } else { similar(text, st(&f["text"])) };
    s.get(FIXES).as_array()?.iter().rev().filter(|f| same(f)).find_map(|f| match st(&f["to"]) {
        "talk" => Some(Mode::Ask),
        "task" => Some(Mode::Task),
        _ => None,
    })
}

fn remember(s: &Store, text: &str, to: &str, was: &str) {
    let text = head(text.trim(), 300);
    if text.is_empty() {
        return;
    }
    let _one = s.lock();
    let mut all: Vec<Value> = s.get(FIXES).as_array().into_iter().flatten().filter(|f| !similar(&text, st(&f["text"]))).cloned().collect();
    all.push(json!({"text": text, "to": to, "at": now() as i64, "was": was}));
    s.set(FIXES, json!(all[all.len().saturating_sub(MOST_FIXES)..]));
}

/// 대화 AI 에게 줄 보기: 사용자가 예전에 옮긴 말들.
pub(super) fn context(s: &Store) -> String {
    let all = s.get(FIXES);
    let all: Vec<&Value> = all.as_array().into_iter().flatten().filter(|f| ["talk", "task"].contains(&st(&f["to"]))).collect();
    if all.is_empty() {
        return String::new();
    }
    let line = |f: &&Value| format!("- \"{}\" → {}", head(st(&f["text"]), 80), if f["to"] == "talk" { "바로 답하기" } else { "일로 넘김" });
    let lines: Vec<String> = all[all.len().saturating_sub(8)..].iter().map(line).collect();
    format!("[사용자가 예전에 직접 고친 나누기 - 비슷한 말은 이쪽을 따른다]\n{}", lines.join("\n"))
}

fn log(s: &Store, one: Value) {
    let _one = s.lock();
    let since = now() - LOG_DAYS * 86400.0;
    let mut all: Vec<Value> = s.get(LOG).as_array().into_iter().flatten().filter(|e| num(&e["at"]) > since).cloned().collect();
    all.push(one);
    s.set(LOG, json!(all[all.len().saturating_sub(MOST_LOG)..]));
}

/// 그 자리의 가장 최근 기록에 값을 단다(final: AI 가 정한 곳, fixed: 사람이 옮긴 곳).
fn mark(s: &Store, id: &str, key: &str, to: &str) {
    let _one = s.lock();
    let mut all = s.get(LOG).as_array().cloned().unwrap_or_default();
    if let Some(e) = all.iter_mut().rev().find(|e| e["ids"].as_array().is_some_and(|l| l.iter().any(|x| x == id))) {
        e[key] = json!(to);
        s.set(LOG, json!(all));
    }
}

fn week(s: &Store) -> Value {
    let since = now() - WEEK;
    let all = s.get(LOG);
    let all: Vec<&Value> = all.as_array().into_iter().flatten().filter(|e| num(&e["at"]) > since).collect();
    let n = all.len();
    let fixed = all.iter().filter(|e| truthy(&e["fixed"])).count();
    let by_ai = all.iter().filter(|e| e["to"] == "pending").count();
    let merged = s.n(
        "SELECT COUNT(DISTINCT entry_id) FROM jobs WHERE status='canceled' AND parent IS NULL AND created>? AND (error LIKE '%합쳐%' OR notes LIKE '%합쳐%')",
        [since],
    );
    let rate = (n > 0).then(|| (100.0 * (n - fixed) as f64 / n as f64).round() as i64);
    let line = match rate {
        None => "이번 주에 받은 말이 아직 없어요".to_string(),
        Some(r) if fixed > 0 => format!("이번 주 맞힌 비율 {r}% · 받은 말 {n}개 중 {fixed}개를 바꿨어요"),
        Some(_) => format!("이번 주 맞힌 비율 100% · 받은 말 {n}개, 바꾼 것 없음"),
    };
    json!({"n": n, "fixed": fixed, "rate": rate, "by_ai": by_ai, "merged": merged, "days": 7, "line": line})
}

pub(super) fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("route".into(), json!({"week": week(&app.store)}));
}

// ---------------------------------------------------------------- 옮기기
/// POST /reroute {job|talk: 번호, to: talk|task|keep|drop}. 옛 화면은 keep 을 mine 이라고 보낸다.
pub(super) fn reroute(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let to = match st(&d["to"]) {
        "mine" | "keep" => "keep",
        t @ ("talk" | "task" | "drop") => t,
        _ => return bad(400, "to 는 talk, task, keep, drop 가운데 하나예요."),
    };
    let id = |v: &Value| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()).ok_or(Bad::new(400, "번호가 맞지 않아요."));
    let out = if !d["job"].is_null() {
        from_job(app, id(&d["job"])?, to)?
    } else if !d["talk"].is_null() {
        from_talk(app, id(&d["talk"])?, to)?
    } else {
        return bad(400, "job 이나 talk 에 번호를 적어 주세요.");
    };
    // 같은 plop 을 보고 있는 다른 기기도 따라 움직이게
    let ev: Map<String, Value> = out.as_object().into_iter().flatten().filter(|(k, _)| *k != "ok").map(|(k, v)| (k.clone(), v.clone())).collect();
    app.store.emit("reroute", Value::Object(ev));
    app.store.changed();
    Ok(Reply::Json(out))
}

fn from_job(app: &A, id: i64, to: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let Some(j) = s.job(id) else { return bad(404, "그 일을 찾지 못했어요.") };
    if to == "task" {
        return Ok(json!({"ok": true, "job": id}));
    }
    if !["planning", "queued", "running", "failed"].contains(&j.s("status")) {
        return bad(409, "이미 끝난 일은 옮길 수 없어요.");
    }
    if !work::cancel(app, id) {
        return bad(409, "지금은 옮길 수 없어요.");
    }
    let raw = j.os("raw").unwrap_or(j.s("title")).trim().to_string();
    let line = retrace(s, &j, to);
    mark(s, &id.to_string(), "fixed", to);
    s.note_quiet(
        id,
        match to {
            "talk" => "대화로 바꿨어요.",
            "keep" => "확인할 것으로 옮겼어요.",
            _ => "취소했어요.",
        },
    );
    let mut out = json!({"ok": true});
    match to {
        "talk" => {
            out["talk"] = answer_instead(app, &raw, line);
            remember(s, &raw, "talk", "task");
        }
        "keep" => {
            let say = hand::keep(app, &raw);
            s.add_talk("hub", &say, true, json!({}));
            out["kept"] = json!({"to": "mine", "say": say});
        }
        _ => {}
    }
    Ok(out)
}

/// 일로 맡겼던 말에 대화로 답한다. 기록에 내 말이 이미 있으면 그 아래에 답만 단다.
fn answer_instead(app: &A, raw: &str, line: Option<i64>) -> Value {
    let s = &app.store;
    let before = line.and_then(|l| s.one("SELECT id,text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", [l]));
    let me = before.filter(|r| !raw.is_empty() && r.s("text").contains(&head(raw, 20))).map(|r| r.i("id"));
    let me = me.unwrap_or_else(|| s.add_talk("me", raw, true, json!({})));
    let id = s.add_talk("hub", "", false, json!({"reply_to": me}));
    reply::ask(app, Turn { me, reply: id, text: raw.into(), src: "hub".into(), forced: true, ..Default::default() });
    json!({"id": me, "reply_id": id})
}

/// 일로 맡겼다고 적은 줄을 "대화로 바꿨어요 · 제목"처럼 고친다. 끝나기를 더는 기다리지 않는다.
fn retrace(s: &Store, j: &Row, to: &str) -> Option<i64> {
    let _one = s.lock();
    let mut all = s.get(TRACES).as_object().cloned().unwrap_or_default();
    let line = int(&all.remove(&j.i("id").to_string())?);
    s.set(TRACES, Value::Object(all));
    let mut ex = s.talk_extra(line);
    let key = if ex["trace"].is_object() { "trace" } else { "moved" };
    for x in ex[key]["jobs"].as_array_mut().into_iter().flatten().filter(|x| x["id"] == j.i("id")) {
        x["status"] = json!("moved");
        x["to"] = json!(to);
    }
    let say = match to {
        "talk" => "대화로 바꿨어요",
        "keep" => "확인할 것으로 옮겼어요",
        _ => "취소했어요",
    };
    s.set_talk_quiet(line, &format!("{say} · {}", cut(j.s("title"), 30)), true, false, Some(ex));
    Some(line)
}

fn from_talk(app: &A, id: i64, to: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let Some(row) = s.one("SELECT id,role,text FROM talk WHERE id=?", [id]) else { return bad(404, "그 말을 찾지 못했어요.") };
    let near = |sql: &str| s.one(sql, [id]);
    let (me, reply) = if row.s("role") == "me" {
        (Some(row), near("SELECT id FROM talk WHERE id>? AND role='hub' ORDER BY id LIMIT 1").map(|r| r.i("id")))
    } else {
        (near("SELECT id,text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1"), Some(id))
    };
    let said = me.map(|m| said_whole(s, &m)).unwrap_or_default();
    if said.trim().is_empty() {
        return bad(409, "옮길 말을 찾지 못했어요.");
    }
    if to == "talk" {
        return Ok(json!({"ok": true}));
    }
    if let Some(r) = reply {
        let t = app.of::<Talks>();
        shut(app, r);
        if let Some(stop) = t.runs.lock().get(&r) {
            stop.now();
        }
        mark(s, &format!("t{r}"), "fixed", to);
    }
    let mut out = json!({"ok": true});
    match to {
        "task" => {
            let body = said.split(ATT_MARK).next().unwrap_or("").trim();
            let body = if body.is_empty() { said.trim() } else { body };
            let pieces = if super::sort::front(app, "hub", None) { vec![body.to_string()] } else { rules::split(body) };
            let here = reply.and_then(|r| threads::of(s, "talk", r)).map(|t| json!({"thread": t})).unwrap_or(json!({}));
            let from = tasks::From { text: said.clone(), src: "hub", want: None, here: &here, handed: false };
            let tasks::Added { entry, parts } = tasks::add(app, &from, &pieces[..pieces.len().min(8)]);
            let ids: Vec<i64> = parts.iter().map(|p| int(&p["id"])).collect();
            if let Some(r) = reply {
                shift(app, r, "일로 바꿨어요.", json!({"moved": {"to": "task", "jobs": ids}}), "task", &ids);
                wait_for(s, ids.iter().copied(), r);
            }
            plan::queue(app, entry, here);
            out["parts"] = json!(parts);
            remember(s, body, "task", "talk");
        }
        "keep" => {
            let say = hand::keep(app, said.split(ATT_MARK).next().unwrap_or("").trim());
            if let Some(r) = reply {
                shift(app, r, &say, json!({"moved": {"to": "mine"}}), "mine", &[]);
            }
            out["kept"] = json!({"to": "mine", "say": say});
        }
        _ => {
            if let Some(r) = reply {
                shift(app, r, "취소했어요.", json!({"moved": {"to": "drop"}}), "drop", &[]);
            }
        }
    }
    Ok(out)
}

/// 옮긴 말의 답 자리에 어디로 갔는지 적는다.
fn shift(app: &A, reply: i64, text: &str, extra: Value, to: &str, jobs: &[i64]) {
    tell(app, reply, to, jobs);
    app.store.set_talk(reply, text, true, false, Some(extra));
}

/// 내가 한 말 전체(저장소가 떼어 둔 첨부 글까지).
pub(super) fn said_whole(s: &Store, me: &Row) -> String {
    match s.talk_extra(me.i("id"))["_att_raw"].as_str() {
        Some(raw) => format!("{}{ATT_MARK}{raw}", me.s("text")),
        None => me.s("text").to_string(),
    }
}

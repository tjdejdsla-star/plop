//! 알림함(GET /inbox)과 상태에 싣는 요약(state.inbox): 내 차례, 새 결과, 소식(server/flow.py inbox).
use super::card::cards;
use super::flow::{phase, NEW_DAYS};
use super::notice;
use super::page::{marks, select, Page, ACTIVE};
use super::text::plain;
use crate::prelude::*;
use crate::turn::{card, close, missed};

/// 내 차례와 새 결과를 찾을 스레드의 범위(마지막으로 움직인 때)
const INBOX_DAYS: f64 = 14.0;
const DAY: f64 = 86400.0;
const NEWS_MAX: usize = 30;
/// 스레드가 내 차례·새 결과가 된 순간의 기록(대화 기록에 한 줄로 보인다)
const NEWS: &str = "flow_news";
const NEWS_KEEP: usize = 60;

fn when(at: f64) -> String {
    fmt("%Y-%m-%d %H:%M", at)
}

/// 상태에 실을 만큼만 읽은 알림함. 화면이 바뀔 때마다 부른다.
#[derive(Default)]
pub struct Brief {
    pub me: Vec<Value>,
    pub new: Vec<Value>,
    pub later: Vec<Value>,
    /// 하는 중(running) 가운데 사용자가 멈춰 둔 스레드
    pub paused: Vec<i64>,
    pub running: Vec<Value>,
    pub count: usize,
}

/// 알릴 것이 있을 만한 스레드만 고른다. 스레드가 많아도 여기서 몇 개로 준다.
fn candidates(s: &Store) -> Vec<Row> {
    let t = now();
    let live = ACTIVE.map(|a| format!("'{a}'")).join(",");
    let sql = format!(
        "SELECT i.thread FROM jobs j JOIN thread_items i ON i.kind='job' AND i.ref=j.id JOIN threads t ON t.id=i.thread AND t.archived_at IS NULL WHERE j.status IN ({live}) \
         UNION SELECT i.thread FROM asks a JOIN jobs j ON j.id=a.job_id JOIN thread_items i ON i.kind='job' AND (i.ref=j.id OR i.ref=j.parent) WHERE a.status='pending' \
         UNION SELECT i.thread FROM jobs j JOIN thread_items i ON i.kind='job' AND (i.ref=j.id OR i.ref=j.parent) WHERE j.id IN ({}) \
         UNION SELECT i.thread FROM mine m JOIN thread_items i ON i.kind='job' AND i.ref=m.job_id WHERE m.status='open' \
         UNION SELECT i.thread FROM jobs j JOIN thread_items i ON i.kind='job' AND i.ref=j.id WHERE j.status='failed' AND IFNULL(j.finished,j.created)>?1 \
         UNION SELECT i.thread FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id JOIN threads t ON t.id=i.thread \
               WHERE d.at>?2 AND (d.fresh=1 OR (t.seen_at IS NOT NULL AND d.at>t.seen_at)) \
         UNION SELECT i.thread FROM kv k JOIN thread_items i ON i.kind='job' AND i.ref=CAST(substr(k.k,8) AS INTEGER) WHERE k.k LIKE 'drafts:%' AND k.v LIKE '%\"open\"%' \
         UNION {} UNION {} UNION {} UNION {}",
        missed::jobs_sql(),
        crate::site::landed::THREADS,
        crate::signals::THREADS,
        crate::addons::THREADS,
        crate::extend::THREADS
    );
    let asked = crate::memo::threads_out(s).iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let sql = format!("SELECT * FROM threads WHERE state!='hidden' AND (id IN ({sql}) OR id IN ({asked})) ORDER BY updated DESC");
    s.q(&sql, (t - INBOX_DAYS * DAY, t - NEW_DAYS * DAY))
}

pub fn brief(s: &Store) -> Brief {
    let rows = candidates(s);
    let page = Page::read(s, &rows.iter().map(|t| t.i("id")).collect::<Vec<_>>());
    let mut out = Brief::default();
    for t in &rows {
        let p = phase(s, &page, t);
        let mut d = json!({
            "id": t.i("id"), "title": plain(t.s("title"), Some(40)), "project": t.os("project"), "phase": p.name,
            "sub": p.now, "need": p.need, "updated": t.v("updated"),
        });
        match p.name {
            "me" if t.f("later_until") > now() => {
                d["later"] = t.v("later_until").clone();
                out.later.push(d);
            }
            "me" => out.me.push(d),
            "new" => {
                d["result_job"] = json!(p.result_job);
                out.new.push(d);
            }
            "run" if !t.b("archived_at") => {
                d["title"] = json!(t.s("title"));
                d["now"] = d["sub"].clone();
                d["steps"] = p.steps.iter().filter(|x| truthy(&x["job"]) && (x["s"] == "r" || x["s"] == "w")).cloned().collect();
                if p.shown() == "paused" {
                    out.paused.push(t.i("id"));
                }
                out.running.push(d);
            }
            _ => {}
        }
    }
    out.count = count(&out.me, &loose_turns(s, &out.me, &s.msg_list(400, None)));
    out
}

/// 내 차례 숫자 하나: 카드 수. 내 차례 스레드의 카드 + 그 밖에서 답을 기다리는 글과 확인.
fn count(me: &[Value], loose: &[Value]) -> usize {
    me.len() + loose.iter().filter(|x| x["kind"] == "msg" || x["kind"] == "ask").count()
}

/// 스레드의 카드로 보이지 않는 내 차례: 답을 기다리는 글, 스레드 없는 확인, 한 스레드가 여럿을 물을 때 둘째부터.
fn loose_turns(s: &Store, me: &[Value], msgs: &[Value]) -> Vec<Value> {
    let view = notice::view();
    let mut out: Vec<Value> = msgs
        .iter()
        .filter(|m| notice::place(m, view) == "me")
        .map(|m| {
            let agent = st(&m["agent"]);
            let options = if truthy(&m["options"]) { m["options"].clone() } else { json!([]) };
            json!({
                "kind": "msg", "id": m["id"], "agent": agent, "who": s.agent_label(agent), "text": plain(st(&m["text"]), Some(160)), "day": m["day"], "at": m["at"],
                "options": options, "key": notice::key(agent, st(&m["text"]), st(&m["day"])), "close": close::msg_call(&m["id"]),
            })
        })
        .collect();
    let asks = s.q(
        "SELECT a.*, COALESCE(i.thread, p.thread) AS thread FROM asks a LEFT JOIN jobs j ON j.id=a.job_id \
         LEFT JOIN thread_items i ON i.kind='job' AND i.ref=j.id LEFT JOIN thread_items p ON p.kind='job' AND p.ref=j.parent \
         WHERE a.status='pending' AND (a.expires IS NULL OR a.expires>?) ORDER BY a.id",
        [now()],
    );
    for a in &asks {
        let card = card::of(s, a);
        let (thread, own) = (a.oi("thread"), st(&card["ref"]).to_string());
        let holder = me.iter().find(|t| t["id"] == *a.v("thread"));
        if holder.is_some_and(|t| t["need"]["ref"] == own) {
            continue;
        }
        let key = thread.filter(|_| holder.is_none()).map_or(own, |t| format!("t:{t}"));
        let title = plain(a.s("title"), Some(80));
        out.push(json!({"kind": "ask", "id": a.i("id"), "title": title, "thread": thread, "at": when(a.f("created")), "key": key, "card": card}));
    }
    out
}

/// GET /inbox
fn r_inbox(app: &A, _: &Rq) -> Res {
    let s = &app.store;
    let rows = s.q("SELECT * FROM threads WHERE state!='hidden' AND updated>? ORDER BY updated DESC LIMIT 120", [now() - INBOX_DAYS * DAY]);
    let (mut me, mut new, mut later, mut running) = (vec![], vec![], vec![], vec![]);
    for d in cards(s, &rows) {
        match st(&d["phase"]) {
            "me" if truthy(&d["later"]) => later.push(d),
            "me" => me.push(d),
            "new" => new.push(d),
            // 붙여 둔 다른 컴퓨터가 여기서 하는 중인 일을 이것으로 안다
            "run" if !truthy(&d["archived"]) => running.push(json!({"id": d["id"], "title": d["title"], "sub": d["sub"]})),
            _ => {}
        }
    }
    let msgs = s.msg_list(400, None);
    let loose = loose_turns(s, &me, &msgs);
    runs(s, &mut new);
    let mut out = json!({"count": count(&me, &loose), "new_count": new.len(), "me": me, "new": new, "running": running});
    if !later.is_empty() {
        out["later"] = json!(later);
    }
    out["news"] = json!(news(s, msgs));
    out["me_more"] = json!(loose);
    out["new_loose"] = json!(loose_results(s));
    Ok(out.into())
}

/// 소식: 할 일 없는 경고. 숫자에 들어가지 않는다.
fn news(s: &Store, msgs: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = notice::fold(msgs)
        .into_iter()
        .filter(|m| m["place"] == "news")
        .map(|m| {
            let agent = st(&m["agent"]);
            let mut d = json!({
                "kind": "msg", "id": m["id"], "agent": agent, "who": s.agent_label(agent), "text": plain(st(&m["text"]), Some(160)), "day": m["day"], "at": m["at"],
                "waiting": false, "unread": m["unread"] == true, "key": m["key"], "n": m["n"],
            });
            if truthy(&m["kids"]) {
                d["kids"] = m["kids"].clone();
            }
            d
        })
        .collect();
    out.sort_by_key(|m| std::cmp::Reverse((st(&m["day"]).to_string(), st(&m["at"]).to_string())));
    out.truncate(NEWS_MAX);
    out
}

fn result_line(r: &Row) -> Value {
    json!({"job": r.i("job_id"), "title": plain(r.s("title"), Some(60)), "at": when(r.f("at"))})
}

/// 새 결과 스레드마다 이레 안의 결과 수(n)와 앞선 결과(prev).
fn runs(s: &Store, new: &mut [Value]) {
    let ids: Vec<i64> = new.iter().map(|d| int(&d["id"])).collect();
    let since = now() - NEW_DAYS * DAY;
    let sql = format!("SELECT i.thread, d.job_id, d.title, d.at FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id WHERE d.at>{since} AND i.thread IN ({{ids}}) ORDER BY d.at DESC");
    let rows = select(s, &sql, &ids);
    for d in new {
        let own: Vec<&Row> = rows.iter().filter(|r| d["id"] == *r.v("thread")).collect();
        d["key"] = json!(format!("t:{}", int(&d["id"])));
        d["n"] = json!(own.len().clamp(1, 31));
        if own.len() > 1 {
            d["prev"] = own.iter().skip(1).take(30).map(|r| result_line(r)).collect();
        }
    }
}

/// 스레드 없는 결과: 같은 제목 꼴끼리 한 줄. 아직 안 열어 봤거나 오늘 것만.
fn loose_results(s: &Store) -> Vec<Value> {
    let rows = s.q(
        "SELECT d.job_id, d.title, d.at, d.fresh FROM done d LEFT JOIN jobs j ON j.id=d.job_id WHERE d.at>?1 AND d.job_id IS NOT NULL \
         AND d.job_id NOT IN (SELECT ref FROM thread_items WHERE kind='job') AND IFNULL(j.parent,0) NOT IN (SELECT ref FROM thread_items WHERE kind='job') \
         AND (d.fresh=1 OR d.at>=?2) ORDER BY d.at DESC LIMIT 300",
        (now() - NEW_DAYS * DAY, midnight(now())),
    );
    let mut out: Vec<Value> = vec![];
    for r in &rows {
        let key = notice::key("done", r.s("title"), &day(r.f("at")));
        if let Some(d) = out.iter_mut().find(|d| d["key"] == key) {
            d["n"] = json!(int(&d["n"]) + 1);
            match d["prev"].as_array_mut() {
                Some(prev) => prev.push(result_line(r)),
                None => d["prev"] = json!([result_line(r)]),
            }
            continue;
        }
        let mut d = result_line(r);
        d["key"] = json!(key);
        d["unread"] = json!(r.b("fresh"));
        d["n"] = json!(1);
        out.push(d);
    }
    out.truncate(NEWS_MAX);
    out
}

/// 새 결과 가운데 알림을 아직 안 본 일(앱 아이콘 배지).
fn badge(s: &Store, new: &[Value]) -> Vec<i64> {
    let ids: Vec<i64> = new.iter().map(|t| int(&t["result_job"])).filter(|i| *i > 0).collect();
    if ids.is_empty() {
        return vec![];
    }
    let seen = s.get("notif_seen");
    let unread = |k: &str| seen["unread"].as_array().is_some_and(|u| u.iter().any(|x| x == k));
    let sql = format!("SELECT job_id, MAX(at) AS at FROM done WHERE job_id IN ({}) GROUP BY job_id", marks(ids.len()));
    let at: std::collections::HashMap<i64, f64> = s.q(&sql, rusqlite::params_from_iter(&ids)).iter().map(|r| (r.i("job_id"), r.f("at"))).collect();
    let shown = |id: &i64| {
        let key = format!("done:{id}");
        let stamp = at.get(id).map(|t| fmt("%Y-%m-%d %H:%M:%S", *t)).unwrap_or_default();
        unread(&key) || stamp.is_empty() || stamp.as_str() > st(&seen["at"]).max(st(&seen["opened"][&key]))
    };
    ids.into_iter().filter(shown).collect()
}

/// 상태에 제 칸을 더한다.
pub fn state(app: &A, out: &mut Map<String, Value>) {
    let s = &app.store;
    let b = brief(s);
    out.insert(
        "inbox".into(),
        json!({"count": b.count, "new": b.new.len(), "new_count": b.new.len(), "pending": b.me, "running": b.running, "result_jobs": badge(s, &b.new)}),
    );
    for m in out.get_mut("mine").and_then(Value::as_array_mut).into_iter().flatten() {
        m["kind"] = json!("check"); // 할 일 목록은 없앴다. 남은 것은 모두 확인 부탁이다
    }
    if let Some(msgs) = out.get_mut("msgs").filter(|m| m.is_array()) {
        *msgs = json!(notice::fold(s.msg_list(400, None)).into_iter().rev().take(60).rev().collect::<Vec<_>>());
    }
    if let Some(talk) = out.get_mut("talk").and_then(Value::as_array_mut) {
        weave(s, talk);
    }
}

/// 대화 기록에 소식 한 줄씩을 시간 자리에 끼운다: 스레드가 내 차례·새 결과가 된 순간과 할 일 없는 경고.
fn weave(s: &Store, talk: &mut Vec<Value>) {
    let key = |d: &Value| format!("{} {}", st(&d["day"]), st(&d["at"]));
    let from = talk.first().map(key).unwrap_or_default();
    let lines = thread_lines(s, talk);
    for d in talk.iter_mut() {
        if let Some(l) = lines.get(&int(&d["line"]["id"])) {
            for k in ["step_i", "step_n", "step_t"] {
                if !l[k].is_null() {
                    d["line"][k] = l[k].clone();
                }
            }
        }
    }
    let news = s.get(NEWS);
    let mut add: Vec<Value> = news.as_array().into_iter().flatten().filter_map(|x| news_line(x, &lines)).collect();
    add.extend(alerts(s));
    add.retain(|d| key(d) >= from);
    add.sort_by_key(key);
    for d in add {
        let at = talk.iter().position(|t| key(t) > key(&d)).unwrap_or(talk.len());
        talk.insert(at, d);
    }
}

fn news_line(x: &Value, lines: &std::collections::HashMap<i64, Value>) -> Option<Value> {
    let (thread, at) = (int(&x["thread"]), num(&x["at"]));
    let line = lines.get(&thread)?;
    Some(json!({
        "id": -((at as i64) * 1000 + thread % 1000), "role": "plop", "kind": "news", "text": st(&x["text"]), "at": hm(at), "day": day(at), "done": true,
        "line": line, "thread": {"id": thread, "title": line["title"], "project": line["project"]},
    }))
}

fn alerts(s: &Store) -> Vec<Value> {
    let rows = notice::fold(s.msg_list(400, None));
    let mut out: Vec<Value> = rows
        .iter()
        .filter(|m| m["place"] == "news" && m["kind"] == "alert")
        .map(|m| {
            let first = plain(st(&m["text"]).lines().next().unwrap_or(""), Some(120));
            let agent = st(&m["agent"]);
            json!({
                "id": -int(&m["id"]), "role": "plop", "kind": "news", "done": true, "msg": m["id"], "agent": agent,
                "text": format!("{} · {first}", s.agent_label(agent)), "day": m["day"], "at": m["at"],
            })
        })
        .collect();
    let from = out.len().saturating_sub(20);
    out.split_off(from)
}

/// 말풍선에 붙은 스레드와 소식 줄의 스레드: 이름, 상태, 몇 걸음째인지.
fn thread_lines(s: &Store, talk: &[Value]) -> std::collections::HashMap<i64, Value> {
    let news = s.get(NEWS);
    let ids = talk.iter().map(|d| int(&d["line"]["id"])).chain(news.as_array().into_iter().flatten().map(|x| int(&x["thread"])));
    let mut ids: Vec<i64> = ids.filter(|i| *i > 0).collect();
    ids.sort_unstable();
    ids.dedup();
    let page = Page::read(s, &ids);
    let rows = select(s, "SELECT * FROM threads WHERE state!='hidden' AND id IN ({ids})", &ids);
    rows.iter()
        .map(|t| {
            let p = phase(s, &page, t);
            // 멈춰 둔 일과 대기 중인 일을 대화 기록에서도 목록과 같은 상태로 보인다.
            let mut line = json!({"id": t.i("id"), "project": t.os("project"), "title": t.s("title"), "phase": p.shown(), "now": p.now});
            if let Some(last) = page.jobs(t.i("id")).last() {
                let status = last.s("status");
                if matches!(status, "failed" | "canceled") && p.name == "done" || status == "queued" && p.shown() == "run" {
                    line["status"] = json!(status);
                }
            }
            if !p.result.is_empty() {
                line["result"] = json!(p.result);
            }
            if let (Some(l), Value::Object(pos)) = (line.as_object_mut(), position(&p.steps)) {
                l.extend(pos);
            }
            (t.i("id"), line)
        })
        .collect()
}

/// 걸음 목록에서 지금 몇 번째인지. 접힌 "n단계 끝남"도 센다.
fn position(steps: &[Value]) -> Value {
    let folded = |x: &Value| (x["job"].is_null() && x["s"] == "d").then(|| st(&x["t"]).strip_suffix("단계 끝남")?.parse::<i64>().ok()).flatten();
    let mut n = 0;
    let mut items = vec![];
    for x in steps {
        match folded(x) {
            Some(k) => n += k,
            None => {
                n += 1;
                items.push((n, x));
            }
        }
    }
    let on = |want: &[&str]| items.iter().find(|(_, x)| want.contains(&st(&x["s"])));
    match on(&["r", "m"]).or_else(|| on(&["w"])).or(items.last()) {
        Some((i, x)) => json!({"step_i": i, "step_n": n, "step_t": x["t"]}),
        None => Value::Null,
    }
}

/// 스레드가 내 차례나 새 결과가 되었으면 대화 기록에 남길 한 줄을 적는다. 같은 순간은 한 번만.
pub fn add_news(s: &Store, thread: i64) -> Option<String> {
    let t = super::card::row(s, thread)?;
    let p = phase(s, &Page::read(s, &[thread]), &t);
    let text = match p.name {
        "me" => st(&p.need["sub"]).to_string(),
        "new" if p.result.is_empty() => "끝났어요".into(),
        "new" => p.result,
        _ => return None,
    };
    let text = plain(&text, Some(80));
    let _g = s.lock();
    let mut list = s.get(NEWS).as_array().cloned().unwrap_or_default();
    let last = list.iter().rev().take(10).find(|x| x["thread"] == thread);
    if last.is_some_and(|x| x["text"] == text && x["phase"] == p.name) {
        return None;
    }
    list.push(json!({"thread": thread, "text": text, "at": now(), "phase": p.name}));
    let from = list.len().saturating_sub(NEWS_KEEP);
    s.set(NEWS, list.split_off(from));
    Some(text)
}

pub fn routes(r: &mut Router) {
    r.get("/inbox", r_inbox);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn thread_with(s: &Store, status: &str) -> (i64, i64) {
        let t = super::super::open(s, None, "여행 계획");
        let j =
            s.ins("INSERT INTO jobs(title,status,created,finished,summary,plan,notes) VALUES('일정 짜기',?,?,?,'다 짰어요','[]','[]')", (status, now(), now()));
        super::super::attach(s, "job", j, t);
        (t, j)
    }

    #[test]
    fn a_stopped_job_waits_for_me_and_a_fresh_result_is_new() {
        let s = memory_store();
        thread_with(&s, "failed");
        let (_, j) = thread_with(&s, "done");
        s.x("INSERT INTO done(job_id,title,at,fresh) VALUES(?,'일정 짜기',?,1)", (j, now()));
        let b = brief(&s);
        assert_eq!((b.me.len(), b.new.len(), b.count), (1, 1, 1));
        assert_eq!(b.me[0]["need"]["kind"], "stuck");
        assert_eq!(b.new[0]["result_job"], j);
    }

    #[test]
    fn a_snoozed_thread_is_not_my_turn_yet() {
        let s = memory_store();
        let (t, _) = thread_with(&s, "failed");
        s.x("UPDATE threads SET later_until=? WHERE id=?", (now() + 60.0, t));
        let b = brief(&s);
        assert_eq!((b.me.len(), b.later.len()), (0, 1));
    }

    #[test]
    fn the_same_moment_is_told_once() {
        let s = memory_store();
        let (t, _) = thread_with(&s, "failed");
        assert!(add_news(&s, t).is_some());
        assert!(add_news(&s, t).is_none());
    }

    #[test]
    fn folded_steps_count_too() {
        let steps = [json!({"t": "3단계 끝남", "s": "d"}), json!({"t": "쓰기", "s": "d", "job": 1}), json!({"t": "검토", "s": "r", "job": 2})];
        assert_eq!(position(&steps), json!({"step_i": 5, "step_n": 5, "step_t": "검토"}));
    }
}

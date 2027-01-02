//! 스레드 카드 한 장과 목록(server/dispatch.py _thread_card, r_list). 서랍, 프로젝트 카드, 알림함이 같은 카드를 쓴다.
use super::flow;
use super::page::Page;
use super::text::plain;
use super::{text, who};
use crate::models;
use crate::prelude::*;

/// 여러 장을 한 번에. 받은 차례 그대로 준다.
pub fn cards(s: &Store, rows: &[Row]) -> Vec<Value> {
    let page = Page::read(s, &rows.iter().map(|t| t.i("id")).collect::<Vec<_>>());
    rows.iter().map(|t| card(s, &page, t)).collect()
}

pub fn card(s: &Store, page: &Page, t: &Row) -> Value {
    let id = t.i("id");
    let state = flow::state(page, id);
    let mut d = json!({"id": id, "title": t.s("title"), "project": t.os("project"), "state": state, "updated": t.v("updated")});
    if t.b("pinned") {
        d["pinned"] = json!(true);
    }
    if t.b("archived_at") {
        d["archived"] = json!(true);
    }
    if t.b("memo") {
        d["memo"] = t.v("memo").clone();
    }
    if t.f("later_until") > now() {
        d["later"] = t.v("later_until").clone();
    }
    let (line, ai) = flow::now_line(page, id);
    d["now"] = json!(line);
    if let Some(ai) = ai {
        d["now_ai"] = json!(ai);
    }
    if t.b("cand") {
        d["cand"] = t.v("cand").clone();
    }
    d["ai"] = json!(dots(page.raw(id)));
    if let Some(last) = last_line(page, id) {
        d["last"] = json!(last);
    }
    let p = flow::phase(s, page, t);
    d["phase"] = json!(p.shown());
    d["need"] = p.need.clone();
    d["steps"] = json!(p.steps);
    // 줄 밑의 한 줄: 내 차례면 부탁, 하는 중이면 지금 하는 것, 끝났으면 결과
    d["sub"] = match p.name {
        "done" => json!(p.result),
        "me" => p.need["sub"].clone(),
        _ => json!(p.now),
    };
    if let Some(e) = page.latest(id).filter(|_| p.name == "run").and_then(first) {
        d["early"] = e;
    }
    d["title_by"] = json!(t.os("title_by").unwrap_or("auto"));
    if let Some(e) = flow::end(s, page, t, &p) {
        d["end"] = e;
    }
    let title = plain(t.s("title"), Some(40));
    if !title.is_empty() {
        d["title"] = json!(title);
    }
    d
}

/// 확인이 남았어도 먼저 나온 결과.
fn first(j: &Row) -> Option<Value> {
    let (state, _) = super::finish::early(j)?;
    let head = plain(flow::j_head(j, &text::report(j)), Some(90));
    Some(json!({"state": state, "job": j.i("id"), "result": head}))
}

/// 최근 일 넷을 맡은 AI 갈래(최근 것 먼저).
fn dots(jobs: &[Row]) -> Vec<&'static str> {
    let mut out = vec![];
    for j in jobs.iter().rev().take(4) {
        let ai = models::family(j.s("engine"), j.s("model"));
        if ai != "tool" && !out.contains(&ai) {
            out.push(ai);
        }
    }
    out
}

/// 가장 늦게 움직인 것 한 줄.
fn last_line(page: &Page, thread: i64) -> Option<String> {
    let last = page.last.get(&thread)?;
    if last.s("kind") != "job" {
        return Some(head(&one_line(last.s("text")), 80));
    }
    let j = page.by_id(thread, last.i("ref"));
    Some(head(j.map_or("", |j| j.os("summary").unwrap_or(j.s("title"))), 80))
}

pub fn row(s: &Store, id: i64) -> Option<Row> {
    s.one("SELECT * FROM threads WHERE id=?", [id])
}

/// 없는 스레드를 가리켰을 때.
pub fn must(s: &Store, id: i64) -> Result<Row, Bad> {
    row(s, id).ok_or_else(|| Bad::new(404, "그런 스레드가 없어요."))
}

/// GET /threads?project=이름|-&limit=&archived=1 · ?after_id=N 은 번호순으로 이어 읽고, ?job=N 은 그 일이 든 스레드 하나.
fn r_list(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    if let Some(job) = rq.q("job") {
        let Ok(job) = job.parse::<i64>() else { return bad(400, "일 번호가 이상해요.") };
        let rows: Vec<Row> = super::of(s, "job", job).and_then(|t| row(s, t)).into_iter().collect();
        return Ok(json!({"job": job, "threads": cards(s, &rows)}).into());
    }
    let limit = rq.q_int("limit", 30, 1, 300);
    let kept = if rq.q("archived") == Some("1") { "IS NOT NULL" } else { "IS NULL" };
    // 전체를 이어 읽을 때는 도중에 다른 대화가 갱신되더라도 바뀌지 않는 번호 순서로 준다.
    let order = if let Some(n) = rq.q("after_id") {
        let Some(id) = n.parse::<i64>().ok().filter(|id| *id >= 0) else { return bad(400, "줄 번호가 이상해요.") };
        format!("AND id>{id} ORDER BY id")
    } else {
        "ORDER BY IFNULL(pinned,0) DESC, updated DESC".into()
    };
    let rest = format!("state!='hidden' AND archived_at {kept} {order} LIMIT ?");
    let rows = match rq.q("project").filter(|p| !p.is_empty()) {
        Some("-") => s.q(&format!("SELECT * FROM threads WHERE project IS NULL AND {rest}"), [limit]),
        Some(p) => s.q(&format!("SELECT * FROM threads WHERE project=? AND {rest}"), (p, limit)),
        None => s.q(&format!("SELECT * FROM threads WHERE {rest}"), [limit]),
    };
    let mut all = cards(s, &rows);
    crate::gitpr::tag(app, &mut all);
    Ok(json!({"threads": all}).into())
}

fn r_archived(app: &A, _: &Rq) -> Res {
    let rows = app.store.q("SELECT * FROM threads WHERE archived_at IS NOT NULL AND state!='hidden' ORDER BY archived_at DESC LIMIT 100", []);
    Ok(json!({"threads": cards(&app.store, &rows)}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/threads", r_list);
    r.get("/threads/archived", r_archived);
}

/// 아래 글의 머리말. 이 글을 다른 자리에 쓸 때는 바꿔 단다.
pub const HERE: &str = "[지금 대화 중인 줄(결과 화면)]";

/// 대화 AI 에게 줄 이 스레드의 앞선 흐름. exclude 는 지금 답하고 있는 말들의 번호.
pub fn context(s: &Store, thread: i64, exclude: &[i64]) -> String {
    let Some(t) = row(s, thread).filter(|t| t.s("state") != "hidden") else { return String::new() };
    let title = t.os("title").map(String::from).unwrap_or_else(|| format!("줄 #{thread}"));
    let mut lines = vec!["".into(), "".into(), HERE.to_string(), format!("- 제목: {title}")];
    if t.b("project") {
        lines.push(format!("- 프로젝트: {}", t.s("project")));
    }
    if t.b("memo") {
        lines.push(format!("- 사용자가 이 줄에 적어 둔 메모: {}", t.s("memo")));
    }
    let recent: Vec<String> = super::view::items(s, &Page::detail(s, thread), thread).iter().filter_map(|it| context_line(it, exclude)).collect();
    if !recent.is_empty() {
        lines.push("- 이 줄의 앞선 흐름:".into());
        lines.extend_from_slice(&recent[recent.len().saturating_sub(8)..]);
    }
    lines.join("\n")
}

fn context_line(it: &Value, exclude: &[i64]) -> Option<String> {
    let id = int(&it["id"]);
    if it["kind"] == "talk" && it["relay"] != true && !exclude.contains(&id) {
        let t = one_line(st(&it["text"]));
        let who = if it["who"] == "me" { "사용자" } else { "plop" };
        return (!t.is_empty()).then(|| format!("  {who}: {}", head(&t, 260)));
    }
    if it["kind"] != "job" {
        return None;
    }
    let state = match st(&it["status"]) {
        "done" => "끝남",
        "running" => "하는 중",
        "planning" => "나누는 중",
        "queued" => "기다림",
        "failed" => "멈춤",
        "canceled" => "그만둠",
        other => other,
    };
    let sum = head(&one_line(st(&it["summary"])), 200);
    let sum = if sum.is_empty() { sum } else { format!(" — {sum}") };
    Some(format!("  [일 #{id} · {state}] {}{sum}", st(&it["title"])))
}

/// 걸음과 카드가 같은 이름을 쓰게 다시 내보낸다.
pub use who::meta;

#[test]
fn reading_all_threads_never_skips_one_when_an_old_thread_changes() {
    let p = crate::testing::Plop::new();
    let open = |name| super::open(p.store(), None, name);
    let (first, second, third) = (open("하나"), open("둘"), open("셋"));
    let list = |after| {
        let path = format!("/threads?limit=2&after_id={after}");
        let answer = p.call("GET", &path, Value::Null).unwrap();
        answer["threads"].as_array().unwrap().iter().map(|t| int(&t["id"])).collect::<Vec<_>>()
    };
    assert_eq!(list(0), [first, second]);
    p.store().x("UPDATE threads SET updated=?, pinned=1 WHERE id=?", (now(), first));
    assert_eq!(list(second), [third]);
    assert!(list(third).is_empty());
    assert_eq!(p.call("GET", "/threads?after_id=-1", Value::Null), Err(400));
    assert_eq!(p.call("GET", "/threads?limit=1", Value::Null).unwrap()["threads"][0]["id"], first);
}

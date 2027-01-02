//! 대화방(GET /project/P/room?cards=1)이 말로 전하는 것(server/onecard.py 의 told, room.py 의 _earlier·_picked·_answers):
//! 결과 카드, 이어 시키기 전의 결과, 고른 시안, 여기서 스레드에 답장한 말.
use super::finish::{once, Desk};
use super::page::{kv_many, select, Page};
use super::process::{files, fit, head_of, missed_of, HEAD_MAX};
use super::results::{points, SNAP};
use super::room::{born, talks, title};
use super::rounds::{History, Round};
use super::text::{bubble, key, report};
use super::{saying, show, view};
use crate::prelude::*;
use crate::result::dress as bubbles;
use crate::{choice, drafts};
use std::collections::HashMap;

/// 끝난 일 하나: 결론, 핵심, 남은 것, 결과물. 과정과 단추는 스레드에서 본다. 끝내지 못했으면 까닭과 '다시 하기'.
pub fn card(app: &A, job: i64) -> Option<Value> {
    let s = &app.store;
    let j = s.job(job)?;
    if j.s("status") == "failed" {
        let page = Page::of_job(s, job);
        let mut all = Desk { app, page: &page, need: "" }.failed(&j, &Value::Null);
        all.as_object_mut()?.retain(|k, _| ["job", "head", "next", "failed"].contains(&k.as_str()));
        return Some(all);
    }
    if j.s("status") != "done" {
        return None;
    }
    let (rep, summary) = (report(&j), j.s("summary"));
    let mut list = crate::result::show::list(s, &j, &rep);
    let shown = show::for_card(&list);
    let mut out = Map::from_iter([
        ("job".to_string(), json!(job)),
        ("head".into(), json!(fit(&head_of(&rep, summary), HEAD_MAX))),
        ("points".into(), json!(points(&rep, st(&rep["head"])))),
        ("missed".into(), json!(missed_of(&rep, summary))),
        ("files".into(), json!(files(job, j.s("path"), &shown))),
        ("show".into(), json!(shown)),
    ]);
    once(&mut out, j.s("title"));
    out.entry("head").or_insert_with(|| json!("끝났어요."));
    drafts::attach(s, &j, &mut out, &mut list);
    saying::tell(&j, &mut out, &list, &rep);
    out.retain(|_, v| truthy(v));
    Some(Value::Object(out))
}

fn row(k: &str, at: f64, j: &Row) -> Value {
    json!({"k": k, "at": at, "job": j.i("id"), "line": j.v("line"), "title": title(j)})
}

/// 사용자가 더 시켜 다시 하기 전의 결과. 같은 일을 이어서 해도 앞에 전한 소식은 그 자리에 남는다.
pub fn earlier(s: &Store, jobs: &[&Row]) -> Vec<Value> {
    let h = History::read(s, jobs);
    let again: Vec<(&Row, Vec<Round>)> = jobs.iter().filter(|j| h.kept(j.i("id"))).map(|j| (*j, h.rounds(j))).collect();
    let mut out = vec![];
    for (j, rounds) in &again {
        for (r, later) in rounds.iter().zip(&rounds[1..]) {
            let Some(end) = r.end.filter(|end| later.mine || spoke(s, j.i("line"), *end, later.start)) else { continue };
            out.extend(before(s, &h, j, r, end)); // plop 이 스스로 이어 한 차례는 앞 결과를 덮는다
        }
    }
    out
}

/// 그 사이에 스레드에서 사람이 한 말이 있나.
fn spoke(s: &Store, thread: i64, from: f64, to: f64) -> bool {
    let sql = "SELECT 1 FROM talk k JOIN thread_items i ON i.kind='talk' AND i.ref=k.id WHERE i.thread=? AND k.role='me' AND k.at BETWEEN ? AND ? LIMIT 1";
    s.one(sql, (thread, from, to + 5.0)).is_some()
}

fn before(s: &Store, h: &History, j: &Row, r: &Round, end: f64) -> Option<Value> {
    let id = j.i("id");
    let done = h.done.get(&id).into_iter().flatten().find(|d| d.f("at") == end);
    let mut snap = done.map(|d| s.get(&format!("{SNAP}{}", d.i("id")))).unwrap_or_default();
    if let Some(row) = done {
        super::stale::prepare(s, row, &mut snap);
    }
    let head = Some(st(&snap["head"])).filter(|h| !h.is_empty()).unwrap_or_else(|| r.sum.split(" · ").next().unwrap_or(""));
    let head = cut(&one_line(head), 200);
    if head.is_empty() {
        return None;
    }
    let mut card = json!({"job": id, "round": r.i, "head": head, "points": points(&snap, &head), "show": show::for_card(snap["show"].as_array().map_or(&[], Vec::as_slice))});
    card["drafts"] = snap["drafts"].clone();
    card["files"] = snap["files"].clone();
    drafts::pin(&mut card);
    card.as_object_mut()?.retain(|_, v| truthy(v));
    let mut it = row("done", end, j);
    (it["text"], it["ok"], it["path"], it["round"], it["card"]) = (json!(head), json!(true), json!(""), json!(r.i), card);
    Some(it)
}

/// 고른 시안도 물음과 답으로 남긴다. 다시 돌아도 무엇을 골랐는지 대화에 보인다.
pub fn picked(s: &Store, jobs: &[&Row]) -> Vec<Value> {
    let keys: Vec<String> = jobs.iter().map(|j| format!("drafts:{}", j.i("id"))).collect();
    let recs = kv_many(s, &keys);
    let one = |j: &&Row| {
        let data = recs.get(&format!("drafts:{}", j.i("id")))?;
        let drafts::Chosen { name, at, what } = drafts::chosen(data)?;
        let mut it = row("ask", at, j);
        (it["id"], it["kind"], it["what"]) = (json!(0), json!(drafts::PICK_TITLE), json!(what));
        (it["state"], it["note"], it["pick"]) = (json!("answered"), json!(""), json!(name));
        it["chose"] = json!(true);
        if let Some(card) = drafts::choice_card(j.i("id"), data) {
            it["draft_choice"] = card;
        }
        Some(it)
    };
    jobs.iter().filter_map(one).collect()
}

/// 물음 한 줄에 더하는 것: 답했으면 고른 것, 고르기를 기다리면 보기.
pub fn choose(it: &mut Value, ask: &Row) {
    if it["state"] == "answered" {
        it["pick"] = json!(choice::picked(ask));
        if let Some(q) = ask.json("more")["say"].as_str().filter(|q| !q.is_empty()) {
            it["what"] = json!(cut(&one_line(q), 300)); // 묻는 동안의 what 은 보기까지 이은 글이라, 답한 뒤에는 질문만
        }
        it["chose"] = json!(ask.json("more")["picked"].is_u64()); // 글로 한 답은 내 말이다
    } else if choice::is_choice(ask) {
        it["options"] = json!(choice::rows(ask));
    }
}

/// 대화방에서 스레드에 답장한 말과, 일로 넘기지 않고 한 답. sent 는 보낼 때 적어 둔 것이다.
pub fn answers(s: &Store, sent: &[Value], before: f64) -> Vec<Value> {
    let ids = |r: &Value, k: &str| r[k].as_array().into_iter().flatten().map(int).collect::<Vec<_>>();
    let sent: Vec<&Value> = sent.iter().filter(|r| num(&r["at"]) < before).collect();
    let threads: Vec<i64> = sent.iter().map(|r| int(&r["thread"])).collect();
    let titles: HashMap<i64, Row> = select(s, "SELECT id, title FROM threads WHERE id IN ({ids})", &threads).into_iter().map(|t| (t.i("id"), t)).collect();
    let (mine, replies) = talks(s, &sent.iter().flat_map(|r| ids(r, "talk")).collect::<Vec<_>>(), before);
    let mut out = vec![];
    for r in sent {
        let Some(t) = titles.get(&int(&r["thread"])) else { continue }; // 지운 스레드
        let to = json!({"id": t.i("id"), "title": t.s("title")});
        let said = ids(r, "talk").iter().find_map(|id| mine.iter().find(|m| m.i("id") == *id));
        let (text, at) = said.map_or((st(&r["text"]).to_string(), num(&r["at"])), |m| (bubble(m.s("text")), m.f("at")));
        if text.is_empty() {
            continue;
        }
        out.push(json!({"k": "me", "text": text, "at": at, "via": "room", "to": to, "talk": said.map(|m| m.i("id"))}));
        for a in said.and_then(|m| replies.get(&m.i("id"))).into_iter().flatten() {
            let born = born(a);
            if born.is_empty() || born.values().any(|only| !only) {
                out.push(
                    json!({"k": "reply", "at": a.of("at").unwrap_or(at), "id": a.i("id"), "text": a.s("text"), "wait": a.oi("done") == Some(0), "to": to}),
                );
            }
        }
    }
    out
}

/// 물음에 글로 한 답은 물음 아래에 이미 있다. 그 말은 따로 보이지 않는다.
pub fn drop_twice(said: Vec<Value>, items: &[Value]) -> Vec<Value> {
    let under: Vec<(i64, String)> = items.iter().filter(|i| i["k"] == "ask" && truthy(&i["pick"])).map(|i| (int(&i["line"]), key(st(&i["pick"])))).collect();
    let twice = |i: &Value| i["k"] == "me" && under.iter().any(|(line, w)| *line == int(&i["to"]["id"]) && key(st(&i["text"])).starts_with(w.as_str()));
    said.into_iter().filter(|i| !twice(i)).collect()
}

/// 말풍선을 화면에 그릴 꼴로: 답은 글 꼴(rich, blocks)과 딸린 것(media), 내 말은 붙여 보낸 것. 첫 화면과 스레드의 말풍선과 같은 칸이다.
/// 방의 기록은 대화 AI 에게도 건네므로(room::context) 적은 그대로 두고, 화면에 줄 때만 입힌다.
pub fn dress(s: &Store, items: &mut [Value]) {
    let of = |i: &Value| int(&i[if i["k"] == "me" { "talk" } else { "id" }]);
    let ids: Vec<i64> = items.iter().filter(|i| ["me", "reply"].contains(&st(&i["k"]))).map(of).filter(|id| *id > 0).collect();
    let read = |ids: &[i64]| -> HashMap<i64, Row> { select(s, "SELECT * FROM talk WHERE id IN ({ids})", ids).into_iter().map(|r| (r.i("id"), r)).collect() };
    let rows = read(&ids);
    let asked = read(&rows.values().map(|r| int(&r.json("extra")["reply_to"])).filter(|id| *id > 0).collect::<Vec<_>>());
    for it in items.iter_mut() {
        match (st(&it["k"]), rows.get(&of(it))) {
            ("me", Some(r)) => s.put_attached(it, r),
            ("reply", Some(r)) => {
                let extra = r.json("extra");
                view::answered(it, r, &extra);
                bubbles::dress(s, it, asked.get(&int(&extra["reply_to"])).map_or("", |a| a.s("text")));
            }
            _ => {}
        }
    }
}

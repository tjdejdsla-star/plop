//! 메모를 화면에 줄 모양으로(server/memo.py public·listing·seg·brief, server/linkmemo.py public·counts).
use super::link::Kind;
use super::table::{self, State, LIVE};
use super::{ask, files, offers, remind};
use crate::prelude::*;
use crate::threads;

const LISTED: i64 = 500;

/// "12월 9일"
fn korean_day(at: f64) -> String {
    fmt("%-m월 %-d일", at)
}

/// 메모 하나. full 이면 읽어 둔 글까지.
pub fn public(s: &Store, m: &Row, full: bool) -> Value {
    let (state, think, offers) = (State::of(m), m.json("think"), offers::of(m));
    let at = m.of("updated").or(m.of("created")).unwrap_or(0.0);
    let first = |k: &str| offers.first().map(|o| st(&o[k])).unwrap_or("").to_string();
    let or = |k: &str, d: String| if m.b(k) { m.s(k).to_string() } else { d };
    let mut d = json!({"id": m.i("id"), "url": m.s("url"), "kind": or("kind", "web".into()),
        "kind_label": Kind::named(m.s("kind")).map_or("링크", Kind::label), "title": m.s("title"), "source": m.s("source"), "summary": m.s("summary"),
        "intent": m.s("intent"), "program": or("program", first("program")), "action": or("action", "memo".into()), "apply_plan": or("apply_plan", first("idea")),
        "proposals": offers, "tags": m.json("tags").as_array().cloned().unwrap_or_default(), "pinned": m.b("pinned"), "archived": m.b("archived"),
        "created": m.f("created"), "updated": m.f("updated"), "day": day(at), "at": hm(at)});
    if m.b("talk_id") {
        d["talk_id"] = m.v("talk_id").clone();
    }
    let applied = applied(s, m);
    if let Some(a) = &applied {
        d["applied"] = a.clone();
    }
    if full && m.b("raw_notes") {
        d["raw_notes"] = json!(m.s("raw_notes"));
    }
    d["state"] = json!(state.name());
    d["origin"] = json!(or("origin", if m.s("kind") == "note" { "note" } else { "link" }.into()));
    d["fresh"] = json!(m.b("fresh") && matches!(state, State::Kept | State::Out));
    thought(m, &think, state, &mut d);
    d["group"] = if m.b("grp") { json!(m.s("grp")) } else { Value::Null };
    d["files"] = json!(files::public(m));
    d["reason"] = json!(m.s("reason"));
    talked(m, state, &mut d);
    d["who"] = json!(ask::who(m));
    if let Some(r) = remind::of(s, m) {
        d["remind"] = json!({"line": st(&r["line"]), "day": r["day"], "sched": r["sched"]});
    }
    if state == State::Out {
        d["ask"] = json!(st(&think["ask"]));
        d["why"] = json!([&think["out_why"], &think["why"]].into_iter().map(st).find(|w| !w.is_empty()).unwrap_or(""));
        d["thread_id"] = m.v("out_thread").clone();
    }
    let job = applied.as_ref().filter(|_| state == State::Applied).and_then(|a| a["jobs"][0].as_i64());
    let thread = job.and_then(|j| threads::of(s, "job", j)).or(m.oi("out_thread").filter(|_| state == State::Applied));
    if let Some(t) = thread {
        d["thread_id"] = json!(t);
        d["thread"] = json!(thread_title(s, t));
    }
    d
}

pub fn thread_title(s: &Store, id: i64) -> Option<String> {
    s.one("SELECT title FROM threads WHERE id=?", [id]).and_then(|r| r.os("title").map(String::from))
}

/// 따져 본 생각. 쓸 곳이 아직 '구상'인 메모에는 드는 품과 첫걸음을 내보내지 않는다(적용 단추가 뜨지 않는다).
fn thought(m: &Row, think: &Value, state: State, d: &mut Value) {
    let text = |k: &str| st(&think[k]).to_string();
    let place = Some(text("where")).filter(|w| !w.is_empty()).unwrap_or("아직 없어요".into());
    let dream = place.contains("구상");
    let step = if dream { String::new() } else { text("step") };
    d["line"] = json!(if state == State::Reading { "읽고 있어요.".into() } else { text("line") });
    // 따져 보기 앞의 요약은 제목과 같은 말일 때가 많다
    let told = offers::squeeze(m.s("summary")) != offers::squeeze(m.s("title"));
    let gist = Some(text("gist")).filter(|g| !g.is_empty()).unwrap_or(if told { m.s("summary").into() } else { String::new() });
    d["gist"] = json!(gist);
    d["where"] = json!(place);
    d["cost"] = json!(if dream { String::new() } else { text("cost") });
    d["block"] = json!(Some(text("block")).filter(|b| !b.is_empty()).unwrap_or(m.s("lack").into()));
    d["act"] = json!(if step.is_empty() { String::new() } else { text("act") });
    if dream {
        d["proposals"] = json!([]);
        d["apply_plan"] = json!("");
        d["action"] = json!("memo");
    }
    // '다른 곳에 쓴다면'이 '해 본다면'과 같은 말을 다시 하지 않게
    let same = offers::squeeze(&step);
    if let Some(list) = d["proposals"].as_array_mut().filter(|_| !same.is_empty()) {
        list.retain(|p| offers::squeeze(st(&p["idea"])) != same);
    }
    d["step"] = json!(step);
}

/// 기록과, 덧붙인 말에 주고받은 것(끝의 셋).
fn talked(m: &Row, state: State, d: &mut Value) {
    let line = |x: &Value| {
        let mut l = json!({"day": korean_day(num(&x["at"])), "at": x["at"], "text": st(&x["text"])});
        if truthy(&x["who"]) {
            l["who"] = x["who"].clone();
        }
        l
    };
    d["log"] = json!(m.json("log").as_array().into_iter().flatten().map(line).collect::<Vec<_>>());
    let talk = table::talk(m);
    let wait = talk.last().is_some_and(|t| t.re.is_none()) && m.b("redo") && state.live();
    let from = talk.len().saturating_sub(3);
    d["talk"] = json!(talk[from..].iter().map(|t| json!({"me": t.me, "re": t.re, "day": korean_day(t.at), "at": t.at})).collect::<Vec<_>>());
    d["talk_wait"] = json!(wait);
    d["talk_stuck"] = json!(wait && m.i("tries") > 0);
    // 덧붙인 말은 입력창 옆에 따로 보이므로 '함께 적은 말'에서 뺀다
    let said: Vec<&str> = m.s("body").split('\n').filter(|l| !talk.iter().any(|t| t.me == l.trim())).collect();
    d["say"] = json!(said.join("\n").trim());
}

/// 일로 넘긴 것과 그 일이 지금 어떤지.
fn applied(s: &Store, m: &Row) -> Option<Value> {
    let mut a = m.json("applied");
    if !truthy(&a["line"]) && !truthy(&a["jobs"]) {
        return None;
    }
    let ids: Vec<i64> = a["jobs"].as_array().into_iter().flatten().map(int).collect();
    if ids.is_empty() {
        return Some(a);
    }
    let jobs: Vec<Row> = ids.iter().filter_map(|j| s.job(*j)).collect();
    let is = |all: &[&str]| jobs.iter().any(|j| all.contains(&j.s("status")));
    let (state, told) = match () {
        _ if jobs.is_empty() => ("gone", String::new()),
        _ if is(&["running", "planning", "queued", "waiting"]) => ("running", String::new()),
        _ if is(&["failed"]) => ("failed", jobs.iter().map(|j| head(&one_line(j.s("error")), 120)).find(|e| !e.is_empty()).unwrap_or_default()),
        _ if jobs.iter().all(|j| j.s("status") == "done") => {
            ("done", jobs.iter().rev().map(|j| head(&one_line(j.s("summary")), 140)).find(|e| !e.is_empty()).unwrap_or_default())
        }
        _ => ("gone", String::new()),
    };
    a["state"] = json!(state);
    if !told.is_empty() {
        a["summary"] = json!(told);
    }
    Some(a)
}

// ---------------------------------------------------------------- 목록
/// 목록에서 고르는 것. state 를 비우면 보관한 것만 빼고, all 이면 모두, kept 는 읽는 중과 꺼낸 것까지.
#[derive(Default)]
pub struct Pick<'a> {
    pub q: &'a str,
    pub state: &'a str,
    pub kind: &'a str,
}

impl Pick<'_> {
    fn takes(&self, m: &Row) -> bool {
        let state = State::of(m);
        let shelf = match self.state {
            "" => state != State::Folded,
            "all" => true,
            "kept" => state.live(),
            other => state.name() == other,
        };
        let q = one_line(self.q).to_lowercase();
        let hay = || ["title", "summary", "body", "program", "tags", "think"].map(|k| m.s(k)).join(" ").to_lowercase();
        shelf && (self.kind.is_empty() || self.kind == m.s("kind")) && (q.is_empty() || hay().contains(&q))
    }
}

pub fn list(s: &Store, pick: &Pick) -> Value {
    let mut rows = s.q("SELECT * FROM memos ORDER BY updated DESC LIMIT ?", [LISTED]);
    rows.retain(|m| pick.takes(m));
    let rank = |m: &Row| match State::of(m) {
        State::Out => 0,
        State::Reading => 1,
        _ => 2,
    };
    rows.sort_by(|a, b| {
        let front = |m: &Row| (rank(m), !m.b("pinned"), !m.b("fresh"));
        front(a).cmp(&front(b)).then(b.f("updated").total_cmp(&a.f("updated")))
    });
    let out = rows.iter().find(|m| State::of(m) == State::Out).map(|m| m.i("id"));
    let items: Vec<Value> = rows.iter().map(|m| public(s, m, false)).collect();
    let seg = seg(s);
    let mut counts = counts(s);
    for (k, v) in seg.as_object().into_iter().flatten() {
        counts[k] = v.clone();
    }
    json!({"items": items, "groups": groups(s), "out": out, "counts": counts, "seg": seg, "programs": offers::programs(s)})
}

/// 같은 얘기끼리 묶은 것. 하나만 남은 묶음은 묶음이 아니다.
fn groups(s: &Store) -> Vec<Value> {
    let known = s.get(super::GROUPS);
    let n = |id: &str| s.n(&format!("SELECT COUNT(*) FROM memos WHERE grp=? AND {LIVE}"), [id]);
    let one = |(id, g): (&String, &Value)| Some(json!({"id": id, "title": st(&g["title"]), "line": st(&g["line"]), "n": Some(n(id)).filter(|n| *n >= 2)?}));
    known.as_object().into_iter().flatten().filter_map(one).collect()
}

/// 칸마다 몇 개인지. 담아 둠(kept)에는 읽는 중과 꺼낸 것도 든다.
pub fn seg(s: &Store) -> Value {
    let mut c = json!({"kept": 0, "applied": 0, "folded": 0, "reading": 0, "out": 0, "fresh": 0});
    let mut add = |k: &str, n: i64| c[k] = json!(int(&c[k]) + n);
    for r in s.q("SELECT state, fresh, COUNT(*) n FROM memos GROUP BY state, fresh", []) {
        let (state, n) = (State::of(&r), r.i("n"));
        if !state.live() {
            add(state.name(), n);
            continue;
        }
        add("kept", n);
        if state != State::Kept {
            add(state.name(), n);
        }
        if r.b("fresh") && state != State::Reading {
            add("fresh", n);
        }
    }
    c
}

/// 종류마다 몇 개인지(예전 화면의 거르개).
fn counts(s: &Store) -> Value {
    let mut c = json!({"all": 0, "apply": 0, "youtube": 0, "instagram": 0, "pinterest": 0, "web": 0, "note": 0, "archived": 0});
    let mut add = |k: &str| c[k] = json!(int(&c[k]) + 1);
    for r in s.q("SELECT kind, action, archived, applied, proposals, apply_plan, program FROM memos", []) {
        if r.b("archived") {
            add("archived");
            continue;
        }
        add("all");
        add(Some(r.s("kind")).filter(|k| ["youtube", "instagram", "pinterest", "note"].contains(k)).unwrap_or("web"));
        if !r.b("applied") && (r.s("action") == "apply" || !offers::of(&r).is_empty()) {
            add("apply");
        }
    }
    c
}

/// 화면의 '메모' 줄에 붙는 수와, 꺼내 여쭤보는 것.
pub fn brief(s: &Store) -> Value {
    let seg = seg(s);
    let recent = s.one(&format!("SELECT MAX(updated) u FROM memos WHERE {LIVE}"), []).map_or(0.0, |r| r.f("u"));
    let out = s.one("SELECT id FROM memos WHERE state='out' ORDER BY out_at DESC LIMIT 1", []).map(|r| r.i("id"));
    json!({"n": seg["kept"], "out": out, "fresh": seg["fresh"], "reading": seg["reading"], "apply_n": seg["out"], "recent_at": recent})
}

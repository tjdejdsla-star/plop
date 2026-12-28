//! 자료 하나를 화면에 줄 모양으로. 찾아온 것이든 담아 둔 메모든 칸 이름이 같다.
use super::art::{self, Brush};
use crate::memo::{self, State};
use crate::prelude::*;
use crate::reading::link;
use crate::suggest::shelf::{self, Shelf, FRESH};
use std::collections::HashMap;

/// 목록을 만드는 동안 한 번 읽어 두는 것.
pub struct Desk<'a> {
    pub s: &'a Store,
    pub shelf: Shelf,
    pub memos: Vec<Row>,
    brush: Brush,
    /// 주소마다 그 메모의 자리(memos 의 번째)
    of: HashMap<String, usize>,
}

/// "12월 20일"
pub fn date(at: f64) -> String {
    fmt("%-m월 %-d일", at)
}

/// 목록에서 묶는 이름.
pub fn day_name(at: f64) -> &'static str {
    let days = (midnight(now()) - midnight(at)) / 86400.0;
    match days.round() as i64 {
        i64::MIN..=0 => "오늘",
        1 => "어제",
        _ => "이번 주",
    }
}

fn first(all: &[&str]) -> String {
    all.iter().find(|t| !t.is_empty()).unwrap_or(&"").to_string()
}

fn list(v: &Value) -> Value {
    json!(v.as_array().cloned().unwrap_or_default())
}

/// 맡기는 단추 이름. 예전 자료에는 할 일만 있고 이름이 없다.
fn act(step: &str, act: &str) -> String {
    if step.is_empty() {
        String::new()
    } else {
        first(&[act, "맡기기"])
    }
}

impl<'a> Desk<'a> {
    pub fn new(app: &'a A) -> Desk<'a> {
        let s = &app.store;
        let memos = s.q("SELECT * FROM memos ORDER BY updated DESC LIMIT 600", []);
        let of = memos.iter().enumerate().filter(|(_, m)| m.b("norm_url")).map(|(i, m)| (m.s("norm_url").to_string(), i)).collect();
        Desk { s, shelf: Shelf::read(s), memos, brush: Brush::new(app), of }
    }

    pub fn memo_of(&self, i: &Value) -> Option<&Row> {
        self.of.get(st(&i["key"])).map(|n| &self.memos[*n])
    }

    /// 이 메모가 되기 앞의 찾아온 것.
    fn origin(&self, m: &Row) -> Option<&Value> {
        self.shelf.items().iter().find(|i| m.b("norm_url") && i["key"] == m.s("norm_url"))
    }

    /// 담기를 취소하면 돌아갈 자리가 아직 '찾아온 것'에 있나.
    fn can_undo(&self, m: &Row) -> bool {
        let fresh = |i: &Value| shelf::status(i) == "kept" && now() - num(&i["at"]) <= FRESH;
        m.s("origin") == "found" && self.origin(m).is_some_and(fresh)
    }

    /// 찾아온 것 하나. 담았으면 그 메모의 지금 모습을 얹는다.
    pub fn found(&self, i: &Value) -> Value {
        let (kept, step, at) = (shelf::status(i) == "kept", st(&i["apply"]), num(&i["at"]));
        // 예전 자료에는 한 줄이 없어 까닭을 그 자리에 쓴다. 같은 말이 두 번 보이지 않게 까닭은 비운다
        let (one, why) = if truthy(&i["one"]) { (st(&i["one"]), st(&i["why"])) } else { (st(&i["why"]), "") };
        let mut d = json!({"key": format!("s{}", int(&i["id"])), "kind": i["kind"], "src": i["source"], "url": i["url"], "title": i["title"],
            "name": i["name"], "one": one, "sum": st(&i["sum"]), "points": list(&i["points"]), "why": why,
            "place": st(&i["place"]), "step": step, "act": act(step, st(&i["act"])), "gets": st(&i["gets"]), "more": digs(i), "new": !kept && !truthy(&i["seen"]), "kept": kept, "at": at,
            "day": day_name(at), "when": date(at), "pic": self.brush.pic(&art::id(st(&i["key"])), art::still(st(&i["kind"])))});
        if let Some(m) = self.memo_of(i).filter(|_| kept) {
            let over = self.live(m);
            for (k, v) in over.as_object().into_iter().flatten() {
                d[k] = v.clone();
            }
        }
        d
    }

    /// 메모 하나.
    pub fn memo(&self, m: &Row) -> Value {
        let (p, think) = (memo::public(self.s, m, false), m.json("think"));
        let own = if think["old"] != true && m.b("url") { st(&think["title"]) } else { "" };
        let (title, step) = (first(&[own, &whole(m), "메모"]), st(&p["step"]));
        let tool = tool(m, &think);
        // 찾아온 것에서 보던 그림이 담은 뒤에도 그대로 있게
        let kind = self.origin(m).map(|i| st(&i["kind"])).filter(|k| !k.is_empty()).unwrap_or(if m.b("url") { m.s("kind") } else { "note" });
        let still = if tool.is_some() { "tool" } else { art::still(kind) };
        let id = if m.b("norm_url") { art::id(m.s("norm_url")) } else { art::id(&format!("memo {}", m.i("id"))) };
        let mut d = json!({"key": format!("m{}", m.i("id")), "kind": p["kind_label"], "src": m.s("source"), "url": m.s("url"), "title": title,
            "name": if own.is_empty() || own == m.s("title") { "" } else { m.s("title") }, "one": p["line"], "sum": p["gist"], "points": list(&think["points"]),
            "why": st(&think["why"]), "step": step, "act": act(step, st(&p["act"])), "gets": st(&think["gets"]), "more": self.asks(m, &think), "new": p["fresh"], "kept": true,
            "at": touched(m), "when": date(touched(m)), "undo": self.can_undo(m), "tool": tool, "pic": self.brush.pic(&id, still)});
        if memo::acts::example(m, &think) {
            d["act"] = json!("활용법 알아보기");
            d["gets"] = json!("지금 하는 일에 맞는 예를 보여 드려요");
            d["step"] = json!(memo::acts::EXAMPLE);
        }
        let live = self.live(m);
        for (k, v) in live.as_object().into_iter().flatten() {
            d[k] = v.clone();
        }
        d
    }

    /// 담은 뒤에 달라지는 것: 상태, 스레드, 주고받은 말.
    fn live(&self, m: &Row) -> Value {
        let p = memo::public(self.s, m, false);
        let (state, is) = state(&p);
        let real = |k: &str, none: &str| Some(st(&p[k])).filter(|t| !t.starts_with(none)).unwrap_or("").to_string();
        let files: Vec<Value> = p["files"].as_array().into_iter().flatten().filter(|f| f["cover"] != true).cloned().collect();
        json!({"memo": m.i("id"), "state": state, "is": is, "turn": state == "ask", "ask": p["ask"], "say": p["say"], "talk": p["talk"],
            "wait": p["talk_wait"], "stuck": p["talk_stuck"], "thread": p["thread_id"], "thread_title": p["thread"], "result": p["applied"]["summary"],
            "done": p["applied"]["line"], "remind": p["remind"], "who": p["who"], "files": files, "group": p["group"], "place": real("where", "아직 없어요"),
            "cost": p["cost"], "log": p["log"], "block": real("block", "없어요"), "other": p["proposals"], "folded": p["state"] == "folded"})
    }

    /// 저장한 것에서 이어 물을 것. 찾아온 것이었으면 거기서 알아본 답까지.
    fn asks(&self, m: &Row, think: &Value) -> Value {
        match self.origin(m) {
            Some(i) => digs(i),
            None => json!(think["more"].as_array().into_iter().flatten().map(|q| json!({"q": q, "state": ""})).collect::<Vec<_>>()),
        }
    }
}

/// 더 알아볼 물음과 이미 알아본 답. 아직 읽지 못해 내용이 빈 자료에는 빈 물음 하나를 둔다(화면이 '더 알아보기'로 보인다).
fn digs(i: &Value) -> Value {
    let done: Vec<Value> = i["digs"].as_array().cloned().unwrap_or_default();
    let stale = |d: &Value| d["state"] == "busy" && now() - num(&d["at"]) > shelf::STALE;
    let mut out: Vec<Value> = vec![];
    if i["more_res"]["state"] == "done" {
        out.push(json!({"q": "더 알아본 것", "state": "done", "sum": i["more_res"]["text"], "points": []}));
    }
    for q in i["more"].as_array().into_iter().flatten().filter(|q| !done.iter().any(|d| d["q"] == **q)) {
        out.push(json!({"q": q, "state": ""}));
    }
    for mut d in done {
        if stale(&d) {
            d = json!({"q": d["q"], "state": "failed", "fail": "답이 오지 않았어요. 다시 눌러 주세요."});
        }
        out.push(d);
    }
    if out.is_empty() && truthy(&i["url"]) && !truthy(&i["sum"]) {
        out.push(json!({"q": "", "state": ""}));
    }
    json!(out)
}

/// 상태 이름과 화면에 적을 말.
fn state(p: &Value) -> (&'static str, String) {
    match (st(&p["state"]), st(&p["applied"]["state"])) {
        ("reading", _) => ("read", "읽고 있어요".into()),
        ("out", _) => ("ask", "답해 주세요".into()),
        ("applied", "running") => ("run", "하는 중".into()),
        ("applied", "failed") => ("fail", "끝내지 못했어요".into()),
        ("applied", "done") => ("done", "끝났어요".into()),
        ("applied", _) => ("done", "맡겼어요".into()),
        _ if truthy(&p["remind"]) => ("remind", "알림을 켜 뒀어요".into()),
        _ => ("", String::new()),
    }
}

/// 이 메모로 붙인 도구의 이름. 붙이는 일이 아니었거나 아직 맡기지 않았으면 None.
pub fn tool(m: &Row, think: &Value) -> Option<String> {
    let line = st(&m.json("applied")["line"]).to_string();
    let needs = think["needs"].as_array().is_some_and(|n| n.iter().any(|x| x == "install"));
    let install = line.contains("설치") || (line.is_empty() && needs);
    let name = first(&[st(&think["install"]), m.s("title")]);
    (memo::unfolded(m) == State::Applied && (install || truthy(&think["install"]))).then_some(name)
}

/// 사람이 마지막으로 손댄 때: 담은 때, 덧붙인 때, 맡긴 때, 다시 꺼낸 때. plop 이 다시 읽어 본 때는 치지 않는다.
pub fn touched(m: &Row) -> f64 {
    let said = memo::talk(m).last().map_or(0.0, |t| t.at);
    [m.f("front_at"), num(&m.json("applied")["at"]), num(&m.json("remind")["at"]), said].into_iter().fold(m.f("created"), f64::max)
}

/// 제목. 예전에 글의 앞 70자를 그대로 잘라 제목으로 삼은 것은 말이 끝나는 데서 맺는다.
fn whole(m: &Row) -> String {
    let title = one_line(m.s("title"));
    let long = [m.s("body"), m.s("summary"), m.s("intent")].map(one_line).into_iter().find(|t| t.len() > title.len() && t.starts_with(&title));
    long.filter(|_| title.chars().count() >= 60).map_or(title, |t| clip(&t, 70))
}

/// 휴지통의 메모가 어느 주소였나.
pub fn norm(url: &str) -> String {
    if url.is_empty() {
        String::new()
    } else {
        link::norm(url)
    }
}

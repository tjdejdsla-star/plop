//! 사람이 정할 것 하나를 스레드의 '내 차례' 카드로: 연결하기, 붙일지, 새 판 받을지, 옮길 것.
use crate::prelude::*;
use crate::threads::{self, inbox, page};
use std::collections::HashMap;

/// 답을 기다리는 카드가 든 스레드(알림함이 내 차례를 고를 때 함께 본다).
pub const THREADS: &str = "SELECT thread FROM extend_cards WHERE state='open' AND thread IS NOT NULL";
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS extend_cards(
  id TEXT PRIMARY KEY, kind TEXT, ref TEXT, state TEXT, thread INTEGER, text TEXT, sub TEXT, acts TEXT, place TEXT, at REAL, updated REAL);
CREATE INDEX IF NOT EXISTS extend_cards_thread ON extend_cards(thread, state);
CREATE TABLE IF NOT EXISTS extend_staged(id TEXT PRIMARY KEY, state TEXT, data TEXT, at REAL, updated REAL);
";
const KEEP: f64 = 14.0 * 86400.0;

pub fn tables(s: &Store) {
    s.script(SCHEMA);
}

/// 새로 낼 카드.
#[derive(Default)]
pub struct New<'a> {
    /// connect, add, update, import
    pub kind: &'a str,
    /// 같은 것의 열린 카드가 있으면 그것을 고쳐 쓴다
    pub about: String,
    /// 스레드 이름
    pub title: String,
    pub text: String,
    pub sub: String,
    pub acts: Value,
    /// 어디로 가서 무엇을 누르나
    pub place: Value,
    /// 스레드에 남길 말. 비었으면 text
    pub line: String,
}

pub fn open(app: &A, n: New) -> Value {
    let s = &app.store;
    let (text, sub) = (head(&one_line(&n.text), 300), head(&one_line(&n.sub), 300));
    let old = open_about(s, &n.about);
    let thread = old.as_ref().and_then(|c| c.oi("thread")).unwrap_or_else(|| threads::open(s, None, &n.title));
    let id = old.as_ref().map_or_else(|| format!("c{}", token(9).to_lowercase()), |c| c.s("id").to_string());
    let at = old.as_ref().map_or_else(now, |c| c.f("at"));
    s.x(
        "INSERT OR REPLACE INTO extend_cards(id,kind,ref,state,thread,text,sub,acts,place,at,updated) VALUES(?,?,?,'open',?,?,?,?,?,?,?)",
        rusqlite::params![id, n.kind, n.about, thread, text, sub, n.acts.to_string(), n.place.to_string(), at, now()],
    );
    say(s, thread, if n.line.is_empty() { &text } else { &n.line }, &id);
    inbox::add_news(s, thread);
    let extra = json!({"level": 1, "open": format!("thread:{thread}"), "nid": format!("extend-{id}"), "thread": thread, "flow": true});
    s.notify("turn", &n.title, &head(&text, 160), extra);
    s.changed();
    open_about(s, &n.about).map(|c| public(&c)).unwrap_or_default()
}

fn say(s: &Store, thread: i64, text: &str, card: &str) {
    threads::attach(s, "talk", s.add_talk("hub", text, true, json!({"extend_card": card})), thread);
}

/// 같은 것을 묻는 열린 카드.
pub fn open_about(s: &Store, about: &str) -> Option<Row> {
    s.one("SELECT * FROM extend_cards WHERE ref=? AND state='open' ORDER BY updated DESC LIMIT 1", [about])
}

pub fn open_cards(s: &Store) -> Vec<Row> {
    s.q("SELECT * FROM extend_cards WHERE state='open' AND updated>? ORDER BY updated DESC", [now() - KEEP])
}

/// 카드를 내리고 스레드에 한 줄 남긴다. 이미 내린 것이면 아무것도 하지 않는다.
pub fn close(s: &Store, about: &str, line: &str, state: &str) {
    let Some(c) = open_about(s, about) else { return };
    if s.x("UPDATE extend_cards SET state=?, updated=? WHERE id=? AND state='open'", (state, now(), c.s("id"))) == 1 {
        if let Some(t) = c.oi("thread") {
            say(s, t, line, c.s("id"));
        }
        s.changed();
    }
}

/// 오래된 카드를 치운다.
pub fn sweep(s: &Store) {
    s.x("DELETE FROM extend_cards WHERE updated<?", [now() - KEEP]);
}

pub fn public(c: &Row) -> Value {
    json!({"id": c.s("id"), "kind": c.s("kind"), "thread": c.v("thread"), "text": c.s("text"), "sub": c.s("sub"), "acts": c.json("acts"),
        "where": c.json("place"), "state": c.s("state"), "ref": c.s("ref"), "updated": c.v("updated")})
}

/// 스레드마다 내 차례 카드.
pub fn needs(s: &Store, threads: &[i64]) -> HashMap<i64, Value> {
    let rows = page::select(s, "SELECT * FROM extend_cards WHERE state='open' AND thread IN ({ids}) ORDER BY updated", threads);
    rows.iter().map(|c| (c.i("thread"), need(c))).collect()
}

fn need(c: &Row) -> Value {
    let step = match c.s("kind") {
        "connect" => "연결하기",
        "add" => "붙일지 고르기",
        "update" => "새 판 받을지 고르기",
        "import" => "옮길 것 고르기",
        _ => "고르기",
    };
    let sub = if c.b("sub") { c.s("sub") } else { c.s("text") };
    let mut out = json!({"kind": format!("extend_{}", c.s("kind")), "text": c.s("text"), "sub": sub, "acts": c.json("acts"),
        "ref": format!("extend:{}", c.s("id")), "step": step});
    if c.json("place").is_object() {
        out["where"] = c.json("place");
    }
    out
}

/// 누르면 주소 하나를 부르는 단추.
pub fn act(id: &str, label: &str, path: String) -> Value {
    json!({"id": id, "label": label, "call": {"path": path, "body": {}}})
}

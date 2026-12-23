//! 프로젝트와 스레드(server/dispatch.py): 한 줄이 어느 프로젝트의 어느 스레드로 가는지와 그 목록.
use crate::pieces::Piece;
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::Value;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref));
CREATE INDEX IF NOT EXISTS thread_items_t ON thread_items(thread);
";

/// 표를 만든다. 여러 조각이 함께 쓰는 열은 여기에 모아 둔다.
pub fn tables(s: &Store) {
    s.script(SCHEMA);
    for (table, cols) in [
        ("projects", &[("raw_name", "TEXT"), ("raw_about", "TEXT"), ("body", "TEXT"), ("pinned", "REAL")][..]),
        ("threads", &[("pinned", "REAL"), ("archived_at", "REAL"), ("memo", "TEXT"), ("later_until", "REAL"), ("origin", "TEXT"), ("deleted_why", "TEXT")][..]),
    ] {
        for (c, kind) in cols {
            s.add_column(table, c, kind);
        }
    }
}

/// 일이 든 스레드의 프로젝트 이름. 스레드에 없으면 일에 적힌 이름.
pub fn job_topic(s: &Store, j: &Row) -> Option<String> {
    let row = s.one("SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? AND t.state!='hidden'", [j.i("id")]);
    match row {
        Some(r) => r.os("project").map(String::from),
        None => j.os("topic").map(String::from),
    }
}

/// 지금 하는 것 한 줄: 진행 기록의 마지막 줄.
pub fn job_now(j: &Row) -> Option<String> {
    let last = j.v("notes").as_array()?.last()?;
    last["t"].as_str().map(String::from)
}

/// 스레드를 새로 연다.
pub fn open(s: &Store, project: Option<&str>, title: &str) -> i64 {
    let t = now();
    s.ins("INSERT INTO threads(project,title,state,created,updated) VALUES(?,?,'open',?,?)", (project, cut(title, 60), t, t))
}

/// 말(talk)이나 일(job)을 스레드에 붙인다.
pub fn attach(s: &Store, kind: &str, id: i64, thread: i64) {
    s.x("INSERT OR REPLACE INTO thread_items(kind,ref,thread,at) VALUES(?,?,?,?)", (kind, id, thread, now()));
    s.x("UPDATE threads SET updated=? WHERE id=?", (now(), thread));
}

/// 그 말이나 일이 든 스레드.
pub fn of(s: &Store, kind: &str, id: i64) -> Option<i64> {
    s.one("SELECT thread FROM thread_items WHERE kind=? AND ref=?", (kind, id)).map(|r| r.i("thread"))
}

/// 이름으로 프로젝트를 찾는다. 같은 대상("여행 고치기"와 "여행")은 같은 프로젝트다. make 면 없을 때 만든다.
pub fn project(s: &Store, name: &str, make: bool) -> Option<String> {
    let name = cut(&one_line(name), 40);
    if name.is_empty() {
        return None;
    }
    if let Some(r) = s.one("SELECT name FROM projects WHERE name=?", [&name]) {
        return Some(r.s("name").into());
    }
    make.then(|| {
        s.x("INSERT INTO projects(name,state,created,updated) VALUES(?,'on',?,?)", (&name, now(), now()));
        name
    })
}

/// 새 일이 들어갈 스레드를 정해 붙인다: 보고 있던 자리(here.thread)가 있으면 거기, 없으면 일의 프로젝트(topic)에 새로 연다.
pub fn place(s: &Store, jid: i64, here: &Value) -> i64 {
    let j = s.job(jid).unwrap_or_default();
    let thread = here["thread"].as_i64().filter(|t| s.n("SELECT COUNT(*) FROM threads WHERE id=?", [*t]) > 0);
    let thread = thread.unwrap_or_else(|| {
        let project = j.os("topic").and_then(|t| project(s, t, true));
        open(s, project.as_deref(), j.s("title"))
    });
    attach(s, "job", jid, thread);
    thread
}

/// 계획 지시문에 넣을 프로젝트 목록. 없으면 빈 글.
pub fn known(s: &Store) -> String {
    let rows = s.q("SELECT name,about FROM projects WHERE state='on' ORDER BY updated DESC LIMIT 40", []);
    rows.iter().map(|r| format!("- {}{}", r.s("name"), r.os("about").map(|a| format!(": {}", cut(a, 80))).unwrap_or_default())).collect::<Vec<_>>().join("\n")
}

pub const PIECE: Piece = Piece { name: "dispatch", ..Piece::NONE };

//! 프로젝트와 스레드(server/dispatch.py): 한 줄이 어느 프로젝트의 어느 스레드로 가는지와 그 목록.
//!
//! 여기에는 표와, 다른 갈래가 부르는 약속만 둔다. 화면에 보일 것은 card(한 줄)·view(펼친 화면)·inbox(내 차례)가 만든다.
use crate::prelude::*;

pub mod ahead;
pub mod assign;
pub mod card;
mod carry;
pub mod edit;
pub mod find;
pub mod finish;
pub mod flow;
pub mod handed;
pub mod inbox;
mod lay;
pub mod menu;
mod named;
mod need;
pub mod news;
pub mod notice;
pub mod page;
pub mod place;
pub mod process;
pub mod projects;
mod quick;
mod results;
mod rewind;
pub mod room;
pub mod rounds;
mod saying;
pub use rounds::{changed, typed};
mod show;
mod stale;
pub mod stopped;
pub mod telling;
pub mod text;
mod told;
mod trash;
mod view;
mod who;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref));
CREATE INDEX IF NOT EXISTS thread_items_t ON thread_items(thread);
";

/// 여러 조각이 함께 쓰는 열은 여기에 모아 둔다.
const PROJECT_COLS: &[(&str, &str)] = &[("raw_name", "TEXT"), ("raw_about", "TEXT"), ("body", "TEXT"), ("pinned", "REAL")];
const THREAD_COLS: &[(&str, &str)] = &[
    ("pinned", "REAL"),
    ("archived_at", "REAL"),
    ("memo", "TEXT"),
    ("later_until", "REAL"),
    ("origin", "TEXT"),
    ("title_by", "TEXT"),
    ("old_title", "TEXT"),
    ("seen_at", "REAL"),
    ("deleted_at", "REAL"),
    ("deleted_was", "TEXT"),
    ("deleted_by", "TEXT"),
    ("deleted_why", "TEXT"),
    ("purged", "INTEGER"),
];

/// 스레드를 연 것이 말인지 일인지. 말에서 일로 나뉘어 시작했으면 일이다.
const FIRST_KIND: &str = "SELECT CASE WHEN first.kind='talk' AND EXISTS (SELECT 1 FROM thread_items i JOIN talk a ON i.kind='talk' AND a.id=i.ref \
    WHERE i.thread=first.thread AND i.rowid>first.rowid AND ABS(i.at-first.at-0.001)<0.00001 \
    AND CASE WHEN json_valid(a.extra) THEN json_extract(a.extra,'$.trace.to') END='task') THEN 'job' ELSE first.kind END \
    FROM thread_items first WHERE first.thread=threads.id AND first.kind IN ('job','talk') ORDER BY first.rowid LIMIT 1";

pub fn tables(s: &Store) {
    s.script(SCHEMA);
    for (table, cols) in [("projects", PROJECT_COLS), ("threads", THREAD_COLS)] {
        for (c, kind) in cols {
            s.add_column(table, c, kind);
        }
    }
    trash::tables(s);
    // 내 차례를 고를 때 바깥 신호와 내 기능의 제안도 함께 읽는다
    crate::signals::tables(s);
    crate::addons::tables(s);
    crate::extend::tables(s);
}

/// 목록이 바뀌었다고 화면에 알린다.
pub fn touched(app: &A) {
    app.store.changed();
    app.store.emit("workbench", json!({}));
}

/// 일이 든 스레드의 프로젝트 이름. 스레드에 없으면 일에 적힌 이름.
pub fn job_topic(s: &Store, j: &Row) -> Option<String> {
    let row = s.one("SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? AND t.state!='hidden'", [j.i("id")]);
    match row {
        Some(r) => r.os("project").map(String::from),
        None => j.os("topic").map(String::from),
    }
}

/// 지금 하는 것 한 줄. 큰일이면 하고 있는 미션의 것.
pub fn job_now(j: &Row) -> Option<String> {
    if finish::early(j).is_some() {
        if let Some(line) = crate::work::finish::now_line(j) {
            return Some(line.into());
        }
    }
    text::doing(j)
}

/// 그 한 줄이 줄인 것이면 줄이지 않은 글.
pub fn job_now_full(j: &Row, line: &str) -> Option<String> {
    text::whole(j, line)
}

/// 스레드를 새로 연다.
pub fn open(s: &Store, project: Option<&str>, title: &str) -> i64 {
    let (t, title) = (now(), head(text::plop_word(title).trim(), 40));
    let title = if title.is_empty() { "이름 없는 줄".to_string() } else { title };
    s.ins("INSERT INTO threads(project,title,state,created,updated) VALUES(?,?,'open',?,?)", (project, title, t, t))
}

/// 말(talk)이나 일(job)을 스레드에 붙인다. 보관해 둔 스레드도 새 차례가 오면 다시 열린다.
pub fn attach(s: &Store, kind: &str, id: i64, thread: i64) {
    let t = now();
    s.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES(?,?,?,?) ON CONFLICT(kind,ref) DO UPDATE SET thread=excluded.thread", (kind, id, thread, t));
    let sql = format!("UPDATE threads SET origin=COALESCE(origin,({FIRST_KIND})), updated=MAX(IFNULL(updated,0),?), state='open', archived_at=NULL WHERE id=?");
    s.x(&sql, (t, thread));
    if kind == "talk" {
        s.emit("talk_thread", json!({"id": id, "thread": thread}));
    }
}

/// 말도 일도 남지 않은 스레드는 치운다. 사람이 고정하거나 적어 둔 것이 있으면 둔다.
pub fn drop_empty(s: &Store, thread: i64) {
    s.x(
        "DELETE FROM threads WHERE id=? AND pinned IS NULL AND IFNULL(memo,'')='' AND NOT EXISTS (SELECT 1 FROM thread_items WHERE thread=threads.id)",
        [thread],
    );
}

/// 그 말이나 일이 든 스레드.
pub fn of(s: &Store, kind: &str, id: i64) -> Option<i64> {
    s.one("SELECT thread FROM thread_items WHERE kind=? AND ref=?", (kind, id)).map(|r| r.i("thread"))
}

/// 이름으로 프로젝트를 찾는다. 같은 대상("여행 고치기"와 "여행")은 같은 프로젝트다. make 면 없을 때 만든다.
pub fn project(s: &Store, name: &str, make: bool) -> Option<String> {
    if let Some(r) = projects::find(s, name) {
        return Some(r.s("name").into());
    }
    Some(projects::clean(name)).filter(|n| make && !n.is_empty()).map(|n| projects::touch(s, &n, "on", ""))
}

/// 새 일이 들어갈 스레드를 정해 붙인다. here 는 보고 있던 자리와 나누는 AI 의 답(place.rs).
pub fn place(s: &Store, jid: i64, here: &Value) -> i64 {
    place::place(s, jid, here)
}

/// 계획 지시문에 넣을 프로젝트 목록. 없으면 빈 글.
pub fn known(s: &Store) -> String {
    place::projects_text(s)
}

fn routes(r: &mut Router) {
    projects::routes(r);
    card::routes(r);
    view::routes(r);
    inbox::routes(r);
    room::routes(r);
    assign::routes(r);
    edit::routes(r);
    rewind::routes(r);
    ahead::routes(r);
    trash::routes(r);
    menu::routes(r);
    quick::routes(r);
    find::routes(r);
}

fn state(app: &A, out: &mut Map<String, Value>) {
    inbox::state(app, out);
    trash::filter_state(&app.store, out);
}

fn start(app: &A) {
    tables(&app.store);
    for (from, to) in projects::merge_similar(&app.store) {
        carry::names(app, &from, &to, true);
    }
    projects::sync_topics(&app.store, None);
    tidy(app);
}

/// 일이 끝났다: 그 스레드가 목록 맨 위로 온다.
fn finished(app: &A, j: &Row, _: &crate::store::Finish) {
    if let Some(t) = of(&app.store, "job", j.i("id")) {
        app.store.x("UPDATE threads SET updated=? WHERE id=?", (now(), t));
    }
}

/// 결과의 첫 줄.
pub fn head_of(j: &Row) -> String {
    text::plain(flow::j_head(j, &text::report(j)), Some(120))
}

/// 끝난 일에 이어 시켰다: 앞 차례의 보고를 남기고 새 차례를 적는다. 같은 스레드가 맨 위로 온다.
/// 멈춘 일은 결과가 남아 있을 때만 앞 차례로 친다. 걸린 시간과 진행 줄이 이때부터 센다.
/// mine 이면 사람이 한 말이다(아니면 plop 이 이어 하며 쓴 지시문).
pub fn again(s: &Store, j: &Row, text: &str, mine: bool) {
    let ended = match j.s("status") {
        "done" => true,
        "failed" | "canceled" => j.b("summary") || j.b("path"),
        _ => false,
    };
    if !ended {
        return;
    }
    results::snapshot(s, j);
    rounds::add_round(s, j.i("id"), text, mine);
    if let Some(t) = of(s, "job", j.i("id")) {
        s.x("UPDATE threads SET updated=?, state='open', archived_at=NULL WHERE id=?", (now(), t));
    }
}

/// 결과를 열어 봤다. 그 스레드의 마지막 일이면 스레드도 본 것이다.
pub fn result_seen(s: &Store, job: i64) {
    s.x(
        "UPDATE threads SET seen_at=? WHERE id=(SELECT thread FROM thread_items WHERE kind='job' AND ref=?) \
         AND ?=(SELECT MAX(i.ref) FROM thread_items i WHERE i.kind='job' AND i.thread=threads.id)",
        (now(), job, job),
    );
}

/// 비어 있는 스레드를 숨기고, 지운 지 30일 넘은 것을 아주 지운다.
fn tidy(app: &A) {
    // 방금 연 스레드는 곧 첫 차례가 붙는다
    app.store.x(
        "UPDATE threads SET state='hidden' WHERE state='open' AND updated<? AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.thread=threads.id)",
        [now() - 600.0],
    );
    trash::sweep(&app.store);
}

pub const PIECE: Piece = Piece {
    name: "dispatch",
    also: &[("flow", 3), ("lineopt", 1), ("compose", 1), ("room", 1), ("trash", 1), ("projectname", 1), ("quick", 1)],
    routes,
    state,
    start,
    finished,
    every: 600,
    tick: tidy,
    ..Piece::NONE
};

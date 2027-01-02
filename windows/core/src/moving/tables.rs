//! 옛 기록의 표를 새 기록으로. 이름과 칸은 두 판이 같고(server/store.py, dispatch.py, memo.py …), 옛 판에 없던 칸은 비워 둔다.
//!
//! 하던 것은 멈춘 채로, 예약은 꺼 둔 채로 온다. 두 plop 이 같은 일을 두 번 하지 않게.
use super::old::{Old, Tally};
use super::{codex, kept, landed};
use crate::prelude::*;
use crate::store::sql_value;
use crate::{addons, memo, schedule, signals, talk, threads};
use rusqlite::{params_from_iter, Connection};
use std::collections::HashMap;

/// 옛 plop 이 올리기 차례를 시작하며 일에 남긴 쪽지의 첫머리
const SHIPPED: [&str; 3] = ["결과 화면에서 '올리기'를 눌러", "올리기를 허락받아", "맞춰 올리기:"];
const MOVED: &str = "이전 plop 에서 옮겨 오면서 멈췄어요.";
const WAS_DOING: &str = "이전 plop 에서 진행하던 작업이라 여기서는 멈췄어요. 그쪽에서 끝났는지 확인하고, 끝나지 않았으면 다시 시도를 눌러 주세요.";
const WAS_TALKING: &str = "이전 plop 이 답하던 중에 옮겨서 답이 없어요. 다시 물어봐 주세요.";
/// 기록에 남기는 말
#[cfg(test)]
pub const NOTES: [&str; 3] = [MOVED, WAS_DOING, WAS_TALKING];
const DAY: f64 = 86400.0;
/// 스레드가 없던 때의 일은 이만큼 지났으면 보관함에 둔다
const OLD_DAYS: f64 = 14.0;

/// 옮기며 알게 된 것.
#[derive(Default)]
pub struct Seen {
    at: f64,
    /// 옛 plop 의 자리를 이어받는가. 그러면 스스로 돌던 것을 켜 둔 채로 둔다
    instead: bool,
    pub count: HashMap<&'static str, Tally>,
    /// 멈춘 채로 온 일과, 이어서 하려던 말
    stopped: Vec<(i64, String)>,
    /// 닫은 물음
    pub asks: usize,
    /// 읽거나 다시 보다가 멈춘 메모
    pub reading: usize,
    /// 켜져 있던 예약
    booked: Vec<i64>,
    /// 옛 칸에 적혀 있던 이어 갈 스레드와 끝나는 때
    more: Vec<(i64, Value, Value)>,
    /// 새로 만든 스레드
    pub made: usize,
}

type Fix = fn(&mut Row, &mut Seen);

/// 옮기는 표. 차례는 상관없다.
const TABLES: [(&str, Fix); 24] = [
    ("projects", same),
    ("threads", same),
    ("thread_items", same),
    ("trash_projects", same),
    ("entries", same),
    ("jobs", job),
    ("asks", same),
    ("runs", same),
    ("done", same),
    ("tool_calls", same),
    ("marks", same),
    ("talk", said),
    ("mine", same),
    ("memos", noted),
    ("trash_memos", same),
    ("sched", booked),
    ("signals", same),
    ("agents", same),
    ("msgs", told),
    ("today", same),
    ("feedback", same),
    ("limit_log", same),
    ("capture_receipts", same),
    ("finish_log", same),
];

/// 새 기록에 있어야 할 표를 모두 만든다.
pub fn ready(s: &Store) {
    threads::tables(s);
    addons::tables(s);
    signals::tables(s);
    memo::tables(s);
    schedule::row::table(s);
    talk::once::start(s);
}

pub fn names() -> impl Iterator<Item = &'static str> {
    TABLES.into_iter().map(|t| t.0)
}

fn same(_: &mut Row, _: &mut Seen) {}

fn job(r: &mut Row, seen: &mut Seen) {
    if !["planning", "queued", "running"].contains(&r.s("status")) {
        return;
    }
    let mut notes = r.json("notes").as_array().cloned().unwrap_or_default();
    notes.push(json!({"at": seen.at, "t": MOVED}));
    seen.stopped.push((r.i("id"), r.s("followup").into()));
    for (k, v) in [
        ("status", json!("failed")),
        ("error", json!(WAS_DOING)),
        ("finished", json!(seen.at)),
        ("followup", Value::Null),
        ("hold", Value::Null),
        ("notes", json!(notes)),
    ] {
        r.set(k, v);
    }
}

fn said(r: &mut Row, _: &mut Seen) {
    if r.v("done") == &json!(0) {
        r.set("done", 1);
        r.set("failed", 1);
        if r.s("text").is_empty() {
            r.set("text", WAS_TALKING);
        }
    }
}

fn told(r: &mut Row, _: &mut Seen) {
    if r.s("status") == "waiting" {
        r.set("status", "expired");
    }
}

fn booked(r: &mut Row, seen: &mut Seen) {
    if r.s("status") == "on" && !seen.instead {
        seen.booked.push(r.i("id"));
        r.set("status", "paused");
        r.set("last_note", schedule::row::BROUGHT_IS_OFF);
    }
    if r.b("thread") || r.b("until") {
        seen.more.push((r.i("id"), r.v("thread").clone(), r.v("until").clone()));
        r.set("thread", Value::Null);
        r.set("until", Value::Null);
    }
}

/// 읽던 것은 멈추고, 아직 따져 보지 않은 것도 사람이 시킬 때까지 AI 에게 맡기지 않는다(memo/think.rs 의 next).
fn noted(r: &mut Row, seen: &mut Seen) {
    if r.os("state").is_none() {
        first_state(r);
    }
    if seen.instead {
        return;
    }
    if r.s("state") == "reading" || r.b("redo") {
        seen.reading += 1;
        r.set("redo", 0);
        if r.s("state") == "reading" {
            r.set("state", "kept");
        }
    }
    r.set("ponder_n", r.i("ponder_n").max(1));
    if !r.b("pondered_at") {
        r.set("pondered_at", seen.at);
    }
}

/// 상태 칸이 없던 때의 메모에 상태와 기록을 채운다(server/memo.py 의 migrate).
fn first_state(r: &mut Row) {
    let (applied, plans) = (r.json("applied"), r.json("proposals"));
    let handed = truthy(&applied["jobs"]) || truthy(&applied["line"]);
    let first = |k: &str, own: &str| r.os(own).unwrap_or(st(&plans[0][k])).to_string();
    let (step, place) = (first("idea", "apply_plan"), first("program", "program"));
    let place = Some(place).filter(|p| !p.is_empty());
    let think = json!({"gist": r.s("summary"), "line": head(&one_line(r.s("intent")), 60), "project": place, "step": step, "old": true,
        "where": place.as_deref().unwrap_or("아직 없어요")});
    let mut log = vec![json!({"at": r.f("created"), "text": "저장했어요."})];
    if handed {
        log.push(json!({"at": applied["at"].as_f64().unwrap_or(r.f("updated")), "text": "일로 맡겼어요."}));
    }
    let state = if handed {
        "applied"
    } else if r.b("archived") {
        "folded"
    } else {
        "kept"
    };
    let origin = if r.s("kind") == "note" { "note" } else { "link" };
    let pondered = r.v("updated").clone();
    for (k, v) in [("state", json!(state)), ("origin", json!(origin)), ("think", think), ("log", json!(log)), ("fresh", json!(0)), ("pondered_at", pondered)] {
        r.set(k, v);
    }
}

// ---------------------------------------------------------------- 옮기기
/// 새 표에 있는 칸만 적는다.
struct Pen<'a> {
    db: &'a Connection,
    table: &'static str,
    cols: Vec<String>,
}

impl<'a> Pen<'a> {
    fn new(db: &'a Connection, table: &'static str) -> rusqlite::Result<Pen<'a>> {
        let cols = db.prepare(&format!("PRAGMA table_info({table})"))?.query_map([], |r| r.get(1))?.collect::<Result<_, _>>()?;
        Ok(Pen { db, table, cols })
    }

    fn put(&self, r: &Row) -> rusqlite::Result<()> {
        let cells: Vec<(&String, &Value)> = r.0.iter().filter(|(k, _)| self.cols.contains(k)).collect();
        let names = cells.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(",");
        let marks = vec!["?"; cells.len()].join(",");
        let sql = format!("INSERT OR REPLACE INTO {}({names}) VALUES({marks})", self.table);
        self.db.prepare_cached(&sql)?.execute(params_from_iter(cells.iter().map(|c| sql_value(c.1))))?;
        Ok(())
    }
}

/// 옛 기록을 빈 기록 s 에 채운다.
pub fn fill(old: &Old, s: &Store, instead: bool) -> Result<Seen, String> {
    let mut seen = Seen { at: now(), instead, ..Seen::default() };
    let why = |e: rusqlite::Error| format!("가져온 기록을 저장하지 못했어요: {e}");
    let db = s.lock();
    db.execute_batch("PRAGMA synchronous=OFF; BEGIN").map_err(why)?;
    for (table, fix) in TABLES {
        let pen = Pen::new(&db, table).map_err(why)?;
        let mut torn = 0;
        let mut t = old.rows(table, |mut r| {
            fix(&mut r, &mut seen);
            match pen.put(&r) {
                Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) => torn += 1,
                done => done.map_err(why)?,
            }
            Ok(())
        })?;
        (t.read, t.lost) = (t.read - torn, t.lost + torn);
        seen.count.insert(table, t);
    }
    seen.count.insert("kv", kept::fill(old, s)?);
    seen.tie(old, s);
    db.execute_batch("COMMIT").map_err(why)?;
    Ok(seen)
}

impl Seen {
    /// 표 하나만 보아서는 모르는 것을 잇는다.
    fn tie(&mut self, old: &Old, s: &Store) {
        // 일이 끝난 뒤에도 답할 수 있는 물음(고르기, 합치기)은 두고, 일이 멈춰 서서 기다리던 것만 닫는다
        let stuck = "status='pending' AND (blocking=1 OR IFNULL(job_id,0) NOT IN (SELECT id FROM jobs WHERE status='done'))";
        self.asks = s.x(&format!("UPDATE asks SET status='expired', decided=? WHERE {stuck}"), [self.at]);
        for (id, followup) in &self.stopped {
            // 스레드 화면은 이 적음이 있을 때만 다시 시도 단추를 준다
            s.set(&format!("execution:{id}"), json!({"state": "action", "reason": WAS_DOING, "can_retry": true, "finished": self.at}));
            let later = format!("later:{id}");
            let mut words = old.get(&later).as_array().cloned().unwrap_or_default();
            words.extend((!followup.is_empty()).then(|| json!(followup)));
            if !words.is_empty() {
                s.set(&later, json!(words));
            }
        }
        for (id, thread, until) in &self.more {
            let key = format!("sched_more:{id}");
            let mut v = s.get(&key).as_object().cloned().unwrap_or_default();
            for (k, x) in [("thread", thread), ("until", until)] {
                if truthy(x) && !v.get(k).is_some_and(truthy) {
                    v.insert(k.into(), x.clone());
                }
            }
            s.set(&key, Value::Object(v));
        }
        // 올리지 않은 것이 남았다고 하고 끝난 일: 물음은 옛 plop 에서 지나갔으니 결과의 단추로 둔다
        let done =
            "SELECT id,title,raw,result_text,finished,notes FROM jobs WHERE status='done' AND IFNULL(parent,0)=0 AND IFNULL(kind,'') NOT IN ('quick','review')";
        for j in s.q(done, ()) {
            let id = j.i("id");
            let last = s.get(&format!("ship_done:{id}"));
            let before = s.one("SELECT MAX(at) AS at FROM done WHERE job_id=? AND at<?", (id, j.f("finished") - 1.0)).map_or(0.0, |r| r.f("at"));
            let notes = j.json("notes");
            let went = |n: &Value| num(&n["at"]) > before && SHIPPED.iter().any(|w| st(&n["t"]).starts_with(w));
            let sent = last["finished"] == *j.v("finished") && last["outcome"] != "blocked" || notes.as_array().into_iter().flatten().any(went);
            // 옛 plop 이 저를 고친 일은 올릴 곳이 없어졌다
            let own = truthy(&old.get(&format!("fixrelease:{id}"))) || j.s("result_text").contains("\n다시 켜기:");
            let key = format!("ship:{id}");
            match (crate::ship::told(&j).filter(|_| !sent && !own), s.get(&key).is_null()) {
                (Some((what, how)), true) => crate::ship::leave(s, id, &what, &how),
                (None, false) => s.set(&key, Value::Null), // 미뤄 둔 뒤에 올렸거나, 결과가 이제 다른 말을 한다
                _ => {}
            }
        }
        landed::settle(old, s);
        codex::names(s);
        if !truthy(&old.get("dispatch_boot")) {
            self.made = give_threads(s, self.at);
        }
    }

    pub fn n(&self, table: &str) -> usize {
        self.count.get(table).map_or(0, |t| t.read)
    }

    pub fn stopped(&self) -> usize {
        self.stopped.len()
    }

    pub fn is_stopped(&self, job: i64) -> bool {
        self.stopped.iter().any(|(id, _)| *id == job)
    }

    /// 옛 plop 에서 켜져 있던 예약의 이름.
    pub fn booked(&self, s: &Store) -> Vec<String> {
        self.booked.iter().filter_map(|id| schedule::row::one(s, *id)).map(|b| b.title()).collect()
    }
}

/// 옛 기록에 마지막으로 적힌 때.
pub fn until(old: &Old) -> f64 {
    let at = |sql: &str| old.n(sql) as f64;
    [
        "SELECT MAX(at) FROM talk",
        "SELECT MAX(created) FROM entries",
        "SELECT MAX(MAX(IFNULL(created,0)),MAX(IFNULL(started,0)),MAX(IFNULL(finished,0))) FROM jobs",
        "SELECT MAX(updated) FROM memos",
        "SELECT MAX(at) FROM msgs",
    ]
    .into_iter()
    .map(at)
    .fold(0.0, f64::max)
}

/// 스레드가 생기기 전의 자료면 맡긴 일마다 하나씩 만든다(server/dispatch.py 의 bootstrap). 화면은 스레드로만 지난 일을 보인다.
fn give_threads(s: &Store, at: f64) -> usize {
    let jobs = s.q(
        "SELECT id,title,topic,created,IFNULL(finished,created) AS moved FROM jobs WHERE parent IS NULL AND IFNULL(kind,'') IN ('','project','quick') \
         AND status!='canceled' AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.kind='job' AND i.ref=jobs.id) ORDER BY id",
        [],
    );
    for j in &jobs {
        if let Some(topic) = j.os("topic") {
            s.x("INSERT OR IGNORE INTO projects(name,state,created,updated) VALUES(?,'on',?,?)", (topic, j.f("created"), j.f("moved")));
        }
        let shelved = (at - j.f("moved") > OLD_DAYS * DAY).then_some(at);
        let sql = "INSERT INTO threads(project,title,state,created,updated,archived_at) VALUES(?,?,'open',?,?,?)";
        let title = Some(j.s("title")).filter(|t| !t.is_empty()).unwrap_or("이름 없는 줄");
        let id = s.ins(sql, (j.os("topic"), head(title, 40), j.f("created"), j.f("moved"), shelved));
        s.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (j.i("id"), id, j.f("created")));
    }
    jobs.len()
}

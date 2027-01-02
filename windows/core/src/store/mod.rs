//! 저장소. 표와 열은 Mac 판(server/store.py)과 같다. 그래서 물음(SQL)을 그대로 옮길 수 있다.
//!
//! 쓰는 법
//!   store.q("SELECT * FROM jobs WHERE status=?", ["queued"])     여러 줄
//!   store.one("SELECT title FROM jobs WHERE id=?", [jid])        한 줄(없으면 None)
//!   store.x("UPDATE jobs SET rate=? WHERE id=?", (1, jid))       고치기(바뀐 줄 수)
//!   store.ins("INSERT INTO …", (…))                              넣기(새 번호)
//!   store.get("열쇠"), store.set("열쇠", 값)                        kv 표
//! 자물쇠는 같은 스레드가 겹쳐 잡아도 된다. 여러 물음을 한 덩어리로 할 때는 `let _g = store.lock();`
mod asks;
mod follow;
mod jobs;
mod mend;
mod msgs;
mod public;
mod talk;
mod tools;
pub use asks::*;
pub use follow::*;
pub use jobs::*;
pub use mend::set_aside;
pub use msgs::*;
pub use public::*;
pub use talk::*;
pub use tools::*;

use crate::feed::Bus;
use crate::util::*;
use parking_lot::{Condvar, Mutex, ReentrantMutex, ReentrantMutexGuard, RwLock};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, Params};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::ThreadId;
use std::time::Duration;

pub const JOB_STATUSES: [&str; 6] = ["planning", "queued", "running", "done", "failed", "canceled"];
/// 끝낸 "내가 확인할 것"을 화면에 남겨 두는 날 수
pub const KEEP_MINE_DAYS: f64 = 3.0;
/// 끝난 일을 jobs 에 잠깐 남겨 화면이 마지막 단계를 보여 줄 시간
pub const KEEP_DONE_SEC: f64 = 8.0;
/// 카드에서 "이런 일은 앞으로 묻지 않기"를 보여도 되는 종류
pub const CARD_ALWAYS: [&str; 7] = ["read_out", "write_shop", "write_work", "command", "web", "tools", "apps"];
pub const FIX_TOPIC: &str = "플롭 고치기";

/// 표의 한 줄. 열 이름으로 꺼낸다.
#[derive(Clone, Debug, Default)]
pub struct Row(pub Map<String, Value>);

impl Row {
    pub fn v(&self, k: &str) -> &Value {
        self.0.get(k).unwrap_or(&Value::Null)
    }
    /// 글. 비었거나 글이 아니면 "".
    pub fn s(&self, k: &str) -> &str {
        st(self.v(k))
    }
    /// 글. 비었으면 None.
    pub fn os(&self, k: &str) -> Option<&str> {
        self.v(k).as_str().filter(|s| !s.is_empty())
    }
    pub fn i(&self, k: &str) -> i64 {
        int(self.v(k))
    }
    /// 번호. NULL 이면 None.
    pub fn oi(&self, k: &str) -> Option<i64> {
        match self.v(k) {
            Value::Null => None,
            v => Some(int(v)),
        }
    }
    pub fn f(&self, k: &str) -> f64 {
        num(self.v(k))
    }
    pub fn of(&self, k: &str) -> Option<f64> {
        match self.v(k) {
            Value::Null => None,
            v => Some(num(v)),
        }
    }
    /// 파이썬의 참·거짓(0, 빈 글, NULL 은 거짓).
    pub fn b(&self, k: &str) -> bool {
        truthy(self.v(k))
    }
    /// JSON 으로 적어 둔 열을 푼다. 비었거나 틀리면 Null.
    pub fn json(&self, k: &str) -> Value {
        match self.v(k) {
            Value::String(s) => parse(s),
            Value::Null => Value::Null,
            v => v.clone(),
        }
    }
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.0.insert(k.to_string(), v.into());
    }
}

pub struct Store {
    conn: ReentrantMutex<Connection>,
    /// 적으려다 못 적고 지나간 스레드(디스크가 가득 찼거나 파일이 잠겼다)
    unsaved: Mutex<HashSet<ThreadId>>,
    pub dir: PathBuf,
    pub bus: Arc<Bus>,
    turn: Mutex<u64>,
    cond: Condvar,
    /// 바깥 알림(토스트, 아이폰 푸시): fn(kind, title, text, extra)
    pub notify_fns: RwLock<Vec<NotifyFn>>,
    /// 내보내기 앞에 묻는다. 맡아 두었다가 다듬어 다시 알릴 것이면 true
    pub notify_hold: RwLock<Option<HoldFn>>,
    /// 끝난 일을 다듬는 조각: 끝내기 앞
    pub finish_pre: RwLock<Vec<FinishPre>>,
    /// 끝난 뒤
    pub finish_post: RwLock<Vec<FinishPost>>,
}

pub type NotifyFn = Arc<dyn Fn(&str, &str, &str, &Value) + Send + Sync>;
pub type HoldFn = Arc<dyn Fn(&str, &str, &str, &Value) -> bool + Send + Sync>;
/// (일 번호, 요약, 파일, 결과 글)을 고칠 수 있다.
pub type FinishPre = Arc<dyn Fn(&Store, i64, &mut Finish) + Send + Sync>;
pub type FinishPost = Arc<dyn Fn(&Store, i64, &Finish) + Send + Sync>;

/// 끝난 일의 결과 한 벌.
#[derive(Clone, Debug, Default)]
pub struct Finish {
    pub summary: Option<String>,
    pub path: Option<String>,
    pub text: Option<String>,
}

const SCHEMA: &str = include_str!("schema.sql");
const INDEXES: &str = include_str!("indexes.sql");

/// 나중에 더해진 열. 옛 저장소를 열 때 없으면 붙인다.
const ADDED: &[(&str, &str, &str)] = &[
    ("talk", "many", "TEXT"),
    ("jobs", "est", "TEXT"),
    ("mine", "job_id", "INTEGER"),
    ("mine", "note", "TEXT"),
    ("mine", "due", "TEXT"),
    ("mine", "kind", "TEXT"),
    ("mine", "detail", "TEXT"),
    ("asks", "sig", "TEXT"),
    ("asks", "cat", "TEXT"),
    ("asks", "why", "TEXT"),
    ("jobs", "engine", "TEXT"),
    ("jobs", "model", "TEXT"),
    ("jobs", "size", "TEXT"),
    ("jobs", "want", "TEXT"),
    ("runs", "engine", "TEXT"),
    ("runs", "model", "TEXT"),
    ("runs", "fail", "TEXT"),
    ("talk", "engine", "TEXT"),
    ("jobs", "need", "TEXT"),
    ("jobs", "pick", "TEXT"),
    ("talk", "why", "TEXT"),
    ("jobs", "lvl", "TEXT"),
    ("jobs", "uses", "TEXT"),
    ("jobs", "rate", "INTEGER"),
    ("jobs", "kind", "TEXT"),
    ("jobs", "parent", "INTEGER"),
    ("jobs", "after", "TEXT"),
    ("jobs", "council", "TEXT"),
    ("asks", "more", "TEXT"),
    ("talk", "att", "TEXT"),
    ("talk", "pics", "TEXT"),
    ("talk", "extra", "TEXT"),
    ("jobs", "talk_id", "INTEGER"),
    ("jobs", "topic", "TEXT"),
    ("done", "topic", "TEXT"),
    ("msgs", "card", "TEXT"),
    ("msgs", "quiet", "INTEGER"),
    ("jobs", "report", "TEXT"),
    ("done", "fresh", "INTEGER"),
    ("msgs", "level", "INTEGER"),
    ("msgs", "nid", "TEXT"),
    ("msgs", "open", "TEXT"),
    ("jobs", "effort", "TEXT"),
    ("jobs", "hold", "TEXT"),
    ("jobs", "finish", "TEXT"),
    ("marks", "model", "TEXT"),
    ("marks", "step", "INTEGER"),
    ("marks", "lv", "INTEGER"),
    ("marks", "feel", "INTEGER"),
    ("jobs", "handoff", "TEXT"),
    ("entries", "sense", "TEXT"),
];

/// SQL 값을 JSON 값으로.
pub(crate) fn to_value(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => {
            use base64::Engine;
            Value::String(base64::engine::general_purpose::STANDARD.encode(b))
        }
    }
}

impl Store {
    pub fn open(path: &Path, bus: Arc<Bus>) -> rusqlite::Result<Store> {
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        let fresh = std::fs::metadata(path).map(|m| m.len() == 0).unwrap_or(true);
        let c = Connection::open(path)?;
        c.busy_timeout(Duration::from_secs(10))?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-16000;")?;
        c.set_prepared_statement_cache_capacity(200);
        c.execute_batch(SCHEMA)?;
        for (table, col, kind) in ADDED {
            add_column(&c, table, col, kind)?;
        }
        c.execute_batch(INDEXES)?;
        // 이 판을 처음 연 시점의 마지막 일 번호만 고정한다. 기존 일과 그 후속 검토의 기록 방식은 바꾸지 않는다.
        c.execute("INSERT OR IGNORE INTO kv(k,v) SELECT 'codex_history_after', CAST(COALESCE(MAX(id),0) AS TEXT) FROM jobs", [])?;
        if fresh {
            c.execute("INSERT OR IGNORE INTO kv(k,v) VALUES('born',?)", [json!(now()).to_string()])?;
        }
        Ok(Store {
            conn: ReentrantMutex::new(c),
            unsaved: Mutex::default(),
            dir,
            bus,
            turn: Mutex::new(0),
            cond: Condvar::new(),
            notify_fns: RwLock::new(vec![]),
            notify_hold: RwLock::new(None),
            finish_pre: RwLock::new(vec![]),
            finish_post: RwLock::new(vec![]),
        })
    }

    pub fn lock(&self) -> ReentrantMutexGuard<'_, Connection> {
        self.conn.lock()
    }

    pub fn try_q<P: Params>(&self, sql: &str, p: P) -> rusqlite::Result<Vec<Row>> {
        let t = std::time::Instant::now();
        let c = self.conn.lock();
        let mut s = c.prepare_cached(sql)?;
        let names: Vec<String> = s.column_names().map(String::from).collect();
        let mut rows = s.query(p)?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            let mut m = Map::new();
            for (i, n) in names.iter().enumerate() {
                m.insert(n.clone(), to_value(r.get_ref(i)?));
            }
            out.push(Row(m));
        }
        if t.elapsed() > Duration::from_secs(3) {
            crate::note!("느린 DB {:.1}초: {}", t.elapsed().as_secs_f64(), head(&one_line(sql), 160));
        }
        Ok(out)
    }

    /// 물음이 틀렸으면(표가 없음 등) 빈 목록을 주고 기록에 남긴다.
    pub fn q<P: Params>(&self, sql: &str, p: P) -> Vec<Row> {
        self.try_q(sql, p).unwrap_or_else(|e| {
            crate::note!("DB 질문이 틀렸어요: {e}: {}", head(&one_line(sql), 160));
            vec![]
        })
    }

    pub fn one<P: Params>(&self, sql: &str, p: P) -> Option<Row> {
        self.q(sql, p).into_iter().next()
    }

    /// 숫자 하나를 묻는다(COUNT, MAX …). 없으면 0.
    pub fn n<P: Params>(&self, sql: &str, p: P) -> i64 {
        self.one(sql, p).and_then(|r| r.0.values().next().map(int)).unwrap_or(0)
    }

    pub fn try_x<P: Params>(&self, sql: &str, p: P) -> rusqlite::Result<usize> {
        let c = self.conn.lock();
        let mut s = c.prepare_cached(sql)?;
        s.execute(p)
    }

    /// 고치기. 바뀐 줄 수를 준다.
    pub fn x<P: Params>(&self, sql: &str, p: P) -> usize {
        self.try_x(sql, p).unwrap_or_else(|e| {
            crate::note!("DB 에 쓰지 못했어요: {e}: {}", head(&one_line(sql), 160));
            use rusqlite::ErrorCode::*;
            if matches!(e.sqlite_error_code(), Some(DiskFull | SystemIoFailure | ReadOnly | CannotOpen | DatabaseBusy)) {
                self.unsaved.lock().insert(std::thread::current().id());
            }
            0
        })
    }

    /// 이 스레드에서 적지 못한 것이 있었나. 묻고 나면 잊는다. 요청에 답하는 쪽이 물어, 사라진 말을 받았다고 답하지 않게 한다.
    pub fn lost(&self) -> bool {
        self.unsaved.lock().remove(&std::thread::current().id())
    }

    /// 넣기. 새 번호를 준다(못 넣었으면 0).
    pub fn ins<P: Params>(&self, sql: &str, p: P) -> i64 {
        let c = self.conn.lock();
        if self.x(sql, p) == 0 {
            return 0;
        }
        c.last_insert_rowid()
    }

    pub fn script(&self, sql: &str) {
        if let Err(e) = self.conn.lock().execute_batch(sql) {
            crate::note!("DB 차림이 틀렸어요: {e}");
        }
    }

    /// 조각이 제 표에 열을 더할 때.
    pub fn add_column(&self, table: &str, col: &str, kind: &str) {
        let _ = add_column(&self.conn.lock(), table, col, kind);
    }

    /// 열마다 값을 고친다: set_cols("jobs", 3, json!({"rate": 1})). 배열·객체는 JSON 글로 적는다.
    pub fn set_cols(&self, table: &str, id: i64, f: &Map<String, Value>, more: &str) -> usize {
        if f.is_empty() {
            return 0;
        }
        let cols = f.keys().map(|k| format!("{k}=?")).collect::<Vec<_>>().join(",");
        let mut vals: Vec<Box<dyn rusqlite::ToSql>> = f.values().map(sql_value).collect();
        vals.push(Box::new(id));
        let refs: Vec<&dyn rusqlite::ToSql> = vals.iter().map(|b| b.as_ref()).collect();
        self.x(&format!("UPDATE {table} SET {cols} WHERE id=?{more}"), refs.as_slice())
    }

    // ---- kv
    pub fn get(&self, k: &str) -> Value {
        self.one("SELECT v FROM kv WHERE k=?", [k]).map(|r| r.json("v")).unwrap_or(Value::Null)
    }

    pub fn set(&self, k: &str, v: impl Into<Value>) {
        self.x("INSERT OR REPLACE INTO kv(k,v) VALUES(?,?)", (k, v.into().to_string()));
    }

    pub fn del(&self, k: &str) {
        self.x("DELETE FROM kv WHERE k=?", [k]);
    }

    // ---- 알리기
    /// 무엇이 바뀌었다: 열린 화면에 새 상태를 보내고, 답을 기다리던 곳을 깨운다.
    pub fn changed(&self) {
        *self.turn.lock() += 1;
        self.cond.notify_all();
        self.bus.dirty();
    }

    /// 지금까지 바뀐 횟수. 지난번과 같으면 그 사이 바뀐 것이 없다.
    pub fn turns(&self) -> u64 {
        *self.turn.lock()
    }

    /// 화면으로 사건 하나를 바로 보낸다(talk, msg, workbench …).
    pub fn emit(&self, event: &str, data: Value) {
        self.bus.push(event, data.to_string());
    }

    /// `check` 가 값을 줄 때까지 기다린다. 끝까지 없으면 None.
    pub fn wait_for<T>(&self, seconds: f64, mut check: impl FnMut() -> Option<T>) -> Option<T> {
        let end = std::time::Instant::now() + Duration::from_secs_f64(seconds.clamp(0.0, 3600.0));
        loop {
            let seen = *self.turn.lock();
            if let Some(v) = check() {
                return Some(v);
            }
            let left = end.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return None;
            }
            let mut g = self.turn.lock();
            if *g == seen {
                self.cond.wait_for(&mut g, left.min(Duration::from_secs(5)));
            }
        }
    }

    /// 바깥 알림 통로로 한 줄 보낸다(통로가 없으면 아무 일도 없음).
    pub fn notify(&self, kind: &str, title: &str, text: &str, extra: Value) {
        let hold = self.notify_hold.read().clone();
        if hold.is_some_and(|held| held(kind, title, text, &extra)) {
            return;
        }
        let fns = self.notify_fns.read().clone();
        for f in fns {
            f(kind, title, text, &extra);
        }
    }
}

fn add_column(c: &Connection, table: &str, col: &str, kind: &str) -> rusqlite::Result<()> {
    let has = c.prepare(&format!("PRAGMA table_info({table})"))?.query_map([], |r| r.get::<_, String>(1))?.any(|n| n.as_deref() == Ok(col));
    if !has {
        c.execute(&format!("ALTER TABLE {table} ADD COLUMN {col} {kind}"), [])?;
    }
    Ok(())
}

/// JSON 값을 SQL 값으로. 배열·객체는 JSON 글로.
pub fn sql_value(v: &Value) -> Box<dyn rusqlite::ToSql> {
    match v {
        Value::Null => Box::new(rusqlite::types::Null),
        Value::Bool(b) => Box::new(*b as i64),
        Value::Number(n) if n.is_i64() || n.is_u64() => Box::new(n.as_i64().unwrap_or(0)),
        Value::Number(n) => Box::new(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => Box::new(s.clone()),
        v => Box::new(v.to_string()),
    }
}

#[test]
fn codex_history_records_the_existing_job_boundary_only_once() {
    let file = crate::temp::data("codex-history").join("jobs.db");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    {
        let old = Connection::open(&file).unwrap();
        old.execute_batch(SCHEMA).unwrap();
        old.execute("INSERT INTO jobs(id,session_id) VALUES(42,'kept')", []).unwrap();
    }
    let reopen = || Store::open(&file, Arc::new(Bus::default())).unwrap();
    {
        let s = reopen();
        assert_eq!(s.get("codex_history_after"), 42);
        assert!(s.add_job(NewJob::default()) > 42);
    }
    let s = reopen();
    assert_eq!(s.get("codex_history_after"), 42);
    assert_eq!(s.job(42).unwrap().s("session_id"), "kept");
}

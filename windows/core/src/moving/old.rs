//! 옛 plop 의 자료 폴더를 찾아 읽기만 한다(server/store.py, server/oldnames.py).
//!
//! SQLite 로 원본을 열면 읽기만 해도 그 폴더에 -shm 을 만들고 잠근다. 켜져 있는 옛 plop 을 건드리지 않게 파일째 베낀 것을 연다.
use crate::prelude::*;
use crate::result::files::real;
use crate::store::to_value;
use crate::{backup, paths};
use rusqlite::Connection;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// 기록 파일의 이름. 새 이름이 먼저다. 뒤의 것을 나눠 적은 까닭은 server/oldnames.py 에 있다
const NAMES: [&str; 2] = ["plop.db", concat!("hu", "b.db")];
/// 베끼는 사이에 원본이 바뀌면 다시 해 보는 수
const TRIES: u32 = 12;
/// 임시로 베껴 두는 자리의 이름 머리
const ROOM: &str = "moving-";

pub struct Old {
    pub dir: PathBuf,
    db: Connection,
    /// 원본이 깨져 백업에서 읽었으면 그 백업을 만든 때
    pub backup: Option<f64>,
    // 윈도우는 열린 파일을 지우지 못한다. db 가 먼저 닫히게 뒤에 둔다
    room: Room,
}

/// 읽은 줄의 수와, 깨져서 읽지 못하고 건너뛴 번호의 수.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub read: usize,
    pub lost: usize,
}

/// 새 자료 폴더 안에 잠깐 두는 자리. 남의 눈에 띄는 임시 폴더에 기록을 풀지 않는다.
pub struct Room(PathBuf);

impl Room {
    fn new() -> io::Result<Room> {
        let data = conf::data();
        let left = |e: &fs::DirEntry| e.file_name().to_string_lossy().starts_with(ROOM);
        fs::read_dir(&data).into_iter().flatten().flatten().filter(left).for_each(|e| drop(fs::remove_dir_all(e.path()))); // 앞서 끊긴 것
        let at = data.join(format!("{ROOM}{}", token(8)));
        fs::create_dir_all(&at)?;
        Ok(Room(at))
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------- 자리 찾기
fn record(dir: &Path) -> Option<PathBuf> {
    NAMES.iter().map(|n| dir.join(n)).find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
}

/// 고른 폴더에서 옛 자료가 있는 자리. 그 위의 폴더를 골라도 찾는다.
pub fn find(given: &str) -> Result<PathBuf, String> {
    let given = given.trim();
    if given.is_empty() {
        return Err("이전 plop 의 자료 폴더를 알려 주세요.".into());
    }
    if paths::away(given) {
        return Err("네트워크 폴더에서는 가져오지 않아요. 이 컴퓨터의 폴더를 알려 주세요.".into());
    }
    let top = given.strip_prefix("~/").map(|rest| conf::home().join(rest)).unwrap_or_else(|| given.into());
    let saved = |d: &PathBuf| record(d).is_some() || (d.join("backups").is_dir() && d.join("config.json").is_file());
    let hit = [top.clone(), top.join("data"), top.join("server").join("data")].into_iter().find(saved);
    let dir = hit.and_then(|d| real(&d)).ok_or("그 폴더에서 이전 plop 의 기록을 찾지 못했어요. plop.db 가 든 자료 폴더를 알려 주세요.")?;
    if real(&conf::data()).is_some_and(|here| here == dir) {
        return Err("지금 쓰는 자료 폴더예요. 이전 plop 의 자료 폴더를 알려 주세요.".into());
    }
    Ok(dir)
}

/// 옛 plop 이 켜져 있나. 켤 때 적어 두는 포트에 누가 있는지만 본다(자물쇠 파일은 건드리지 않는다). mine 은 새 plop 의 포트.
pub fn awake(dir: &Path, mine: u16) -> bool {
    let port = fs::read_to_string(dir.join("port")).ok().and_then(|s| s.trim().parse::<u16>().ok()).filter(|p| *p != 0 && *p != mine);
    port.is_some_and(|p| std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(400)).is_ok())
}

// ---------------------------------------------------------------- 베끼기
fn wal(db: &Path) -> PathBuf {
    PathBuf::from(format!("{}-wal", db.display()))
}

/// 원본이 그사이 바뀌었는지 견줄 것: 고친 때와 크기, 그리고 -wal 을 처음부터 다시 쓰면 달라지는 머리.
type Stamp = (Option<SystemTime>, u64, Vec<u8>);

fn stamp(db: &Path) -> io::Result<Stamp> {
    let m = db.metadata()?;
    let mut head = vec![];
    if let Ok(f) = File::open(wal(db)) {
        f.take(32).read_to_end(&mut head)?;
    }
    Ok((m.modified().ok(), m.len(), head))
}

/// 파일 둘을 그대로 베낀다. 새로 적는 것은 -wal 의 끝에 붙어, 덜 베낀 끝은 SQLite 가 알아서 버린다.
/// 옛 plop 이 그사이 -wal 을 본 파일에 옮겨 적었으면 둘이 어긋나므로 다시 베낀다.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let fail = |e: io::Error| format!("이전 기록을 복사하지 못했어요: {e}");
    for n in 0..TRIES {
        std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 250 }));
        let before = stamp(from).map_err(fail)?;
        fs::copy(from, to).map_err(fail)?;
        match fs::copy(wal(from), wal(to)) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => drop(fs::remove_file(wal(to))),
            Err(e) => return Err(fail(e)),
        }
        if stamp(from).map_err(fail)? == before {
            return Ok(());
        }
    }
    Err("이전 plop 이 사용 중이라 기록을 복사하지 못했어요. 이전 plop 을 종료하고 다시 해 주세요.".into())
}

/// 베낀 것을 연다. plop 의 기록이 아니면 None.
fn open(copy: &Path) -> Option<Connection> {
    let db = Connection::open(copy).ok()?;
    // 차림표의 일부가 깨졌어도 성한 표는 읽게. 베낀 것이라 고쳐질 걱정이 없다
    db.execute_batch("PRAGMA writable_schema=ON").ok()?;
    let known = "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('jobs','talk','kv')";
    db.query_row(known, [], |r| r.get::<_, i64>(0)).ok().filter(|n| *n == 3)?;
    Some(db)
}

impl Old {
    pub fn open(dir: PathBuf) -> Result<Old, String> {
        let room = Room::new().map_err(|e| format!("새 자료 폴더에 저장하지 못했어요: {e}"))?;
        let to = room.at("old.db");
        if let Some(from) = record(&dir) {
            copy(&from, &to)?;
            if let Some(db) = open(&to) {
                return Ok(Old { dir, db, backup: None, room });
            }
            let _ = fs::remove_file(wal(&to));
        }
        let at = backup::rescue_from(&dir.join("backups"), &NAMES, &to, |p| open(p).is_some());
        match at.zip(open(&to)) {
            Some((at, db)) => Ok(Old { dir, db, backup: Some(at), room }),
            None => Err("이전 기록이 손상되어 열지 못했고, 사용할 수 있는 백업도 없어요.".into()),
        }
    }

    pub fn room(&self) -> &Room {
        &self.room
    }

    pub fn has(&self, table: &str) -> bool {
        self.db.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?", [table], |_| Ok(())).is_ok()
    }

    /// 줄이 든 표의 이름.
    pub fn tables(&self) -> Vec<String> {
        let sql = "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name";
        let all: Vec<String> = self.db.prepare(sql).and_then(|mut s| s.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
        all.into_iter().filter(|t| self.n(&format!("SELECT EXISTS (SELECT 1 FROM \"{}\")", t.replace('"', ""))) == 1).collect()
    }

    /// 표를 처음부터 끝까지 한 줄씩 건넨다. 깨진 자리는 건너뛴다. 없는 표면 읽은 것도 없다.
    pub fn rows(&self, table: &str, mut each: impl FnMut(Row) -> Result<(), String>) -> Result<Tally, String> {
        let mut t = Tally::default();
        let sql = format!("SELECT rowid,* FROM {table} WHERE rowid>? ORDER BY rowid");
        let Some(mut s) = self.has(table).then(|| self.db.prepare(&sql).ok()).flatten() else { return Ok(t) };
        let names: Vec<String> = s.column_names().skip(1).map(str::to_string).collect();
        let mut after = 0;
        loop {
            let mut rows = s.query([after]).map_err(|e| e.to_string())?;
            let broken = loop {
                match rows.next() {
                    Ok(Some(r)) => {
                        let mut row = Row::default();
                        for (i, n) in names.iter().enumerate() {
                            row.set(n, r.get_ref(i + 1).map(to_value).unwrap_or(Value::Null));
                        }
                        after = r.get(0).map_err(|e| e.to_string())?;
                        t.read += 1;
                        each(row)?;
                    }
                    Ok(None) => break false,
                    Err(_) => break true,
                }
            };
            drop(rows);
            if !broken {
                return Ok(t);
            }
            let Some(next) = self.past(table, after) else {
                let end = self.n(&format!("SELECT MAX(seq) FROM sqlite_sequence WHERE name='{table}'"));
                t.lost += (end - after).max(1) as usize;
                return Ok(t);
            };
            t.lost += (next - after) as usize;
            after = next;
        }
    }

    /// after 다음 줄을 읽을 수 있나(더 없으면 읽은 것으로 친다).
    fn reads(&self, table: &str, after: i64) -> bool {
        let sql = format!("SELECT * FROM {table} WHERE rowid>? ORDER BY rowid LIMIT 1");
        self.db.prepare_cached(&sql).and_then(|mut s| s.query([after])?.next().map(|_| ())).is_ok()
    }

    /// 깨진 자리를 지나 다시 읽히는 첫 번호. 끝까지 깨졌으면 None.
    fn past(&self, table: &str, after: i64) -> Option<i64> {
        const FAR: i64 = 1 << 40;
        let (mut bad, mut leap) = (after, 1);
        let mut good = loop {
            let at = bad + leap;
            if self.reads(table, at) {
                break at;
            }
            (bad, leap) = (at, leap * 2);
            if leap > FAR {
                return None;
            }
        };
        while good - bad > 1 {
            let mid = bad + (good - bad) / 2;
            if self.reads(table, mid) {
                good = mid;
            } else {
                bad = mid;
            }
        }
        Some(good)
    }

    /// kv 표의 값 하나.
    pub fn get(&self, k: &str) -> Value {
        self.db.query_row("SELECT v FROM kv WHERE k=?", [k], |r| r.get::<_, String>(0)).map(|s| parse(&s)).unwrap_or(Value::Null)
    }

    /// 숫자 하나를 묻는다. 없거나 못 읽으면 0.
    pub fn n(&self, sql: &str) -> i64 {
        self.db.query_row(sql, [], |r| r.get_ref(0).map(|v| int(&to_value(v)))).unwrap_or(0)
    }
}

//! 받은 데이터베이스(sqlite)에서 표마다 줄 수와 짜임, 앞의 다섯 줄을 뽑는다. 원본에는 아무것도 쓰지 않는다.
use crate::util::cut;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

const TABLES: usize = 80;
const ROWS: usize = 5;
const SECS: u64 = 20;

fn told(v: ValueRef<'_>) -> String {
    match v {
        ValueRef::Null => String::new(),
        ValueRef::Integer(n) => n.to_string(),
        ValueRef::Real(n) => n.to_string(),
        ValueRef::Text(t) => cut(&String::from_utf8_lossy(t), 200),
        ValueRef::Blob(b) => format!("({}바이트)", b.len()),
    }
}

fn table(con: &Connection, name: &str, made: &str) -> String {
    let name_in = format!("\"{}\"", name.replace('"', "\"\""));
    let rows = || -> rusqlite::Result<(i64, String)> {
        let n = con.query_row(&format!("SELECT COUNT(*) FROM {name_in}"), [], |r| r.get(0))?;
        let mut ask = con.prepare(&format!("SELECT * FROM {name_in} LIMIT {ROWS}"))?;
        let mut lines = vec![ask.column_names().collect::<Vec<_>>().join("\t")];
        let wide = ask.column_count();
        let mut got = ask.query([])?;
        while let Some(r) = got.next()? {
            lines.push((0..wide).map(|i| r.get_ref(i).map(told).unwrap_or_default()).collect::<Vec<_>>().join("\t"));
        }
        Ok((n, lines.join("\n")))
    };
    let (n, said) = rows().map_or_else(|e| ("?".into(), e.to_string()), |(n, l)| (n.to_string(), l));
    format!("[표 {name}] {n}줄\n{made}\n{said}")
}

pub(super) fn text(path: &Path) -> Option<String> {
    let at = url::Url::from_file_path(path).ok()?;
    let how = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let con = Connection::open_with_flags(format!("{at}?mode=ro&immutable=1"), how).ok()?;
    let (stop, (done, end)) = (con.get_interrupt_handle(), channel::<()>());
    std::thread::spawn(move || {
        // 큰 표를 세느라 오래 걸리면 거기서 그만둔다. 남은 표도 곧바로 멎는다
        let mut limit = Duration::from_secs(SECS);
        while end.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
            stop.interrupt();
            limit = Duration::from_millis(50);
        }
    });
    let mut ask = con.prepare("SELECT name, coalesce(sql, '') FROM sqlite_master WHERE type='table' ORDER BY name").ok()?;
    let all = ask.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()?;
    let out: Vec<String> = all.flatten().take(TABLES).map(|(name, made)| table(&con, &name, &made)).collect();
    drop(done);
    (!out.is_empty()).then(|| out.join("\n\n"))
}

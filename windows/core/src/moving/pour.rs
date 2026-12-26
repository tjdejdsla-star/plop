//! 다 채운 기록을 진짜 기록에 한 번에 붓는다. 표를 비우고 넣는 것까지 한 덩어리라, 중간에 멈추면 있던 그대로다.
use super::tables;
use crate::prelude::*;
use rusqlite::Connection;
use std::path::Path;

/// 언제 어디서 가져왔고 그때 무엇을 적었나(kv)
pub const MARK: &str = "moved_in";
/// 사람이 새로 만들거나 고치면 달라지는 것. 처음 켠 plop 이 스스로 두는 하루 정리 예약은 치지 않는다
const TOUCHED: [(&str, &str, &str); 8] = [
    ("맡긴 일", "jobs", "id,status,title,rate,topic"),
    ("대화", "talk", "id,text"),
    ("스레드", "threads", "id,project,title,state,pinned,archived_at,deleted_at"),
    ("메모", "memos", "id,state,title,body"),
    ("내가 할 일", "mine", "id,title,status"),
    ("예약", "(SELECT * FROM sched WHERE IFNULL(src,'')!='plop')", "id,text,rule,status"),
    ("프로젝트", "projects", "name,about,body,state"),
    ("지운 메모", "trash_memos", "id"),
];

/// 표마다 (줄 수, 지문).
fn prints(s: &Store) -> Vec<(&'static str, i64, String)> {
    let one = |(what, table, cols): (&'static str, &str, &str)| {
        let all = s.try_q(&format!("SELECT {cols} FROM {table} ORDER BY 1"), []).unwrap_or_default();
        let text: String = all.iter().map(|r| json!(r.0).to_string()).collect();
        (what, all.len() as i64, head(&sha256_hex(text.as_bytes()), 16))
    };
    TOUCHED.into_iter().map(one).collect()
}

/// 새 plop 에 있는 기록을 잃게 되면 그 까닭. 비었거나 앞서 가져온 그대로면 None.
pub fn used(s: &Store, was: &Value) -> Option<String> {
    let now = prints(s);
    let here: Vec<&(&str, i64, String)> = now.iter().filter(|(what, n, print)| *n > 0 && was["prints"][*what] != json!(print)).collect();
    let gone = now.iter().any(|(what, n, _)| *n == 0 && was["counts"][*what].as_i64().is_some_and(|w| w > 0));
    if here.is_empty() && !gone {
        return None;
    }
    let list = here.iter().map(|(what, n, _)| format!("{what} {n}개")).collect::<Vec<_>>().join(", ");
    Some(if was.is_null() {
        format!("이 plop 에 이미 기록이 있어요({list}). 가져오면 그 자리에 옛 기록이 들어가요. 그래도 하려면 바꾸기를 골라 주세요. 있던 기록은 backups 폴더에 따로 남겨요.")
    } else {
        "가져온 뒤에 여기서 바뀐 것이 있어요. 다시 가져오면 처음 가져온 때로 돌아가요. 그래도 하려면 바꾸기를 골라 주세요. 있던 기록은 backups 폴더에 따로 남겨요.".into()
    })
}

fn columns(db: &Connection, schema: &str, table: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare(&format!("PRAGMA {schema}.table_info({table})"))?.query_map([], |r| r.get(1))?.collect()
}

/// 켜져 있는 plop 이 지금 답하거나 하는 것이 있으면 붓지 않는다. 그 답은 번호로 적혀서, 붓고 나면 번호가 같은 옛 기록을 덮는다.
pub fn quiet(s: &Store) -> Result<(), Bad> {
    const BUSY: &str = "SELECT 1 AS n FROM talk WHERE done=0 UNION ALL SELECT 1 FROM jobs WHERE status IN ('planning','running') LIMIT 1";
    if s.one(BUSY, []).is_some() {
        return bad(409, "지금 답하거나 하는 일이 있어요. 끝나거나 멈춘 뒤에 다시 해 주세요.");
    }
    Ok(())
}

/// from 에 다 채운 기록을 s 에 붓는다. mark 는 kv 에 남길 것, shelf 는 있던 기록을 따로 남길 폴더, live 는 s 를 쓰는 plop 이 켜져 있는가.
pub fn into(from: &Path, s: &Store, mut mark: Value, shelf: Option<&Path>, live: bool) -> Result<(), Bad> {
    let why = |e: rusqlite::Error| Bad::new(507, format!("새 기록에 적지 못했어요: {e}. 디스크에 남은 곳이 있는지 확인한 뒤 다시 해 주세요."));
    tables::ready(s);
    let db = s.lock();
    if live {
        quiet(s)?; // 자물쇠를 쥔 채로 한 번 더. 이 뒤에 온 말은 새 번호를 받는다
    }
    if let Some(shelf) = shelf {
        put_aside(&db, shelf).map_err(why)?;
    }
    db.execute("ATTACH ? AS moved", [from.to_string_lossy()]).map_err(why)?;
    let done = db.execute_batch("BEGIN IMMEDIATE").and_then(|()| fill(&db)).map(|()| {
        let now = prints(s);
        mark["prints"] = now.iter().map(|(what, _, print)| (what.to_string(), json!(print))).collect::<Map<_, _>>().into();
        mark["counts"] = now.iter().map(|(what, n, _)| (what.to_string(), json!(n))).collect::<Map<_, _>>().into();
        s.set(MARK, mark);
    });
    let done = done.and_then(|()| db.execute_batch("COMMIT"));
    if done.is_err() {
        let _ = db.execute_batch("ROLLBACK");
    }
    let _ = db.execute_batch("DETACH moved");
    done.map_err(why)
}

fn fill(db: &Connection) -> rusqlite::Result<()> {
    for t in tables::names() {
        let here = columns(db, "main", t)?;
        let cols = columns(db, "moved", t)?.into_iter().filter(|c| here.contains(c)).collect::<Vec<_>>().join(",");
        db.execute_batch(&format!("DELETE FROM main.{t}; INSERT INTO main.{t}({cols}) SELECT {cols} FROM moved.{t} ORDER BY rowid"))?;
    }
    // 이름에 번호가 든 것(ship:3, later:3)은 여기서 먼저 하던 일의 것이라, 두면 번호가 같은 옛 일에 붙는다.
    // 두 plop 이 한동안 함께 켜져 있어도 일의 번호가 겹치지 않게 띄운다. 결과 파일과 가지의 이름에 번호가 들어간다
    db.execute_batch(
        "DELETE FROM main.kv WHERE k GLOB '*:[0-9]*';
         INSERT OR REPLACE INTO main.kv(k,v) SELECT k,v FROM moved.kv;
         DELETE FROM main.kv WHERE k='born' AND NOT EXISTS (SELECT 1 FROM moved.kv WHERE k='born');
         UPDATE main.sqlite_sequence SET seq=MAX(seq,((SELECT IFNULL(MAX(id),0) FROM main.jobs)/1000+2)*1000) WHERE name='jobs'",
    )
}

/// 있던 기록을 통째로 따로 남긴다.
fn put_aside(db: &Connection, shelf: &Path) -> rusqlite::Result<()> {
    let _ = std::fs::create_dir_all(shelf);
    db.execute("VACUUM INTO ?", [shelf.join("plop.db").to_string_lossy()]).map(|_| ())
}

//! 지우기와 되살리기(server/memo.py delete·undelete·trash_purge). 바로 없애지 않고 '최근 삭제된 항목'에 30일 둔다. 그 목록과 완전히 지우기는 threads/trash.rs 가 맡는다.
use super::table::{self, State};
use super::{ask, card, desk, remind};
use crate::prelude::*;
use crate::threads;

const DAYS: i64 = 30;

/// 지우고 그 메모를 준다.
fn away(app: &A, id: i64) -> Option<Row> {
    let s = &app.store;
    let _one = s.lock();
    remind::drop(s, &table::row(s, id)?);
    let m = table::row(s, id)?;
    if State::of(&m) == State::Out {
        ask::hide_thread(s, m.oi("out_thread"));
    }
    let row = Value::Object(m.0.clone()).to_string();
    s.x("INSERT OR REPLACE INTO trash_memos(id,row,title,kind,deleted_at) VALUES(?,?,?,?,?)", (id, row, m.s("title"), m.s("kind"), now()));
    s.x("DELETE FROM memos WHERE id=?", [id]);
    Some(m)
}

pub fn delete(app: &A, id: i64) -> Result<Value, Bad> {
    let m = away(app, id).ok_or(Bad::new(404, "그런 메모는 없어요."))?;
    threads::touched(app);
    Ok(json!({"ok": true, "id": id, "title": m.s("title"), "until": now() + (DAYS * 86400) as f64,
        "say": format!("최근 삭제된 항목으로 옮겼어요. {DAYS}일 안에는 되살릴 수 있어요.")}))
}

/// 보관한 것을 모두 지운다.
pub fn clear(app: &A, state: &str) -> Result<Value, Bad> {
    if state != "folded" {
        return bad(400, "보관한 메모만 한꺼번에 지울 수 있어요.");
    }
    let ids = app.store.q("SELECT id FROM memos WHERE state='folded'", []);
    let n = ids.iter().filter(|r| away(app, r.i("id")).is_some()).count();
    threads::touched(app);
    Ok(json!({"ok": true, "n": n, "say": if n == 0 { "지울 메모가 없어요.".into() } else { format!("{n}개를 지웠어요.") }}))
}

/// 되살린다. 꺼내 묻던 것은 담아 둠으로 돌아온다.
pub fn undelete(app: &A, id: i64) -> Result<Value, Bad> {
    let s = &app.store;
    let new = {
        let _one = s.lock();
        let Some(kept) = s.one("SELECT row FROM trash_memos WHERE id=?", [id]) else { return bad(404, "최근 삭제된 항목에 없어요.") };
        let mut m = kept.json("row").as_object().cloned().unwrap_or_default();
        let cols: Vec<String> = s.q("SELECT name FROM pragma_table_info('memos')", []).iter().map(|r| r.s("name").to_string()).collect();
        m.retain(|k, _| k != "id" && cols.contains(k)); // 다른 판에서 지운 것이면 없는 칸이 있다
        if m.get("state").is_some_and(|v| v == "out") {
            m.insert("state".into(), json!("kept"));
        }
        for (k, v) in [("out_thread", Value::Null), ("fresh", json!(0)), ("remind", Value::Null), ("updated", json!(now()))] {
            m.insert(k.into(), v);
        }
        // 그 번호를 새 메모가 쓰고 있으면 새 번호로
        let taken = table::row(s, id).is_some();
        let new = if taken { s.ins("INSERT INTO memos(title) VALUES('')", []) } else { s.ins("INSERT INTO memos(id) VALUES(?)", [id]) };
        s.set_cols("memos", new, &m, "");
        s.x("DELETE FROM trash_memos WHERE id=?", [id]);
        new
    };
    table::log(s, new, "되살리셨어요.");
    threads::touched(app);
    desk::poke(app);
    let item = table::row(s, new).map(|m| card::public(s, &m, false));
    Ok(json!({"ok": true, "id": new, "item": item, "say": "되살렸어요."}))
}

/// 30일이 지난 것은 없앤다. 붙인 파일은 작업 폴더에 그대로 둔다.
pub fn sweep(s: &Store) {
    if s.x("DELETE FROM trash_memos WHERE deleted_at<?", [now() - (DAYS * 86400) as f64]) > 0 {
        s.changed();
    }
}

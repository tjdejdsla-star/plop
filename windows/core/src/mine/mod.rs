//! 내가 확인할 것(server/server.py 의 /mine): 끝난 일이 남긴 확인 부탁을 확인했다고 하거나, 제목을 고치거나, 거둔다.
use crate::prelude::*;
use crate::turn;
use crate::work::finish;

/// "m12"나 "12"의 확인할 것. 다른 데로 옮긴 것은 찾지 못한 것으로 본다.
fn found(s: &Store, name: &str) -> Result<i64, Bad> {
    let id = name.strip_prefix('m').unwrap_or(name).parse::<i64>().unwrap_or(0);
    let row = s.one("SELECT id FROM mine WHERE id=? AND status!='handed'", [id]);
    row.map(|r| r.i("id")).ok_or_else(|| Bad::new(404, "확인할 것을 찾지 못했어요."))
}

/// 제목은 여든 글자까지. 빈 제목으로는 바꾸지 않는다.
fn rename(s: &Store, id: i64, title: &str) -> Res {
    let title = head(title.trim(), 80);
    if title.is_empty() {
        return bad(400, "제목을 적어 주세요.");
    }
    s.x("UPDATE mine SET title=? WHERE id=?", (title, id));
    s.changed();
    ok()
}

fn check(app: &A, rq: &Rq) -> Res {
    let id = found(&app.store, rq.s(0))?;
    let body = rq.json()?;
    if let Some(title) = body["title"].as_str() {
        return rename(&app.store, id, title);
    }
    let Some(done) = body["done"].as_bool() else {
        return bad(400, "done 은 true 또는 false 여야 해요.");
    };
    if done {
        liked(app, id)?;
    }
    app.store.set_mine(id, done);
    sync_draft(&app.store, id, done);
    if done {
        looked(app, id);
    }
    ok()
}

/// 확인하지 않고 거둔다. 목록에서만 빠지고 기록은 남는다.
fn let_go(app: &A, rq: &Rq) -> Res {
    let id = found(&app.store, rq.s(0))?;
    app.store.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (now(), id));
    app.store.changed();
    sync_draft(&app.store, id, true);
    looked(app, id);
    ok()
}

/// 시안 고르기 확인 줄을 닫거나 되살리면 스레드의 내 차례 카드도 같이 맞춘다.
fn sync_draft(s: &Store, id: i64, closed: bool) {
    let Some(r) = s.one("SELECT title, job_id FROM mine WHERE id=?", [id]) else { return };
    if r.s("title") == crate::drafts::PICK_TITLE {
        if let Some(job) = r.oi("job_id") {
            turn::close::set(s, &format!("job:{job}"), closed);
        }
    }
}

fn looked(app: &A, id: i64) {
    turn::looked(&app.store, app.store.one("SELECT job_id FROM mine WHERE id=?", [id]).and_then(|r| r.oi("job_id")));
}

/// 완주가 봐 달라고 남긴 것을 보고 끝냈다고 하셨으면 그 기준도 통과다.
fn liked(app: &A, id: i64) -> Result<(), Bad> {
    if let Some(job) = app.store.one("SELECT job_id FROM mine WHERE id=? AND kind='check'", [id]).and_then(|r| r.oi("job_id")) {
        finish::fine(app, job)?;
    }
    Ok(())
}

pub const PIECE: Piece = Piece {
    name: "mine",
    routes: |r| {
        r.post("/mine/{s}", check);
        r.post("/mine/{s}/drop", let_go);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn both_names_lead_to_the_same_line() {
        let s = memory_store();
        let id = s.add_mine("시안 고르기", None, None, None);
        assert_eq!((found(&s, &format!("m{id}")).unwrap(), found(&s, &id.to_string()).unwrap()), (id, id));
        for (due, want) in [("2026-10-20", json!("2026-10-20")), (r#"{"day":"2026-10-20","time":"15:00"}"#, json!("2026-10-20 15:00")), ("", Value::Null)] {
            s.x("UPDATE mine SET due=? WHERE id=?", (due, id));
            assert_eq!(s.mine_list()[0]["due"], want);
        }
        assert!(rename(&s, id, " 간판 고르기 ").is_ok() && rename(&s, id, "  ").is_err());
        assert_eq!(s.one("SELECT title FROM mine WHERE id=?", [id]).unwrap().s("title"), "간판 고르기");
        s.x("UPDATE mine SET status='handed' WHERE id=?", [id]);
        assert_eq!(found(&s, &id.to_string()).unwrap_err().code, 404);
        assert_eq!(found(&s, "문서").unwrap_err().code, 404);
    }
}

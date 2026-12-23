//! 내가 확인할 것(server/server.py 의 /mine): 끝난 일이 남긴 확인 부탁을 확인했다고 하거나 거둔다.
use crate::prelude::*;
use crate::turn;

/// "m12"나 "12"의 확인할 것. 다른 데로 옮긴 것은 찾지 못한 것으로 본다.
fn found(s: &Store, name: &str) -> Result<i64, Bad> {
    let id = name.strip_prefix('m').unwrap_or(name).parse::<i64>().unwrap_or(0);
    let row = s.one("SELECT id FROM mine WHERE id=? AND status!='handed'", [id]);
    row.map(|r| r.i("id")).ok_or_else(|| Bad::new(404, "확인할 것을 찾지 못했어요."))
}

fn check(app: &A, rq: &Rq) -> Res {
    let id = found(&app.store, rq.s(0))?;
    let Some(done) = rq.json()?["done"].as_bool() else {
        return bad(400, "done 은 true 또는 false 여야 해요.");
    };
    app.store.set_mine(id, done);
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
    looked(app, id);
    ok()
}

fn looked(app: &A, id: i64) {
    turn::looked(&app.store, app.store.one("SELECT job_id FROM mine WHERE id=?", [id]).and_then(|r| r.oi("job_id")));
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
        s.x("UPDATE mine SET status='handed' WHERE id=?", [id]);
        assert_eq!(found(&s, &id.to_string()).unwrap_err().code, 404);
        assert_eq!(found(&s, "문서").unwrap_err().code, 404);
    }
}

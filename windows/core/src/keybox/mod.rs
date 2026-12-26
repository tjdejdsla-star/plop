//! 키 보관소(server/keybox.py, keylend.py): API 키를 맡아 두고 일 AI 에게 빌려준다.
//!
//! AI 는 진짜 키를 보지 못한다. 일마다 그 일에만 통하는 표를 주고, plop 이 정해 둔 곳으로만 진짜 키를 끼워 보낸다.
//! 처음 쓸 때 허락 카드로 묻는다. 값을 다시 보여 주는 길은 없다.
mod door;
mod lend;
mod probe;
mod shelf;
#[cfg(test)]
mod tests;

use crate::http::Peer;
use crate::prelude::*;

pub use lend::{env, note as prompt};
pub use shelf::{put, value};

/// 넣고 빼고 바꾸는 것은 이 PC 에서만. 시험은 값이 나가지 않아 폰에서도 한다.
fn can_write(rq: &Rq) -> bool {
    matches!(rq.from, Peer::Local(_))
}

fn list(app: &A, rq: &Rq) -> Value {
    let s = &app.store;
    let row = |(name, k): (&String, &shelf::Key)| {
        let mut v = k.show(name);
        if let (Some(v), Value::Object(more)) = (v.as_object_mut(), lend::stats(s, name, k)) {
            v.extend(more);
        }
        v
    };
    let keys: Vec<Value> = shelf::all(s).iter().map(row).collect();
    json!({"keys": keys, "old_waiting": [], "old_left": [], "plain": [], "store": "credentials", "helper": true, "locked": false, "can_write": can_write(rq)})
}

fn act(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let action = st(&d["action"]);
    if action != "test" && !can_write(rq) {
        return bad(403, pc!("키 맡기기와 빼기는 PC 에서 해 주세요."));
    }
    let mut out = match action {
        "test" => json!({"ok": true, "test": probe::test(app, st(&d["name"]))?}),
        "put" => json!({"ok": true, "key": shelf::put(s, &d)?}),
        "remove" => shelf::remove(s, st(&d["name"])).map(|()| json!({"ok": true}))?,
        "hosts" | "policy" => json!({"ok": true, "key": shelf::policy(s, &d)?}),
        _ => return bad(400, "action 은 put, remove, policy, test 가운데 하나여야 해요."),
    };
    s.changed();
    if let (Some(o), Value::Object(all)) = (out.as_object_mut(), list(app, rq)) {
        o.extend(all);
    }
    Ok(out.into())
}

pub const PIECE: Piece = Piece {
    name: "keybox",
    also: &[("keylend", 1)],
    routes: |r| {
        r.get("/keybox", |app, rq| Ok(list(app, rq).into()));
        r.post("/keybox", act);
        r.get("/internal/keybox/page", |_, rq| crate::web::page(rq, "keys.html"));
        for method in ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            r.add(method, "/keybox/use/{*}", door::serve);
        }
    },
    start: |app| app.store.script(lend::TABLE),
    finished: |app, j, _| lend::end(app, j.i("id")),
    ..Piece::NONE
};

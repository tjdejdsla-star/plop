//! 스레드 고치기(server/lineopt.py, jobctl.py, flow.py): 이름, 고정, 보관, 메모, 옮기기, 읽음, 미루기, 되돌리기, 여러 개 한꺼번에.
use super::card::must;
use super::text::plain;
use super::{place, touched, trash};
use crate::prelude::*;

const TITLE_MAX: usize = 40;
const MEMO_MAX: usize = 500;
const BULK_MAX: usize = 200;

/// 제목을 바꾼다. 사람이 지은 제목은 plop 이 바꾸지 않는다. 앞 제목은 old_title 에 남는다.
pub fn set_title(s: &Store, thread: i64, title: &str, by_user: bool) -> bool {
    let title = plain(title, Some(TITLE_MAX));
    let Some(t) = super::card::row(s, thread).filter(|_| !title.is_empty()) else { return false };
    if !by_user && t.s("title_by") == "user" {
        return false;
    }
    let by = if by_user { "user" } else { "auto" };
    if t.s("title") == title {
        return by_user && s.x("UPDATE threads SET title_by=? WHERE id=?", (by, thread)) > 0;
    }
    s.x("UPDATE threads SET old_title=title, title=?, title_by=? WHERE id=?", (title, by, thread)) > 0
}

pub fn pin(s: &Store, thread: i64, on: bool) -> Result<(), Bad> {
    must(s, thread)?;
    s.x("UPDATE threads SET pinned=? WHERE id=?", (on.then(now), thread));
    Ok(())
}

/// 보관: 일과 기록은 그대로 두고 목록에서만 뺀다.
pub fn archive(s: &Store, thread: i64, on: bool) -> Result<(), Bad> {
    if on && must(s, thread)?.b("deleted_at") {
        return bad(400, "지운 줄은 보관할 수 없어요.");
    }
    must(s, thread)?;
    s.x("UPDATE threads SET archived_at=? WHERE id=?", (on.then(now), thread));
    Ok(())
}

/// 그 스레드의 새 결과를 모두 읽음으로. 읽음으로 바뀐 일 번호를 준다.
pub fn seen(s: &Store, thread: i64) -> Vec<i64> {
    let at = now();
    let fresh = s.q("SELECT DISTINCT i.ref FROM thread_items i JOIN done d ON d.job_id=i.ref AND d.fresh=1 WHERE i.kind='job' AND i.thread=?", [thread]);
    let ids: Vec<i64> = fresh.iter().map(|r| r.i("ref")).collect();
    ids.iter().for_each(|id| {
        s.done_seen(*id);
    });
    s.x("UPDATE threads SET seen_at=? WHERE id=?", (at, thread));
    ids
}

/// 마지막 결과를 다시 새 결과로.
fn unseen(s: &Store, thread: i64) {
    let last = "SELECT MAX(d.id) FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id WHERE i.thread=?";
    s.x(&format!("UPDATE done SET fresh=1 WHERE id=({last})"), [thread]);
    s.x("UPDATE threads SET seen_at=NULL WHERE id=?", [thread]);
}

fn on(d: &Value) -> bool {
    d["on"] != false
}

fn r_pin(app: &A, rq: &Rq) -> Res {
    let (id, on) = (rq.n(0), on(&rq.json()?));
    pin(&app.store, id, on)?;
    touched(app);
    Ok(json!({"ok": true, "id": id, "pinned": on}).into())
}

fn r_archive(app: &A, rq: &Rq) -> Res {
    let (id, on) = (rq.n(0), on(&rq.json()?));
    archive(&app.store, id, on)?;
    touched(app);
    Ok(json!({"ok": true, "id": id, "archived": on}).into())
}

fn r_memo(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    must(&app.store, id)?;
    let memo = Some(head(&one_line(st(&rq.json()?["text"])), MEMO_MAX)).filter(|m| !m.is_empty());
    app.store.x("UPDATE threads SET memo=? WHERE id=?", (&memo, id));
    touched(app);
    Ok(json!({"ok": true, "id": id, "memo": memo}).into())
}

fn r_rename(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    must(&app.store, id)?;
    let title = plain(st(&rq.json()?["title"]), Some(TITLE_MAX));
    if title.is_empty() {
        return bad(400, "이름이 비어 있어요.");
    }
    set_title(&app.store, id, &title, true);
    touched(app);
    Ok(json!({"ok": true, "id": id, "title": title, "title_by": "user"}).into())
}

fn r_move(app: &A, rq: &Rq) -> Res {
    let t = must(&app.store, rq.n(0))?;
    let to = place::move_to(&app.store, &t, st(&rq.json()?["project"]));
    touched(app);
    Ok(json!({"ok": true, "id": t.i("id"), "project": to}).into())
}

fn r_seen(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let cleared = seen(&app.store, id);
    app.store.notify("clear", "", "", json!({"nids": [format!("turn-{id}")]}));
    app.store.changed();
    Ok(json!({"ok": true, "id": id, "seen_at": now(), "cleared": cleared}).into())
}

/// 내 차례에서 잠시 내린다. until 은 시각이나 "내일 아침 8시" 같은 말이고, 없으면 다시 올린다.
fn r_later(app: &A, rq: &Rq) -> Res {
    let (s, id, d) = (&app.store, rq.n(0), rq.json()?);
    must(s, id)?;
    let until = match &d["until"] {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(t) => match crate::schedule::when::read(t, now()) {
            Some(w) => Some(w.next),
            None => return bad(400, "언제까지 미룰지 알아듣지 못했어요."),
        },
        _ => return bad(400, "언제까지 미룰지 시각으로 알려 주세요."),
    };
    if until.is_some_and(|t| t <= now()) {
        return bad(400, "지난 때로는 미룰 수 없어요.");
    }
    s.x("UPDATE threads SET later_until=? WHERE id=?", (until, id));
    s.changed();
    let Some(t) = until else { return Ok(json!({"ok": true, "later": null, "say": "다시 내 차례에 올렸어요."}).into()) };
    let say = format!("{}에 다시 보여 드릴게요.", crate::schedule::when::say::short(t, now()));
    let undo = json!({"path": format!("/threads/{id}/later"), "body": {"until": null}});
    Ok(json!({"ok": true, "later": t, "say": say, "undo": undo}).into())
}

/// 여러 스레드를 한꺼번에.
fn r_bulk(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let what = st(&d["do"]);
    type Do = fn(&A, i64) -> Result<(), Bad>;
    let go: Do = match what {
        "delete" => |a, id| trash::delete(a, id, None, now()).map(|_| ()),
        "restore" => |a, id| trash::restore(&a.store, id).map(|_| ()),
        "archive" => |a, id| archive(&a.store, id, true),
        "unarchive" => |a, id| archive(&a.store, id, false),
        "pin" => |a, id| pin(&a.store, id, true),
        "unpin" => |a, id| pin(&a.store, id, false),
        "seen" => |a, id| must(&a.store, id).map(|_| seen(&a.store, id)).map(|_| ()),
        "unseen" => |a, id| must(&a.store, id).map(|_| unseen(&a.store, id)),
        _ => return bad(400, format!("모르는 동작이에요: {what}")),
    };
    let ids: Option<Vec<i64>> = d["ids"].as_array().into_iter().flatten().map(Value::as_i64).collect();
    let Some(mut ids) = ids else { return bad(400, "줄 번호가 이상해요.") };
    let mut known = std::collections::HashSet::new();
    ids.retain(|i| known.insert(*i));
    match ids.len() {
        0 => return bad(400, "고른 스레드가 없어요."),
        n if n > BULK_MAX => return bad(400, format!("한 번에 {BULK_MAX}줄까지 돼요.")),
        _ => {}
    }
    let (mut done, mut failed) = (vec![], vec![]);
    for id in ids {
        match go(app, id) {
            Ok(()) => done.push(id),
            Err(b) => failed.push(json!({"id": id, "why": b.msg.trim_end_matches('.')})),
        }
    }
    s.changed();
    touched(app);
    Ok(json!({"ok": failed.is_empty(), "done": done, "failed": failed}).into())
}

/// 이 스레드에 사람이 적어 둔 메모. 일을 맡은 AI 의 지시문 끝에 붙인다.
pub fn job_note(s: &Store, job: i64) -> String {
    let sql = "SELECT t.memo FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND IFNULL(t.memo,'')!='' \
               AND i.ref IN (?1, IFNULL((SELECT parent FROM jobs WHERE id=?1), -1)) LIMIT 1";
    let Some(r) = s.one(sql, [job]) else { return String::new() };
    format!("\n\n[이 줄에 사용자가 적어 둔 메모] {}\n(이 줄의 일을 할 때 늘 염두에 둔다. 메모와 지금 부탁이 다르면 지금 부탁을 따른다.)", r.s("memo"))
}

pub fn routes(r: &mut Router) {
    r.post("/threads/bulk", r_bulk);
    r.post("/threads/{n}/pin", r_pin);
    r.post("/threads/{n}/archive", r_archive);
    r.post("/threads/{n}/memo", r_memo);
    r.post("/threads/{n}/rename", r_rename);
    r.post("/threads/{n}/move", r_move);
    r.post("/threads/{n}/seen", r_seen);
    r.post("/threads/{n}/later", r_later);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn a_name_i_gave_stays() {
        let s = memory_store();
        let t = crate::threads::open(&s, None, "첫 이름");
        assert!(set_title(&s, t, "내가 지은 이름", true));
        assert!(!set_title(&s, t, "plop 이 지은 이름", false));
        let r = must(&s, t).unwrap();
        assert_eq!((r.s("title"), r.s("old_title"), r.s("title_by")), ("내가 지은 이름", "첫 이름", "user"));
    }

    #[test]
    fn a_new_turn_takes_the_thread_out_of_the_archive() {
        let s = memory_store();
        let t = crate::threads::open(&s, None, "보관할 것");
        archive(&s, t, true).unwrap();
        assert!(must(&s, t).unwrap().b("archived_at"));
        crate::threads::attach(&s, "talk", 1, t);
        assert!(!must(&s, t).unwrap().b("archived_at"));
        assert_eq!(archive(&s, 99, true).unwrap_err().code, 404);
    }

    #[test]
    fn reading_and_unreading_a_result() {
        let s = memory_store();
        let t = crate::threads::open(&s, None, "표");
        let j = s.ins("INSERT INTO jobs(title,status,created,plan,notes) VALUES('표','done',1,'[]','[]')", []);
        crate::threads::attach(&s, "job", j, t);
        s.x("INSERT INTO done(job_id,at,title,fresh) VALUES(?,?,'표',1)", (j, now()));
        assert_eq!(seen(&s, t), [j]);
        assert_eq!(s.n("SELECT fresh FROM done", []), 0);
        unseen(&s, t);
        assert_eq!(s.n("SELECT fresh FROM done", []), 1);
        assert!(!must(&s, t).unwrap().b("seen_at"));
    }
}

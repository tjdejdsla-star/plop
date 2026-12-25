//! 스레드 고치기(server/lineopt.py, jobctl.py, flow.py): 이름, 고정, 보관, 메모, 옮기기, 읽음, 미루기, 되돌리기, 여러 개 한꺼번에.
use super::card::must;
use super::page::{marks, select};
use super::text::plain;
use super::{place, touched, trash};
use crate::prelude::*;
use crate::work;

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

/// 내 차례에서 잠시 내린다. until 이 없으면 다시 올린다.
fn r_later(app: &A, rq: &Rq) -> Res {
    let (s, id, d) = (&app.store, rq.n(0), rq.json()?);
    must(s, id)?;
    let until = match &d["until"] {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        _ => return bad(400, "언제까지 미룰지 시각으로 알려 주세요."),
    };
    if until.is_some_and(|t| t <= now()) {
        return bad(400, "지난 때로는 미룰 수 없어요.");
    }
    s.x("UPDATE threads SET later_until=? WHERE id=?", (until, id));
    s.changed();
    let say = until.map_or("다시 내 차례에 올렸어요.".into(), |t| format!("{}에 다시 보여 드릴게요.", super::inbox::when(t)));
    Ok(json!({"ok": true, "later": until, "say": say}).into())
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

// ---------------------------------------------------------------- 되돌리기
/// 뗀 차례를 보관한 스레드의 이름 앞.
const ASIDE: &str = "되돌리기 전 · ";

/// 되돌리며 떼어 낸 말인가. 그 말로 이어 하던 일은 앞의 스레드에 남아 있다.
pub fn set_apart(s: &Store, text: &str, at: f64) -> bool {
    let sql = "SELECT 1 FROM talk k JOIN thread_items i ON i.kind='talk' AND i.ref=k.id JOIN threads t ON t.id=i.thread \
               WHERE k.role='me' AND k.text=? AND ABS(k.at-?)<60 AND t.archived_at IS NOT NULL AND t.title LIKE ?";
    s.one(sql, (text, at, format!("{ASIDE}%"))).is_some()
}

/// 어디로 되돌리나.
enum Point {
    /// 이 말부터 뒤를 뗀다(고쳐서 다시 말하게)
    Talk(i64),
    /// 이 일까지는 남긴다
    Job(i64),
    At(f64),
}

/// 그 뒤의 차례를 보관한 새 스레드로 옮긴다. 하고 있던 일은 멈춘다.
fn r_rewind(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let t = must(s, rq.n(0))?;
    let point = match (d["talk"].as_i64(), d["job"].as_i64(), d["at"].as_f64()) {
        (Some(i), _, _) => Point::Talk(i),
        (_, Some(i), _) => Point::Job(i),
        (_, _, Some(at)) => Point::At(at),
        _ => return bad(400, "되돌아갈 말을 이 스레드에서 찾지 못했어요."),
    };
    let rows = s.q("SELECT kind, ref, at FROM thread_items WHERE thread=? ORDER BY at, ref", [t.i("id")]);
    let found = |kind: &str, id: i64| rows.iter().find(|r| r.s("kind") == kind && r.i("ref") == id).map(|r| r.f("at"));
    let at = match point {
        Point::Talk(i) => found("talk", i),
        Point::Job(i) => found("job", i),
        Point::At(at) => Some(at),
    };
    let Some(at) = at else { return bad(400, "되돌아갈 말을 이 스레드에서 찾지 못했어요.") };
    let from_word = matches!(point, Point::Talk(_));
    let tail: Vec<&Row> = rows.iter().filter(|r| if from_word { r.f("at") >= at - 1e-6 } else { r.f("at") > at + 1e-6 }).collect();
    let empty: [i64; 0] = [];
    if tail.is_empty() {
        let say = "그 말 뒤로는 아무것도 없어요.";
        return Ok(json!({"ok": true, "moved": 0, "undone": empty, "kept": empty, "stopped": empty, "old_thread": null, "say": say}).into());
    }
    let jobs: Vec<i64> = tail.iter().filter(|r| r.s("kind") == "job").map(|r| r.i("ref")).collect();
    let busy = "SELECT id FROM jobs WHERE id IN ({ids}) AND status IN ('planning','queued','running')";
    let stopped: Vec<i64> = select(s, busy, &jobs).iter().map(|r| r.i("id")).filter(|id| work::cancel(app, *id)).collect();
    // 그 앞에 시작해 뒤에도 이어진 일
    let before: Vec<i64> = rows.iter().filter(|r| r.s("kind") == "job" && r.f("at") <= at && !jobs.contains(&r.i("ref"))).map(|r| r.i("ref")).collect();
    let kept: Vec<i64> =
        select(s, "SELECT id, finished FROM jobs WHERE id IN ({ids})", &before).iter().filter(|j| j.f("finished") > at + 1.0).map(|j| j.i("id")).collect();
    let old = set_aside(s, &t, &tail);
    let note =
        s.add_talk("hub", &format!("여기로 되돌아왔어요. 그 뒤 차례 {}개는 보관한 스레드 '되돌리기 전'에 있어요.", tail.len()), true, json!({"note": true}));
    super::attach(s, "talk", note, t.i("id"));
    s.x("UPDATE thread_items SET at=? WHERE kind='talk' AND ref=?", (if from_word { at - 0.001 } else { at + 0.9 }, note));
    touched(app);
    let said = if let Point::Talk(i) = point { s.one("SELECT text FROM talk WHERE id=?", [i]).map(|r| r.s("text").to_string()) } else { None };
    let mut say = vec![format!("그 말 뒤 차례 {}개를 보관한 스레드로 옮겼어요.", tail.len())];
    if !stopped.is_empty() {
        say.push(format!("도는 일 {}개는 멈췄어요.", stopped.len()));
    }
    if !kept.is_empty() {
        let ids: Vec<String> = kept.iter().take(3).map(|i| format!("#{i}")).collect();
        say.push(format!("그 앞에 시작한 일 {} 의 고친 것은 그대로예요(결과 화면에서 되돌릴 수 있어요).", ids.join(", ")));
    }
    Ok(json!({
        "ok": true, "moved": tail.len(), "text": said.unwrap_or_default(), "undone": empty, "failed": empty, "kept": kept, "stopped": stopped,
        "old_thread": old, "say": say.join(" "),
    })
    .into())
}

/// 뗀 차례를 보관한 새 스레드로 옮긴다.
fn set_aside(s: &Store, t: &Row, tail: &[&Row]) -> i64 {
    let _g = s.lock();
    let old = super::open(s, t.os("project"), &format!("{ASIDE}{}", t.s("title")));
    for kind in ["talk", "job"] {
        let ids: Vec<i64> = tail.iter().filter(|r| r.s("kind") == kind).map(|r| r.i("ref")).collect();
        for part in ids.chunks(500) {
            s.x(&format!("UPDATE thread_items SET thread={old} WHERE kind='{kind}' AND ref IN ({})", marks(part.len())), rusqlite::params_from_iter(part));
        }
    }
    s.x("UPDATE threads SET cand=?, archived_at=?, updated=? WHERE id=?", (t.os("cand"), now(), now(), old));
    s.x("UPDATE threads SET updated=? WHERE id=?", (now(), t.i("id")));
    old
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
    r.post("/threads/{n}/rewind", r_rewind);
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

    #[test]
    fn words_taken_back_by_a_rewind_are_known() {
        let s = memory_store();
        let said = s.add_talk("me", "더 쉽게 고쳐 줘", true, json!({}));
        let apart = crate::threads::open(&s, None, &format!("{ASIDE}메뉴판"));
        crate::threads::attach(&s, "talk", said, apart);
        assert!(!set_apart(&s, "더 쉽게 고쳐 줘", now()));
        archive(&s, apart, true).unwrap();
        assert!(set_apart(&s, "더 쉽게 고쳐 줘", now()));
        assert!(!set_apart(&s, "더 쉽게 고쳐 줘", now() + 100.0) && !set_apart(&s, "다른 말", now()));
    }
}

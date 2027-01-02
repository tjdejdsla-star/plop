//! 화면이 부르는 주소(server/worksite.py 의 r_list·r_get·r_act·r_space·r_clean).
use super::rec::{self, State};
use super::settle::{gather, Which};
use super::{both, branch, card, clash, landed, spots, story, tidy, undo, Sites};
use crate::prelude::*;
use crate::talk::race;

const RECENT: usize = 30;

pub fn routes(r: &mut Router) {
    r.get("/site", |_, _| Ok(json!({"items": rec::jobs().into_iter().take(RECENT).map(|id| rec::load(id).status()).collect::<Vec<_>>()}).into()));
    r.get("/site/space", |app, rq| Ok(tidy::space(app, rq.q_on("fresh")).into()));
    r.post("/site/clean", clean);
    r.get("/site/options", super::mode::options);
    r.post("/site/{n}/branch", super::mode::rename);
    r.get("/site/log", story::log);
    r.get("/site/blame", story::blame);
    r.get("/site/{n}", |_, rq| {
        let mut out = rec::load(rq.n(0)).status();
        out["conflicts"] = json!(clash::files(rq.n(0)));
        Ok(out.into())
    });
    r.get("/site/{n}/clash", spots::show);
    r.get("/site/{n}/commits", branch::commits);
    r.post("/site/{n}/base", branch::rebase);
    r.post("/site/{n}/resolve", clash::resolve);
    r.post("/site/{n}/undo", |app, rq| flip(app, rq, false));
    r.post("/site/{n}/redo", |app, rq| flip(app, rq, true));
    r.post("/site/{n}/both", both::both);
    r.post("/site/{n}/more", both::more);
    r.post("/site/{n}/merge", |app, rq| {
        let id = still(app, rq)?;
        if let Some(out) = race::put(app, id) {
            return Ok(out?.into());
        }
        let body = Value::Object(rq.body()?);
        let out = super::preview::approve(app, id, st(&body["stamp"]), || Ok(merge(app, id)))?;
        let (say, back) = (st(&out["say"]).to_string(), if out["ok"] == true { "undo" } else { "" });
        Ok(said(app, id, out, &say, back))
    });
    r.post("/site/{n}/drop", drop);
    r.post("/site/{n}/revert-file", super::file::revert);
}

fn still(app: &A, rq: &Rq) -> Result<i64, Bad> {
    super::still(app, rq.n(0)).map(|_| rq.n(0))
}

/// 누른 답: 보일 말(say)과 '되돌리기'가 부를 것(undo). 원본을 정한 스레드는 결과도 본 것으로 친다.
pub fn said(app: &A, id: i64, mut out: Value, say: &str, back: &str) -> Reply {
    out["say"] = json!(say);
    if !back.is_empty() {
        out["undo"] = landed::act(id, back)["call"].clone();
    }
    crate::turn::looked(&app.store, Some(id));
    app.store.changed();
    out.into()
}

/// 자리에 둔 것까지 원본에 합친다.
pub fn merge(app: &A, id: i64) -> Value {
    let title = app.store.job(id).map(|j| j.s("title").to_string()).unwrap_or_default();
    let (sum, _) = gather(app, id, &title, "", Which::Hand(None));
    let put = sum.merged.iter().map(|(name, n)| format!("{name} 원본에 합쳤어요(파일 {n}개)."));
    let held = sum.held.iter().map(|(name, why)| format!("{name}: {why}."));
    let clash = sum.clash.iter().map(|(name, files)| {
        let shown = files.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        format!("{name}: 다른 작업과 충돌해서 합치지 못했어요({shown}). '이어서 말하기'로 충돌을 해결하게 할 수 있어요.")
    });
    // 안 된 것을 앞에 둔다. 화면은 첫 줄만 보인다
    let lines: Vec<String> = held.chain(clash).chain(put).collect();
    for line in &lines {
        app.store.note_quiet(id, &format!("그래도 합치기: {line}"));
    }
    recount(app, id);
    app.store.changed();
    json!({
        "ok": !sum.merged.is_empty() && sum.clash.is_empty(),
        "say": lines.first().map_or("합칠 것이 없어요.", String::as_str),
        "result": {"merged": sum.merged, "held": sum.held, "conflict": sum.clash, "empty": sum.empty},
        "status": rec::load(id).status(),
    })
}

/// 변경 창이 새로 합친 것을 보게 다시 센다.
pub fn recount(app: &A, id: i64) {
    if let Some(j) = app.store.job(id) {
        crate::result::recount(app, &j);
    }
}

/// 원본에 넣은 것을 되돌리거나(undo), 되돌린 것을 다시 넣는다(redo).
fn flip(app: &A, rq: &Rq, again: bool) -> Res {
    let id = still(app, rq)?;
    let (out, status) = turn(app, id, again);
    let (good, back) = if again { ("원본에 다시 합쳤어요", "undo") } else { ("원본에서 되돌렸어요", "redo") };
    let ok = out.failed.is_empty();
    let say = out.failed.first().map_or(good, String::as_str).to_string();
    let v = json!({"ok": ok, "done": out.done, "failed": out.failed, "py": false, "status": status});
    Ok(said(app, id, v, &say, if ok { back } else { "" }))
}

fn turn(app: &A, id: i64, again: bool) -> (undo::Undone, Value) {
    let (out, status) = app.of::<Sites>().on_job(id, || {
        let mut rec = rec::load(id);
        let out = if again { undo::redo(app, &mut rec) } else { undo::undo(app, &mut rec) };
        rec::save(app, &rec);
        (out, rec.status())
    });
    card::withdraw(app, id);
    let name = if again { "다시 합치기" } else { "되돌리기" };
    for m in out.done.iter().chain(&out.failed) {
        app.store.note_quiet(id, &format!("{name}: {m}"));
    }
    recount(app, id);
    (out, status)
}

/// 원본에 합친 것이 있으면 되돌린다 → (된 것, 안 된 것).
pub fn take_back(app: &A, id: i64) -> (Vec<String>, Vec<String>) {
    if !super::mark(app, id).can_undo {
        return Default::default();
    }
    if super::active(app, id) {
        return (vec![], vec!["작업이 아직 멈추지 않아서 원본에 합친 내용을 되돌리지 못했어요".into()]);
    }
    let out = turn(app, id, false).0;
    (out.done, out.failed)
}

/// 자리에 둔 것을 버린다 → (버린 수, 못 버린 까닭, 기록).
pub fn put_away(app: &A, id: i64, branch: bool) -> (usize, Option<String>, Value) {
    app.of::<Sites>().on_job(id, || {
        let mut rec = rec::load(id);
        let (mut n, mut stuck) = (0, None);
        for s in &mut rec.sites {
            if s.state.waits() {
                match tidy::put_away(s, id) {
                    Ok(()) => (s.state, s.joining, n) = (State::Dropped, None, n + 1),
                    Err(why) => stuck = Some(why),
                }
            }
            if branch && s.state == State::Dropped {
                tidy::drop_branch(s, id, true);
            }
        }
        rec::save(app, &rec);
        (n, stuck, rec.status())
    })
}

/// 자리에 둔 것을 버린다. 고친 것은 가지에 남아 있어 {undo: true} 로 되살린다.
fn drop(app: &A, rq: &Rq) -> Res {
    let id = still(app, rq)?;
    let d = rq.json()?;
    if d["undo"] == true {
        return restore(app, id);
    }
    let branch = d["branch"] == true;
    let (n, stuck, status) = put_away(app, id, branch);
    card::withdraw(app, id);
    let words = stuck.unwrap_or_else(|| if n > 0 { "변경 내용을 합치지 않고 버렸어요." } else { "버릴 변경 내용이 없어요." }.into());
    app.store.note_quiet(id, &words);
    Ok(said(app, id, json!({"ok": n > 0, "status": status}), &words, if n > 0 && !branch { "back" } else { "" }))
}

/// 버린 것을 다시 자리에 둔 것으로.
fn restore(app: &A, id: i64) -> Res {
    let (n, status) = app.of::<Sites>().on_job(id, || {
        let mut rec = rec::load(id);
        let mut n = 0;
        for s in rec.sites.iter_mut().filter(|s| s.state == State::Dropped && !s.branch_gone) {
            (s.state, s.held_at, n) = (State::Held, Some(now()), n + 1);
            s.code = s.code.take().or(s.why.is_none().then(|| "kept".into()));
        }
        rec::save(app, &rec);
        (n, rec.status())
    });
    if n == 0 {
        return bad(409, "복원할 내용이 없어요.");
    }
    app.store.note_quiet(id, "버린 변경 내용을 복원했어요.");
    Ok(said(app, id, json!({"ok": true, "status": status}), "버린 변경 내용을 복원했어요", ""))
}

fn clean(app: &A, rq: &Rq) -> Res {
    let days = match int(&rq.json()?["days"]) {
        0 => 3,
        n => n.clamp(1, 60),
    };
    let n = tidy::clean(app, days);
    Ok(json!({"ok": true, "cleaned": n, "space": tidy::space(app, true)}).into())
}

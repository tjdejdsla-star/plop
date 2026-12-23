//! 화면이 부르는 주소(server/worksite.py 의 r_list·r_get·r_act·r_space·r_clean).
use super::rec::{self, State};
use super::settle::gather;
use super::{card, clash, story, tidy, undo, Sites};
use crate::prelude::*;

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
    r.post("/site/{n}/resolve", clash::resolve);
    r.post("/site/{n}/undo", undo_all);
    r.post("/site/{n}/merge", |app, rq| Ok(merge(app, still(app, rq)?).into()));
    r.post("/site/{n}/drop", drop);
    r.post("/site/{n}/revert-file", super::file::revert);
}

fn still(app: &A, rq: &Rq) -> Result<i64, Bad> {
    super::still(app, rq.n(0)).map(|_| rq.n(0))
}

/// 자리에 둔 것까지 원본에 합친다.
pub fn merge(app: &A, id: i64) -> Value {
    let title = app.store.job(id).map(|j| j.s("title").to_string()).unwrap_or_default();
    let (sum, _) = gather(app, id, &title, "", true);
    let put = sum.merged.iter().map(|(name, n)| format!("{name} 원본에 합쳤어요(파일 {n}개)."));
    let held = sum.held.iter().map(|(name, why)| format!("{name} 는 {why}."));
    let clash = sum.clash.iter().map(|(name, files)| {
        let shown = files.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        format!("{name} 는 다른 작업과 겹쳐서 못 합쳤어요({shown}). '이어서 말하기'로 겹침을 풀게 할 수 있어요.")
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
fn recount(app: &A, id: i64) {
    if let Some(j) = app.store.job(id) {
        crate::result::recount(app, &j);
    }
}

fn undo_all(app: &A, rq: &Rq) -> Res {
    let id = still(app, rq)?;
    let sites = app.of::<Sites>();
    let (out, status) = sites.on_job(id, || {
        let mut rec = rec::load(id);
        let out = undo::undo(app, &mut rec);
        rec::save(app, &rec);
        (out, rec.status())
    });
    card::withdraw(app, id);
    for m in out.done.iter().chain(&out.failed) {
        app.store.note_quiet(id, &format!("되돌리기: {m}"));
    }
    app.store.changed();
    let say = out.failed.first().map_or("원본을 이 일 전으로 되돌렸어요.", String::as_str);
    Ok(json!({"ok": out.failed.is_empty(), "say": say, "done": out.done, "failed": out.failed, "py": false, "status": status}).into())
}

fn drop(app: &A, rq: &Rq) -> Res {
    let id = still(app, rq)?;
    let branch = rq.json()?["branch"] == true;
    let (n, stuck, status) = app.of::<Sites>().on_job(id, || {
        let mut rec = rec::load(id);
        let (mut n, mut stuck) = (0, None);
        for s in &mut rec.sites {
            if s.state.waits() {
                match tidy::put_away(s, id) {
                    Ok(()) => (s.state, n) = (State::Dropped, n + 1),
                    Err(why) => stuck = Some(why),
                }
            }
            if branch && s.state == State::Dropped {
                tidy::drop_branch(s, id, true);
            }
        }
        rec::save(app, &rec);
        (n, stuck, rec.status())
    });
    card::withdraw(app, id);
    let said = stuck.unwrap_or_else(|| if n > 0 { "자리에 둔 것을 합치지 않고 버렸어요." } else { "버릴 자리가 없어요." }.into());
    app.store.note_quiet(id, &said);
    app.store.changed();
    Ok(json!({"ok": n > 0, "say": said, "status": status}).into())
}

fn clean(app: &A, rq: &Rq) -> Res {
    let days = match int(&rq.json()?["days"]) {
        0 => 3,
        n => n.clamp(1, 60),
    };
    let n = tidy::clean(app, days);
    Ok(json!({"ok": true, "cleaned": n, "space": tidy::space(app, true)}).into())
}

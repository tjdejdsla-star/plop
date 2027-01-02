//! 못 합친 것을 카드에서 풀기: 둘 다 살려 합치기(/both), 마저 고치기(/more). 한 번 더 합쳐 보고, 안 되면 같은 일의 AI 에게 이어서 시킨다.
use super::rec::{self, Site, State};
use super::settle::{gather, Which};
use super::{card, landed, routes, settle, stale, took, Sites};
use crate::prelude::*;
use crate::work;

const BUSY: &str = "이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.";

fn held(id: i64, which: Which<'_>) -> Option<Site> {
    rec::load(id).sites.into_iter().find(|s| s.state == State::Held && which.has(s))
}

/// POST /site/N/both
pub fn both(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let body = Value::Object(rq.body()?);
    Ok(if super::preview::approve(app, id, st(&body["stamp"]), || put(app, &job(app, id)?, None))? {
        routes::said(app, id, json!({"ok": true}), "원본에 합쳤어요", "undo")
    } else {
        json!({"ok": true, "say": "둘 다 남겨서 합치고 있어요"}).into()
    })
}

/// 자리(이름을 주면 그것만)를 원본에 넣는다. 겹쳤으면 같은 일의 AI 에게 풀게 시키고 false.
pub fn put(app: &A, j: &Row, only: Option<&[String]>) -> Result<bool, Bad> {
    let (id, which) = (j.i("id"), Which::Hand(only));
    let (sum, _) = gather(app, id, j.s("title"), "", which);
    routes::recount(app, id);
    sum.merged.iter().for_each(|(name, n)| app.store.note_quiet(id, &format!("{name} 원본에 합쳤어요(파일 {n}개).")));
    let Some(left) = held(id, which) else { return Ok(true) };
    let code = landed::code(&left);
    if !["clash", "dirty"].contains(&code) {
        return bad(409, landed::line(&left));
    }
    let took = if code == "dirty" { take(app, id, &left) } else { None };
    let from = took.clone().or(left.base_branch.clone());
    let text = settle::again(id, &left.name, &left.stuck, from.as_deref());
    hand_over(app, j, &left, took, &text, "둘 다 남겨서 합치기")?;
    Ok(false)
}

/// 원본에서 고치던 것을 담는다. 자리를 치웠으면 AI 가 설 자리가 날 때까지 기다릴 수 없어 가지에서 다시 편다.
fn take(app: &A, id: i64, left: &Site) -> Option<String> {
    let sites = app.of::<Sites>();
    sites.on_job(id, || {
        sites.on_repo(left.origin.clone(), || {
            if !left.standing() {
                super::git::git(&left.origin).long(&["worktree", "add", &left.dir.to_string_lossy(), &left.branch]);
            }
            took::snapshot(left, id)
        })
    })
}

/// POST /site/N/more
pub fn more(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let j = job(app, id)?;
    let Some(left) = held(id, Which::Hand(None)) else { return bad(409, "마저 고칠 것이 없어요.") };
    let (why, dir) = (left.why.clone().unwrap_or_default(), left.dir.display());
    let text = match landed::code(&left) {
        "review" => "[검토] 직접 돌려 본 검토에서 안 된 것이 있다. 무엇이 안 됐는지 다시 돌려 보고 마저 고친 뒤 같은 형식(요약: / 파일:)으로 끝맺어라.".to_string(),
        "torn" | "inner" => settle::again(id, &left.name, &left.stuck, left.base_branch.as_deref()),
        stale::CODE => stale::again(id, &left.name, &left.stuck),
        _ => format!("[각자 자리] 고친 것을 Git 에 담지 못했다({why}). 자리 {dir} 에서 `git status` 로 까닭을 찾아 고치고, 고친 것이 커밋되게 한 뒤 같은 형식(요약: / 파일:)으로 끝맺어라. 원본 폴더는 건드리지 않는다."),
    };
    hand_over(app, &j, &left, None, &text, "마저 고치기")?;
    Ok(json!({"ok": true, "say": "마저 고치고 있어요"}).into())
}

fn job(app: &A, id: i64) -> Result<Row, Bad> {
    super::still(app, id)?;
    app.store.job(id).ok_or_else(|| Bad::new(404, "없는 일이에요."))
}

/// 이어서 풀고 있다고 적고 시킨다. 끝나면 여느 때처럼 원본에 합친다.
fn hand_over(app: &A, j: &Row, left: &Site, took: Option<String>, text: &str, label: &str) -> Result<(), Bad> {
    let id = j.i("id");
    let mark = |at: Option<f64>| {
        super::amend(app, id, &left.origin, |s| {
            s.joining = at;
            s.took = took.clone();
        });
    };
    mark(Some(now()));
    app.store.del(&settle::tries(id));
    if !work::carry_on(app, j, text, label) {
        mark(None);
        return Err(Bad::new(409, BUSY));
    }
    card::withdraw(app, id);
    app.store.changed();
    Ok(())
}

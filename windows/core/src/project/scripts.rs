//! 프로젝트 폴더에 적혀 있는 명령을 보고 터미널에서 돌린다(server/ports.py 의 scripts).
use super::rules;
use crate::prelude::*;
use crate::term;

pub fn show(app: &A, rq: &Rq) -> Res {
    let dir = rules::must(&app.store, &rules::named(rq.s(0)))?;
    let all: Vec<Value> = term::commands(&dir).iter().map(|c| json!({"name": c.name, "cmd": c.cmd, "from": c.from})).collect();
    Ok(json!({"dir": dir, "scripts": all}).into())
}

/// 이름으로만 고른다. 화면이 보낸 글을 명령으로 돌리지 않는다.
pub fn run(app: &A, rq: &Rq) -> Res {
    let name = rules::named(rq.s(0));
    let dir = rules::must(&app.store, &name)?;
    let want = st(&rq.json()?["name"]).to_string();
    let Some(c) = term::commands(&dir).into_iter().find(|c| c.name == want) else { return bad(404, "그런 스크립트가 없어요.") };
    let id = term::run(app, &format!("project:{name}"), &head(&c.name, 60), &c.cmd)?;
    Ok(json!({"ok": true, "term": id, "cmd": c.cmd}).into())
}

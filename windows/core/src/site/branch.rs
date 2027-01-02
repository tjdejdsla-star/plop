//! 이 일의 가지: 어떤 커밋이 있고, 어느 가지에 합칠지.
use super::git::git;
use super::rec::{self, Site};
use super::{diff, story, Sites};
use crate::prelude::*;

/// 고를 수 있게 보일 가지의 수
const MOST: usize = 60;

/// GET /site/N/commits → {sites: [{name, branch, base, bases: [이름], state, open, commits: [{sha, who, at, title}]}]}
pub fn commits(app: &A, rq: &Rq) -> Res {
    let id = app.store.job(rq.n(0)).map_or(rq.n(0), |j| rec::owner(&j));
    let sites: Vec<Value> = rec::load(id).sites.iter().filter(|s| s.origin.is_dir()).map(row).collect();
    Ok(json!({"sites": sites}).into())
}

fn row(s: &Site) -> Value {
    let v = diff::view(s);
    let range = v.map(|v| format!("{}..{}", v.base, if s.state.waits() { s.branch.clone() } else { v.tip.unwrap_or_else(|| s.branch.clone()) }));
    json!({
        "name": s.name, "branch": s.branch, "base": s.base_branch, "state": s.state, "open": s.state.waits(), "gone": s.branch_gone,
        "bases": if s.state.waits() && !s.on_hub() { bases(s) } else { vec![] },
        "commits": range.map(|r| story::between(&s.origin, &r)).unwrap_or_default(),
    })
}

/// 합칠 수 있는 가지. 다른 일이 쓰는 plop 의 가지는 뺀다.
fn bases(s: &Site) -> Vec<String> {
    let all = git(&s.origin).text(&["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"]).unwrap_or_default();
    all.lines().filter(|b| *b != s.branch && !b.starts_with("plop-")).take(MOST).map(String::from).collect()
}

/// POST /site/N/base {branch}: 다 고친 것을 합칠 가지를 바꾼다. PR 을 올린 뒤에는 GitHub 의 것과 어긋나서 받지 않는다.
pub fn rebase(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    super::still(app, id)?;
    let name = st(&rq.json()?["branch"]).trim().to_string();
    let owner = app.store.job(id).map_or(id, |j| rec::owner(&j));
    let n = app.of::<Sites>().on_job(owner, || {
        let mut rec = rec::load(owner);
        if rec.sites.iter().any(Site::on_hub) {
            return Err(Bad::new(409, "PR을 올린 뒤에는 합칠 브랜치를 여기서 바꿀 수 없어요."));
        }
        let mut n = 0;
        for s in rec.sites.iter_mut().filter(|s| s.state.waits() && bases(s).contains(&name)) {
            s.base_branch = Some(name.clone());
            n += 1;
        }
        if n > 0 {
            rec::save(app, &rec);
        }
        Ok(n)
    })?;
    if n == 0 {
        return bad(404, "그 이름의 브랜치를 찾지 못했어요.");
    }
    app.store.note_quiet(id, &format!("합칠 브랜치를 바꿨어요: {name}"));
    super::routes::recount(app, id);
    app.store.changed();
    Ok(json!({"ok": true, "branch": name}).into())
}

//! 맡길 때 고른 작업 자리(server/siteopts.py 의 check·mode_of·options·rename_branch):
//! new 일마다 새로 낸 자리, direct 원본에서 바로, reuse:N 일 N 이 쓰던 가지를 잇기.
use super::git::{git, last_line};
use super::rec::{self, State};
use super::Sites;
use crate::prelude::*;
use std::collections::HashSet;

const MOST: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    New,
    Direct,
    Reuse(i64),
}

fn read(v: &str) -> Option<Mode> {
    match v {
        "new" => Some(Mode::New),
        "direct" => Some(Mode::Direct),
        _ => v.strip_prefix("reuse:").filter(|n| n.len() < 10).and_then(|n| n.parse().ok()).map(Mode::Reuse),
    }
}

/// 화면이 보낸 값. 고르지 않았으면 None.
pub fn check(v: &Value) -> Result<Option<String>, Bad> {
    match st(v).trim() {
        "" if v.is_null() || v == "" => Ok(None),
        t if read(t).is_some() => Ok(Some(t.into())),
        _ => bad(400, "site 는 \"new\", \"direct\", \"reuse:번호\" 중 하나예요."),
    }
}

pub fn choose(s: &Store, job: i64, v: &str) {
    s.set(&format!("site:job:{job}"), v);
}

/// 이 일의 자리. 미션은 나누기 앞의 일을 따른다.
pub fn of(s: &Store, j: &Row) -> Mode {
    let said = |id: i64| read(st(&s.get(&format!("site:job:{id}"))));
    said(j.i("id")).or_else(|| said(rec::owner(j))).unwrap_or(Mode::New)
}

/// 이어 쓸 수 있는 가지들. project 를 주면 그 프로젝트의 일만.
pub fn options(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let project = rq.q("project").map(str::trim).filter(|p| !p.is_empty());
    let mut out = vec![json!({"id": "new", "default": true}), json!({"id": "direct"})];
    let mut seen = HashSet::new();
    for id in rec::jobs() {
        let Some(j) = s.job(id).filter(|j| project.is_none_or(|p| crate::threads::job_topic(s, j).as_deref() == Some(p))) else { continue };
        for x in rec::load(id).sites.iter().filter(|x| x.state != State::Reused && !x.branch.is_empty() && !x.branch_gone) {
            let there = seen.insert((x.origin.clone(), x.branch.clone())) && x.origin.is_dir();
            if there && git(&x.origin).ok(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{}", x.branch)]) {
                let title = if j.b("title") { j.s("title") } else { &x.title };
                out.push(json!({
                    "id": format!("reuse:{id}"), "job": id, "title": title, "branch": x.branch, "origin": x.origin, "name": x.name, "state": x.state,
                }));
            }
        }
        if out.len() >= MOST + 2 {
            break;
        }
    }
    Ok(json!({"options": out}).into())
}

/// 이 일의 가지 이름을 바꾼다.
pub fn rename(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    super::still(app, id)?;
    let name = st(&rq.json()?["name"]).trim().to_string();
    let fits = |at: &std::path::Path| !name.starts_with('-') && git(at).ok(&["check-ref-format", "--branch", &name]);
    app.of::<Sites>().on_job(id, || {
        let mut rec = rec::load(id);
        let (mut done, mut why) = (vec![], None);
        for x in rec.sites.iter_mut().filter(|x| x.state != State::Reused && !x.branch.is_empty() && !x.branch_gone && x.branch != name) {
            if name.is_empty() || !fits(&x.origin) {
                return bad(400, "Git에서 쓸 수 없는 브랜치 이름이에요.");
            }
            let did = git(&x.origin).run(&["branch", "-m", &x.branch, &name]);
            if !did.ok() {
                why = Some(format!("브랜치 이름을 바꾸지 못했어요: {}", last_line(&did)));
                break;
            }
            x.branch = name.clone();
            done.push(x.name.clone());
        }
        // 저장소가 둘일 때 앞의 것만 바뀌었어도 바뀐 이름은 적어 두어야 자리를 잃지 않는다
        if !done.is_empty() {
            rec::save(app, &rec);
        }
        match why {
            Some(why) => bad(400, why),
            None if done.is_empty() => bad(404, "이 작업에는 이름을 바꿀 브랜치가 없어요."),
            None => Ok(json!({"ok": true, "branch": name, "sites": done}).into()),
        }
    })
}

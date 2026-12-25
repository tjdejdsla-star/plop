//! 사람을 기다리던 자리가 저절로 풀렸는지 본다: 원본에서 막던 것이 없어졌으면 합치고, 다른 길로 이미 들어갔으면 치운다.
//! 1분마다 보지만 git 은 원본이 그사이 바뀐 때만 부른다.
use super::merge::{put, Put};
use super::rec::{self, Site, State};
use super::{card, landed, routes, settle, tidy, Sites};
use crate::prelude::*;
use std::path::PathBuf;
use std::time::SystemTime;

/// 원본이 그대로여도 이만큼 지나면 한 번 더 본다
const AGAIN: f64 = 1800.0;
/// 사람이 정하기로 한 것. 다른 길로 이미 들어갔는지만 본다
const DECIDE: [&str; 9] = ["race", "alone", "left", "review", "start", "torn", "inner", "loose", "nobase"];

/// 원본의 모습(고친 때들)
pub type Sign = Vec<Option<SystemTime>>;

fn sign(s: &Site) -> Sign {
    let git = s.origin.join(".git");
    let own = ["index", "HEAD", "logs/HEAD", "MERGE_HEAD"].map(|n| git.join(n));
    let files: Vec<PathBuf> = own.into_iter().chain(s.stuck.iter().map(|f| s.origin.join(f))).collect();
    files.iter().map(|p| p.metadata().and_then(|m| m.modified()).ok()).collect()
}

fn signs(id: i64) -> Sign {
    rec::load(id).sites.iter().filter(|s| s.state == State::Held).flat_map(sign).collect()
}

pub fn tick(app: &A) {
    let sites = app.of::<Sites>();
    for id in rec::jobs().into_iter().filter(|id| super::mark(app, *id).held && !super::active(app, *id)) {
        let (now_is, seen) = (signs(id), sites.tried.lock().get(&id).cloned());
        if seen.is_some_and(|(was, at)| was == now_is && now() - at < AGAIN) {
            continue;
        }
        look(app, id);
        sites.tried.lock().insert(id, (signs(id), now()));
    }
}

fn look(app: &A, id: i64) {
    let sites = app.of::<Sites>();
    let title = app.store.job(id).map(|j| j.s("title").to_string()).unwrap_or_default();
    let done = sites.on_job(id, || {
        let mut rec = rec::load(id);
        let before = json!(rec);
        let mut done = vec![];
        for s in rec.sites.iter_mut().filter(|s| s.state == State::Held && !["unkept", settle::LAST.0].contains(&landed::code(s))) {
            if let Some(said) = sites.on_repo(s.origin.clone(), || one(s, id, &title)) {
                done.push(format!("{}: {said}.", s.name));
            }
        }
        if json!(rec) != before {
            rec::save(app, &rec);
        }
        done
    });
    if !done.is_empty() {
        done.iter().for_each(|said| app.store.note_quiet(id, said));
        card::withdraw(app, id);
        routes::recount(app, id);
        app.store.changed();
    }
}

/// 풀렸으면 남길 말.
fn one(s: &mut Site, id: i64, title: &str) -> Option<&'static str> {
    let code = landed::code(s).to_string();
    let got = if s.on_hub() || DECIDE.contains(&code.as_str()) {
        let inside = |s: &Site| super::git::git(&s.origin).ok(&["merge-base", "--is-ancestor", &s.branch, s.base_branch.as_deref().unwrap_or("HEAD")]);
        if s.standing() || !inside(s) {
            return None;
        }
        Put::Empty
    } else {
        put(s, id, if title.is_empty() { "고친 것" } else { title }, false)
    };
    match got {
        Put::Merged(_) | Put::Empty => {
            tidy::clear(s);
            let empty = got == Put::Empty;
            s.settled(State::Merged);
            s.merged_at = Some(now());
            Some(if empty { "고친 것이 다른 길로 이미 원본에 들어가 있어요" } else { "막던 것이 없어져서 원본에 합쳤어요" })
        }
        Put::Clash(files) => {
            s.stopped("clash", super::settle::FIRST, files);
            None
        }
        Put::Held(code, why, files) => {
            s.stopped(code, &why, files);
            None
        }
    }
}

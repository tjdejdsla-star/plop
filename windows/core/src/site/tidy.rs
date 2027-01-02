//! 자리 치우기와 차지한 크기(server/worksite.py 의 _remove_worktree·drop·sweep·space·clean_old).
//! 치우기 앞에 남은 것을 가지에 담는다. 담지 못했으면 치우지 않는다.
use super::git::git;
use super::merge::{commit, Kept};
use super::rec::{self, Site, State};
use super::{root, safe, share, Sites};
use crate::app::A;
use crate::util::*;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const DAY: f64 = 86400.0;
/// 합치지 않고 둔 자리를 기다려 주는 날. 지나면 자리만 치우고 가지는 남긴다
const HELD_DAYS: f64 = 14.0;
/// 멈춘 일의 자리를 기다려 주는 날
const OPEN_DAYS: f64 = 1.0;
const SPACE_SEC: f64 = 600.0;

/// 자리를 치운다. 윈도우에서 파일이 열려 있어 못 지우면 false. 다음 청소 때 다시 한다.
pub fn clear(s: &Site) -> bool {
    let g = git(&s.origin);
    if s.standing() {
        share::unlink(s);
        g.long(&["worktree", "remove", "--force", &s.dir.to_string_lossy()]);
        if s.dir.is_dir() {
            let _ = fs::remove_dir_all(&s.dir);
        }
    }
    g.run(&["worktree", "prune"]);
    if let Some(up) = s.dir.parent() {
        let _ = fs::remove_dir(up); // 다른 자리가 남아 있으면 지워지지 않는다
    }
    !s.dir.exists()
}

/// 고친 것을 가지에 담고 자리를 치운다.
pub fn put_away(s: &Site, job: i64) -> Result<(), String> {
    match commit(s, job, "치우기 전에 남긴 것") {
        Kept::Done => {
            clear(s);
            Ok(())
        }
        Kept::Torn(_) => Err("충돌을 해결하지 못한 파일이 있어서 작업 폴더를 정리하지 않았어요".into()),
        Kept::Failed(why) => Err(format!("변경 내용을 Git에 저장하지 못해서 작업 폴더를 정리하지 않았어요({why})")),
    }
}

/// 원본에 이미 들어간 가지를 지운다. force 면 합치지 않은 것도 지운다(두 주 동안은 숨은 이름으로 찾을 수 있다).
pub fn drop_branch(s: &mut Site, job: i64, force: bool) -> bool {
    let g = git(&s.origin);
    let name = format!("refs/heads/{}", s.branch);
    let Some(tip) = g.word(&["rev-parse", "--verify", "--quiet", &name]) else {
        s.branch_gone = s.origin.is_dir();
        return s.branch_gone;
    };
    let base = s.base_branch.as_ref().map(|b| format!("refs/heads/{b}"));
    let inside = base.is_some_and(|b| g.ok(&["merge-base", "--is-ancestor", &tip, &b]));
    if !inside && !force {
        return false;
    }
    if !inside {
        safe::pin(&s.origin, job, &tip);
    }
    s.branch_gone = g.ok(&["branch", "-D", &s.branch]);
    s.branch_gone
}

/// 끝난 일의 자리와 가지, 오래된 백업을 치운다.
pub fn sweep(app: &A) {
    let mut origins = vec![];
    for job in rec::jobs().into_iter().filter(|id| !super::active(app, *id)) {
        app.of::<Sites>().on_job(job, || {
            let mut rec = rec::load(job);
            let before = json!(rec);
            for s in &mut rec.sites {
                app.of::<Sites>().on_repo(s.origin.clone(), || age(s, job));
                if !origins.contains(&s.origin) {
                    origins.push(s.origin.clone());
                }
            }
            if json!(rec) != before {
                rec::save(app, &rec);
            }
        });
    }
    origins.iter().filter(|o| o.is_dir()).for_each(|o| safe::prune(o));
}

fn age(s: &mut Site, job: i64) {
    let at = s.held_at.or(s.merged_at).unwrap_or(s.opened);
    let old = |days: f64| now() - at > days * DAY;
    match s.state {
        State::Held if s.standing() && old(HELD_DAYS) => {
            let _ = put_away(s, job);
        }
        State::Open if s.standing() && old(OPEN_DAYS) && put_away(s, job).is_ok() => s.state = State::Left,
        State::Merged if s.merged_elsewhere => {}
        State::Merged | State::Empty | State::Dropped | State::Undone => {
            if s.standing() {
                clear(s);
            }
            // 하루는 남겨 둔다. 합친 뒤에 PR 을 만들 수 있다
            if s.state != State::Dropped && !s.branch_gone && !s.standing() && old(OPEN_DAYS) {
                drop_branch(s, job, false);
            }
        }
        _ => {}
    }
}

/// days 일 넘게 손대지 않은 자리를 치운다. 치운 수.
pub fn clean(app: &A, days: i64) -> usize {
    let mut n = 0;
    for job in rec::jobs().into_iter().filter(|id| !super::active(app, *id)) {
        app.of::<Sites>().on_job(job, || {
            let mut rec = rec::load(job);
            let mut hit = false;
            for s in rec.sites.iter_mut().filter(|s| matches!(s.state, State::Open | State::Held) && s.standing() && still(&s.dir) > days as f64 * DAY) {
                if put_away(s, job).is_err() {
                    continue;
                }
                s.state = if s.state == State::Held { State::Held } else { State::Left };
                s.why.get_or_insert_with(|| "오래된 작업 폴더를 정리했어요(브랜치는 남아 있어요)".into());
                (hit, n) = (true, n + 1);
            }
            if hit {
                rec::save(app, &rec);
            }
        });
    }
    *app.of::<Sites>().space.lock() = None;
    n
}

/// 손대지 않은 지 몇 초.
fn still(dir: &Path) -> f64 {
    let at = fs::metadata(dir).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    at.map_or(0.0, |t| now() - t.as_secs_f64())
}

/// 자리의 수와 크기. 다 세려면 오래 걸려 10분 동안 기억한다.
pub fn space(app: &A, fresh: bool) -> Value {
    let sites = app.of::<Sites>();
    if let Some((_, v)) = sites.space.lock().as_ref().filter(|(at, _)| !fresh && now() - at < SPACE_SEC) {
        return v.clone();
    }
    let dirs = |p: &Path| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let all: Vec<_> = dirs(&root()).iter().flat_map(|job| dirs(job)).collect();
    let size: u64 = all.iter().map(|d| weight(d)).sum();
    let old = all.iter().filter(|d| still(d) > 3.0 * DAY).count();
    let gb = size as f64 / 1e9;
    let word = if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{} MB", (size / 1_000_000).max(1)) };
    let say = if all.is_empty() { "plop 작업 폴더가 없어요".into() } else { format!("plop 작업 폴더 {}개 · {word}", all.len()) };
    let v = json!({"n": all.len(), "gb": (gb * 100.0).round() / 100.0, "old": old, "say": say});
    *sites.space.lock() = Some((now(), v.clone()));
    v
}

fn weight(dir: &Path) -> u64 {
    let of = |e: fs::DirEntry| match e.file_type() {
        Ok(t) if t.is_dir() => weight(&e.path()),
        Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
        _ => 0,
    };
    fs::read_dir(dir).into_iter().flatten().flatten().map(of).sum()
}

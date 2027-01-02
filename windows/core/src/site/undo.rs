//! 원본에 합친 것을 되돌린다(server/worksite.py 의 undo). 지우지 않고, 되돌리는 커밋을 하나 더 얹는다.
use super::git::{git, name_tag};
use super::rec::{Rec, Round, Site, State};
use super::{safe, tidy, Sites};
use crate::app::A;
use crate::util::now;
use std::path::Path;

/// 되돌린 끝: 된 것과 안 된 것을 말로.
#[derive(Debug, Default)]
pub struct Undone {
    pub done: Vec<String>,
    pub failed: Vec<String>,
}

/// 이 일이 원본에 넣은 것을 나중 것부터 모두 되돌린다. 한 곳이 안 되면 그곳은 그대로 두고 까닭을 적는다.
pub fn undo(app: &A, rec: &mut Rec) -> Undone {
    let mut out = Undone::default();
    for s in &mut rec.sites {
        app.of::<Sites>().on_repo(s.origin.clone(), || one(s, rec.job, &mut out));
    }
    if out.done.is_empty() && out.failed.is_empty() {
        out.failed.push("원본에 합친 내용이 없어서 되돌릴 것이 없어요".into());
    }
    out
}

fn one(s: &mut Site, job: i64, out: &mut Undone) {
    if matches!(s.state, State::Open | State::Held) {
        if let Err(why) = tidy::put_away(s, job) {
            out.failed.push(format!("{}: {why}", s.name));
            return;
        }
        s.state = State::Dropped;
        out.done.push(format!("{}: 합치기 전이던 작업 폴더를 정리했어요", s.name));
    }
    for r in s.rounds.iter_mut().rev().filter(|r| r.reverted.is_none()) {
        match back(&s.origin, r, job) {
            Ok(true) => out.done.push(format!("{}: 합친 것을 되돌렸어요(파일 {}개)", s.name, r.files.len())),
            Ok(false) => {}
            Err(why) => {
                out.failed.push(format!("{}: {why} 못 되돌렸어요", s.name));
                break;
            }
        }
    }
    if !s.rounds.is_empty() && s.rounds.iter().all(|r| r.reverted.is_some()) {
        s.state = State::Undone;
    }
}

/// 원본이 그 가지에 있고 하다 만 것이 없나.
fn stands(origin: &Path, branch: &str) -> Result<(), String> {
    let cur = git(origin).word(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    if cur.as_deref() != Some(branch) {
        return Err(format!("원본이 다른 브랜치({})에 있어서", cur.unwrap_or_else(|| "브랜치 없음".into())));
    }
    if safe::busy(origin) {
        return Err("원본 폴더에서 하던 합치기가 끝나지 않아서".into());
    }
    Ok(())
}

/// 한 번 합친 것을 되돌린다. 원본에서 이미 사라진 것이면 false.
fn back(origin: &Path, r: &mut Round, job: i64) -> Result<bool, String> {
    stands(origin, &r.branch)?;
    let g = git(origin);
    if !g.ok(&["merge-base", "--is-ancestor", &r.merge, "HEAD"]) {
        r.reverted = Some("gone".into());
        return Ok(false);
    }
    r.reverted = revert(origin, job, &["-m", "1", &r.merge])?;
    r.reverted_at = Some(now());
    Ok(true)
}

/// 되돌린 것을 다시 넣는다: 되돌린 커밋을 되돌린다.
pub fn redo(app: &A, rec: &mut Rec) -> Undone {
    let (mut out, job) = (Undone::default(), rec.job);
    for s in rec.sites.iter_mut().filter(|s| s.state == State::Undone) {
        app.of::<Sites>().on_repo(s.origin.clone(), || again(s, job, &mut out));
    }
    if out.done.is_empty() && out.failed.is_empty() {
        out.failed.push("다시 넣을 것이 없어요".into());
    }
    out
}

fn again(s: &mut Site, job: i64, out: &mut Undone) {
    for r in &mut s.rounds {
        let Some(gone) = r.reverted.clone().filter(|c| c != "gone") else { continue };
        let ready = stands(&s.origin, &r.branch);
        match ready.and_then(|()| revert(&s.origin, job, &[&gone])) {
            Ok(_) => {
                (r.reverted, r.reverted_at) = (None, None);
                out.done.push(format!("{}: 되돌린 내용을 다시 합쳤어요(파일 {}개)", s.name, r.files.len()));
            }
            Err(why) => {
                out.failed.push(format!("{}: {why} 다시 합치지 못했어요", s.name));
                break;
            }
        }
    }
    if s.rounds.iter().any(|r| r.reverted.is_none()) {
        s.settled(State::Merged);
    }
}

/// 되돌리는 커밋 하나를 얹고 그 번호를 준다. 안 되면 원본은 그대로다.
pub(super) fn revert(origin: &Path, job: i64, what: &[&str]) -> Result<Option<String>, String> {
    let g = git(origin);
    safe::backup(origin, job, "되돌리기 전");
    let mut args = name_tag(origin);
    args.extend(["revert", "--no-edit"]);
    args.extend(what);
    let said = g.long(&args);
    if !said.ok() {
        // 시작도 못 했으면 물릴 것이 없다
        if g.ok(&["rev-parse", "--verify", "--quiet", "REVERT_HEAD"]) {
            g.run(&["revert", "--abort"]);
        }
        let all = format!("{}{}", said.err, said.out);
        return Err(match () {
            _ if all.contains("local changes") || all.contains("untracked working tree") => "원본의 같은 파일에 저장하지 않은 변경 내용이 있어서",
            _ if all.to_lowercase().contains("conflict") => "뒤에 다른 작업이 같은 곳을 또 바꿔서",
            _ => "Git이 거절해서",
        }
        .into());
    }
    Ok(g.word(&["rev-parse", "HEAD"]))
}

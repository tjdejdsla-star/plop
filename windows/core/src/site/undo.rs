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
        out.failed.push("이 일이 원본에 넣은 것이 없어서 되돌릴 게 없어요".into());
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
        out.done.push(format!("{}: 합치기 전이던 자리를 치웠어요", s.name));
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

/// 한 번 합친 것을 되돌린다. 원본에서 이미 사라진 것이면 false.
fn back(origin: &Path, r: &mut Round, job: i64) -> Result<bool, String> {
    let g = git(origin);
    let cur = g.word(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    if cur.as_deref() != Some(r.branch.as_str()) {
        return Err(format!("원본 폴더가 다른 가지({})에 있어서", cur.unwrap_or_else(|| "가지 없음".into())));
    }
    if safe::busy(origin) {
        return Err("원본 폴더에서 하던 합치기가 끝나지 않아서".into());
    }
    if !g.ok(&["merge-base", "--is-ancestor", &r.merge, "HEAD"]) {
        r.reverted = Some("gone".into());
        return Ok(false);
    }
    safe::backup(origin, job, "되돌리기 전");
    let mut args = name_tag(origin);
    args.extend(["revert", "-m", "1", "--no-edit", &r.merge]);
    let said = g.long(&args);
    if !said.ok() {
        // 시작도 못 했으면 물릴 것이 없다
        if g.ok(&["rev-parse", "--verify", "--quiet", "REVERT_HEAD"]) {
            g.run(&["revert", "--abort"]);
        }
        let all = format!("{}{}", said.err, said.out);
        return Err(match () {
            _ if all.contains("local changes") || all.contains("untracked working tree") => "원본 폴더에 저장 안 한 바뀜이 같은 파일에 있어서",
            _ if all.to_lowercase().contains("conflict") => "뒤에 다른 작업이 같은 곳을 또 바꿔서",
            _ => "git 이 거절해서",
        }
        .into());
    }
    r.reverted = g.word(&["rev-parse", "HEAD"]);
    r.reverted_at = Some(now());
    Ok(true)
}

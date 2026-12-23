//! 원본 폴더를 건드리기 앞에 보는 것(server/guard.py 의 backup·prune).
//! 사람이 고치던 것은 git 의 stash 와 같은 모양으로 떠서 숨은 이름(refs/plop/backup)에 매어 둔다. 폴더는 그대로다.
use super::git::git;
use crate::util::now;
use std::path::Path;

const PLACE: &str = "refs/plop/backup";
const KEEP_SEC: f64 = 14.0 * 86400.0;

/// 하다 만 합치기나 옮기기가 있나. 있으면 사람의 것이라 손대지 않는다.
pub fn busy(origin: &Path) -> bool {
    const MARKS: [&str; 6] = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "sequencer"];
    let git = git(origin);
    let unsettled = !git.names(&["diff", "--name-only", "--diff-filter=U", "-z"]).is_empty();
    unsettled || git.word(&["rev-parse", "--absolute-git-dir"]).is_some_and(|d| MARKS.iter().any(|m| Path::new(&d).join(m).exists()))
}

/// 저장하지 않은 것을 떠 둔다. 떠 둘 것이 있었으면 그 커밋.
pub fn backup(origin: &Path, job: i64, why: &str) -> Option<String> {
    let mut args = super::git::name_tag(origin);
    let words = format!("plop 백업 일 {job} ({why})");
    args.extend(["stash", "create", &words]);
    let kept = git(origin).word(&args)?;
    pin(origin, job, &kept);
    Some(kept)
}

/// 커밋 하나를 두 주 동안 잃지 않게 매어 둔다.
pub fn pin(origin: &Path, job: i64, commit: &str) {
    git(origin).run(&["update-ref", &format!("{PLACE}/{job}-{}", (now() * 1000.0) as i64), commit]);
}

/// 오래된 것을 푼다.
pub fn prune(origin: &Path) {
    let git = git(origin);
    for name in git.text(&["for-each-ref", PLACE, "--format=%(refname)"]).unwrap_or_default().lines() {
        let at = name.rsplit('-').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0) / 1000.0;
        if now() - at > KEEP_SEC {
            git.run(&["update-ref", "-d", name]);
        }
    }
}

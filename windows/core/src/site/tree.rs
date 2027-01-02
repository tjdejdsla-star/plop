//! 자리의 파일들을 나무 하나로 담고, 담아 둔 나무로 되돌린다(server/worksite.py 의 tree).
//! 담을 때는 담을 파일의 목록(index)을 따로 써서, 가지와 기록과 하던 목록은 그대로다.
use super::git::{git, native};
use super::rec::{self, State};
use super::safe;
use crate::store::Row;
use crate::util::*;
use std::path::{Path, PathBuf};

/// 지금 열려 있는 자리.
pub struct Open {
    pub name: String,
    pub dir: PathBuf,
    pub branch: String,
    /// 시작할 때의 커밋
    pub base: String,
    /// 원본에 한 번 넣고 다시 연 자리인가
    pub again: bool,
}

pub fn open_now(j: &Row) -> Vec<Open> {
    let sites = rec::load(rec::owner(j)).sites.into_iter().filter(|s| s.state == State::Open && s.standing());
    sites.map(|s| Open { name: s.name, dir: s.dir, branch: s.branch, base: s.base, again: !s.rounds.is_empty() }).collect()
}

/// 지금 파일들의 나무. 안 되면 None.
pub fn tree(dir: &Path) -> Option<String> {
    let own = native(&git(dir).word(&["rev-parse", "--absolute-git-dir"])?);
    let list = own.join(format!("plop-tree-{}", token(6)));
    let _ = std::fs::copy(own.join("index"), &list); // 바뀌지 않은 파일은 다시 읽지 않는다
    let g = git(dir).with_index(&list);
    let made = g.long(&["add", "-A"]).ok().then(|| g.long(&["write-tree"])).filter(|o| o.ok()).map(|o| o.out.trim().to_string());
    let _ = std::fs::remove_file(&list);
    made
}

/// 지금 서 있는 커밋.
pub fn head_of(dir: &Path) -> Option<String> {
    git(dir).word(&["rev-parse", "--verify", "--quiet", "HEAD"])
}

/// 파일을 그 나무로, 가지를 그때의 커밋(at)으로 함께 되돌린다. 되면 true.
/// 파일만 되돌리면 그사이 받은 원본이 가지의 기록에는 있고 파일에는 없어서, 합칠 때 다른 일이 바꾼 것을 되돌리는 셈이 된다.
/// 가지를 먼저 옮긴다. 파일을 되돌리다 멈춰도 그런 모습은 남지 않는다.
pub fn back(site: &Open, job: i64, tree: &str, at: &str) -> bool {
    let (g, name) = (git(&site.dir), format!("refs/heads/{}", site.branch));
    let Some(was) = head_of(&site.dir) else { return false };
    if was != at {
        safe::pin(&site.dir, job, &was);
        // 가지를 떠나 있었으면 먼저 이 일의 가지로 돌아온다. 합칠 때는 그 가지를 본다
        if g.word(&["symbolic-ref", "--quiet", "HEAD"]).as_ref() != Some(&name)
            && !(g.ok(&["rev-parse", "--verify", "--quiet", &name]) && g.ok(&["symbolic-ref", "HEAD", &name]))
        {
            return false;
        }
    }
    // 하다 만 합치기도 여기서 함께 그만둔다. 파일은 아직 그대로다
    g.long(&["reset", "-q", at]).ok() && g.long(&["add", "-A"]).ok() && g.long(&["read-tree", "-u", "--reset", tree]).ok()
}

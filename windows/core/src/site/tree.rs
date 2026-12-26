//! 자리의 파일들을 나무 하나로 담고, 담아 둔 나무로 되돌린다(server/worksite.py 의 tree).
//! 담을 파일의 목록(index)을 따로 써서, 가지와 기록과 하던 목록은 그대로다.
use super::git::{git, native};
use super::rec::{self, State};
use crate::store::Row;
use crate::util::*;
use std::path::{Path, PathBuf};

/// 지금 열려 있는 자리.
pub struct Open {
    pub name: String,
    pub dir: PathBuf,
    /// 시작할 때의 커밋
    pub base: String,
}

pub fn open_now(j: &Row) -> Vec<Open> {
    let sites = rec::load(rec::owner(j)).sites.into_iter().filter(|s| s.state == State::Open && s.standing());
    sites.map(|s| Open { name: s.name, dir: s.dir, base: s.base }).collect()
}

/// 지금 파일들의 나무. want 를 주면 파일을 그 나무대로 바꾼 뒤의 것이다. 안 되면 None.
pub fn tree(dir: &Path, want: Option<&str>) -> Option<String> {
    let own = native(&git(dir).word(&["rev-parse", "--absolute-git-dir"])?);
    let list = own.join(format!("plop-tree-{}", token(6)));
    let _ = std::fs::copy(own.join("index"), &list); // 바뀌지 않은 파일은 다시 읽지 않는다
    let g = git(dir).with_index(&list);
    let did = |args: &[&str]| g.long(args).ok().then_some(());
    let made = did(&["add", "-A"])
        .and_then(|()| want.map_or(Some(()), |w| did(&["read-tree", "-u", "--reset", w])))
        .and_then(|()| Some(g.long(&["write-tree"])).filter(|o| o.ok()))
        .map(|o| o.out.trim().to_string());
    let _ = std::fs::remove_file(&list);
    made
}

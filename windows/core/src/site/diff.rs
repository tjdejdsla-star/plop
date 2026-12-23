//! 변경 창이 볼 것: 저장소마다 어느 폴더에서 무엇과 무엇을 견주면 이 일이 바꾼 것인가(server/expert.py 의 _ranges).
use super::git::git;
use super::rec::{self, owner, Site};
use crate::store::Row;
use std::path::PathBuf;

/// 견줄 두 자리.
#[derive(Debug, PartialEq)]
pub struct View {
    pub name: String,
    pub branch: String,
    /// git 을 부를 폴더
    pub root: PathBuf,
    pub base: String,
    /// 없으면 폴더에 있는 지금 그대로(커밋하지 않은 것까지)
    pub tip: Option<String>,
}

/// 이 일이 자리에서 고친 것들. 자리를 쓰지 않은 일이면 빈 목록.
pub fn views(j: &Row) -> Vec<View> {
    rec::load(owner(j)).sites.iter().filter_map(view).collect()
}

pub(super) fn view(s: &Site) -> Option<View> {
    let of = |root: PathBuf, base: String, tip: Option<String>| View { name: s.name.clone(), branch: s.branch.clone(), root, base, tip };
    if s.state.waits() {
        // 최신 원본을 받아 겹침을 푼 뒤에도 이 일이 고친 것만 보이게, 갈라진 자리를 그때그때 찾는다
        let main = s.base_branch.clone().unwrap_or_else(|| s.base.clone());
        let base = git(&s.origin).word(&["merge-base", &main, &s.branch]).unwrap_or_else(|| s.base.clone());
        return Some(if s.standing() { of(s.dir.clone(), base, None) } else { of(s.origin.clone(), base, Some(s.branch.clone())) });
    }
    let last = s.rounds.last()?;
    Some(of(s.origin.clone(), last.before.clone(), Some(last.merge.clone())))
}

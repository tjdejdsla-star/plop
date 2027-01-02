//! 자리를 낼 수 있는 저장소인지 본다(server/worksite.py 의 top_of·exempt).
//! 낼 수 없으면 일은 예전처럼 그 폴더에서 바로 한다. 사람이 알아 두면 좋은 까닭은 말로 남긴다.
use super::git::{git, native, same, within};
use super::root;
use crate::{conf, os};
use std::path::{Path, PathBuf};

const NO_COMMIT: &str =
    "이 저장소에는 아직 커밋이 없어 원래 폴더에서 바로 작업해요. 첫 커밋을 하면 다음부터는 별도 폴더에서 작업하고, 한 번에 되돌릴 수 있어요.";
const NESTED: &str = "이 저장소에는 다른 저장소(서브모듈)가 들어 있어 원래 폴더에서 바로 해요.";
const BIG: &str = "저장소가 커서 원래 폴더에서 바로 해요.";
const NO_ROOM: &str = "디스크에 남은 곳이 적어 원래 폴더에서 바로 해요.";

const FILES_MAX: usize = 100_000;
const BYTES_MAX: u64 = 4 << 30;
/// 자리를 낸 뒤에도 남겨 둘 곳
const SPARE: u64 = 2 << 30;

/// 일할 저장소와 그 안의 폴더.
#[derive(Clone, Debug)]
pub struct Repo {
    pub top: PathBuf,
    /// 저장소의 맨 위에서 바로 하면 빈 글
    pub sub: String,
}

/// 자리를 낼 저장소. 없으면 까닭(말할 것이 없으면 빈 글).
pub fn find(folder: &Path) -> Result<Repo, &'static str> {
    let g = git(folder);
    let top = native(&g.word(&["rev-parse", "--show-toplevel"]).ok_or("")?);
    // 집 폴더나 작업 폴더를 통째로 저장소로 쓰면 온갖 것이 함께 딸려 온다
    if same(&top, &conf::home()) || same(&top, &conf::work_dir()) || within(&top, &root()) {
        return Err("");
    }
    let sub = g.text(&["rev-parse", "--show-prefix"]).ok_or("")?.trim_end_matches('/').to_string();
    let g = git(&top);
    if !g.ok(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]) {
        return Err(NO_COMMIT);
    }
    // 아직 커밋하지 않은 하위 폴더는 자리에 없다
    if !sub.is_empty() && g.text(&["cat-file", "-t", &format!("HEAD:{sub}")]).as_deref() != Some("tree") {
        return Err("");
    }
    if g.ok(&["cat-file", "-e", "HEAD:.gitmodules"]) {
        return Err(NESTED);
    }
    roomy(&top)?;
    Ok(Repo { top, sub })
}

/// 한 벌 더 펼쳐도 될 만한 크기인가.
fn roomy(top: &Path) -> Result<(), &'static str> {
    let list = git(top).long(&["ls-tree", "-r", "-l", "--full-tree", "HEAD"]).out;
    let size = |line: &str| line.split_whitespace().nth(3).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    let (files, bytes) = list.lines().fold((0, 0), |(n, sum), line| (n + 1, sum + size(line)));
    if files > FILES_MAX || bytes > BYTES_MAX {
        return Err(BIG);
    }
    match os::disk(&conf::work_dir()) {
        Some((free, _)) if free < bytes + SPARE => Err(NO_ROOM),
        _ => Ok(()),
    }
}

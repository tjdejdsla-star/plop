//! GitHub 저장소를 이 컴퓨터에 받아 둔 폴더들과, 거기에 요즘 손댄 사람이나 AI 가 있는지.
use super::known::{catalog, Spot};
use super::{look, place::Ground, Folders};
use crate::os;
use crate::prelude::*;
use crate::site::{self, git::git};
use crate::threads::text::rx;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 폴더 안에서 돌면 누가 그 코드를 만지는 중인 프로그램
const HANDS: [&str; 6] = ["claude", "codex", "gemini", "agy", "xcodebuild", "swift-frontend"];

rx!(FROM, r#"(?s)\[remote "origin"\][^\[]*?\burl\s*=\s*\S*?\bgithub\.com[:/]+([\w.-]+/[\w.-]+?)(?:\.git)?/?\s*?(?:\n|$)"#);

/// 이 폴더를 받아 온 저장소("나/앱").
fn cloned_from(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(".git/config")).ok()?;
    Some(FROM.captures(&text)?[1].to_lowercase())
}

/// 그 저장소를 받아 둔 폴더들.
pub fn of(app: &A, repo: &str) -> Vec<PathBuf> {
    let near = look::around(&app.of::<Folders>().looks, &Ground::now(), false, false);
    let known = catalog(&app.store, &Spot::default()).into_iter().map(|k| PathBuf::from(k.path));
    let all: HashSet<PathBuf> = near.paths.iter().cloned().chain(known).filter_map(|p| std::fs::canonicalize(p).ok()).collect();
    all.into_iter().filter(|p| cloned_from(p).is_some_and(|r| r == repo.to_lowercase())).collect()
}

/// 딸린 작업 폴더까지 보아 since 뒤로 손댄 곳이 있는가: 안에서 도는 AI 와 빌드, 새 커밋, 고친 파일.
pub fn in_use(dirs: &[PathBuf], since: f64) -> bool {
    if dirs.is_empty() {
        return false;
    }
    let hands = |p: &os::Process| HANDS.contains(&p.name.to_lowercase().trim_end_matches(".exe"));
    let at: Vec<PathBuf> = os::processes().iter().filter(|p| hands(p)).filter_map(|p| os::folder(p.pid)).collect();
    dirs.iter().any(|dir| {
        let last = git(dir).word(&["for-each-ref", "--sort=-committerdate", "--count=1", "--format=%(committerdate:unix)", "refs/heads"]);
        last.and_then(|t| t.parse::<f64>().ok()).is_some_and(|t| t >= since)
            || trees(dir).iter().any(|tree| at.iter().any(|p| site::git::within(p, tree)) || touched(tree, since))
    })
}

fn trees(dir: &Path) -> Vec<PathBuf> {
    let list = git(dir).text(&["worktree", "list", "--porcelain"]).unwrap_or_default();
    list.lines().filter_map(|l| l.strip_prefix("worktree ")).map(site::git::native).collect()
}

/// 저장하지 않은 바뀜 가운데 since 뒤에 고친 것이 있나.
fn touched(tree: &Path, since: f64) -> bool {
    let names = git(tree).names(&["status", "--porcelain", "-z", "--no-renames", "--untracked-files=normal"]);
    let when = |p: PathBuf| p.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok();
    names.iter().filter_map(|n| when(tree.join(n.get(3..)?))).any(|t| t.as_secs_f64() >= since)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_is_in_use_only_while_someone_works_on_it() {
        let p = crate::testing::Plop::new();
        let dir = crate::temp::folder("clones");
        super::super::known::keep(p.store(), "앱 사본", Some(&json!({"path": dir})));
        let g = git(&dir);
        assert!(g.ok(&["init", "-q"]) && g.ok(&["remote", "add", "origin", "git@github.com:Me/app.git"]));
        write_file(&dir.join("a.txt"), b"1").unwrap();
        assert!(g.ok(&["add", "-A"]) && g.ok(&["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-q", "-m", "a"]));
        let found = of(&p.app, "me/App");
        assert_eq!(found, [std::fs::canonicalize(&dir).unwrap()]);
        assert!(of(&p.app, "me/app2").is_empty());
        assert!(in_use(&found, now() - 60.0), "방금 커밋했다");
        assert!(!in_use(&found, now() + 60.0), "그 뒤로는 조용하다");
        write_file(&dir.join("고치는 중.txt"), b"2").unwrap();
        assert!(touched(&dir, now() - 60.0) && !touched(&dir, now() + 60.0));
    }
}

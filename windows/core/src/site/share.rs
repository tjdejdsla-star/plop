//! 원본과 함께 쓰는 폴더(server/worksite.py 의 share). node_modules 처럼 크고 다시 만드는 데 오래 걸리는 것을 링크로 잇는다.
use super::git::git;
use super::rec::Site;
use crate::os;
use std::io::Write;
use std::path::Path;

/// 원본에 있는 것만 잇는다. 이은 것들을 준다.
pub fn link(origin: &Path, site: &Path, names: &[String]) -> Vec<String> {
    names.iter().filter(|n| one(origin, site, n)).cloned().collect()
}

fn one(origin: &Path, site: &Path, name: &str) -> bool {
    let (from, to) = (origin.join(name), site.join(name));
    if !from.exists() || to.symlink_metadata().is_ok() || to.parent().is_none_or(|p| std::fs::create_dir_all(p).is_err()) {
        return false;
    }
    os::link(&from, &to).is_ok()
        && (hidden(site, name) || {
            drop(&to);
            false
        })
}

/// 링크는 폴더가 아니라서 .gitignore 의 'node_modules/' 에 걸리지 않는다. 커밋에 섞이지 않게 이 PC 만의 목록에 적는다.
fn hidden(site: &Path, name: &str) -> bool {
    let g = git(site);
    let kept = || g.ok(&["check-ignore", "-q", "--", name]);
    if kept() {
        return true;
    }
    let Some(list) = g.word(&["rev-parse", "--path-format=absolute", "--git-path", "info/exclude"]).map(|p| super::git::native(&p)) else { return false };
    let line = format!("\n/{}\n", name.replace('\\', "/"));
    let _ = list.parent().map(std::fs::create_dir_all);
    std::fs::OpenOptions::new().create(true).append(true).open(list).and_then(|mut f| f.write_all(line.as_bytes())).is_ok() && kept()
}

/// 자리를 치우기 앞에 링크부터 뗀다. 윈도우의 옛 git 은 정션을 따라 들어가 원본까지 지운다.
pub fn unlink(s: &Site) {
    s.shared.iter().for_each(|n| drop(&s.dir.join(n)));
}

/// 링크만 뗀다. 진짜 폴더로 바뀌어 있으면 비어 있지 않아 지워지지 않는다.
fn drop(link: &Path) {
    let is_file = link.symlink_metadata().is_ok_and(|m| m.is_file());
    if !is_file && std::fs::remove_file(link).is_err() {
        let _ = std::fs::remove_dir(link);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp;

    #[test]
    fn a_shared_folder_is_used_but_never_committed_or_lost() {
        let top = temp::folder("share");
        let (origin, site) = (top.join("앱"), top.join("자리"));
        std::fs::create_dir_all(origin.join("node_modules/a")).unwrap();
        std::fs::write(origin.join("node_modules/a/x.js"), "1").unwrap();
        std::fs::write(origin.join(".gitignore"), "node_modules/\n").unwrap();
        let g = git(&origin);
        assert!(g.ok(&["init", "-q"]) && g.ok(&["add", "-A"]));
        assert!(g.ok(&["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-qm", "처음"]));
        assert!(g.ok(&["worktree", "add", "-q", "-b", "일", &site.to_string_lossy()]));
        let made = link(&origin, &site, &["node_modules".into(), "없는 폴더".into()]);
        assert_eq!(made, ["node_modules"]);
        assert!(site.join("node_modules/a/x.js").is_file());
        git(&site).run(&["add", "-A"]);
        assert_eq!(git(&site).text(&["status", "--porcelain"]).as_deref(), Some(""));
        unlink(&Site { dir: site.clone(), shared: made, ..Site::default() });
        assert!(!site.join("node_modules").exists() && origin.join("node_modules/a/x.js").is_file());
    }
}

//! 원본에만 있는 파일(.env 처럼 git 이 무시하는 것)을 자리에도 둔다(server/worksite.py 의 _copy_ignored).
//! 없으면 자리에서 켜 볼 수 없는 앱이 많다. 다시 만들 수 있는 것과 큰 것은 두고 온다.
use super::git::git;
use std::fs;
use std::io;
use std::path::Path;

const SKIP: &[&str] = &[
    "node_modules",
    "build",
    ".build",
    "dist",
    "out",
    "target",
    "bin",
    "obj",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    "coverage",
    ".gradle",
    ".dart_tool",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".vs",
    ".idea",
    "Pods",
    "DerivedData",
    ".swiftpm",
    "xcuserdata",
    ".DS_Store",
    "Thumbs.db",
];
const FILE_MAX: u64 = 5 << 20;
const DIR_MAX: u64 = 20 << 20;
const COUNT: usize = 300;

/// 옮겨 온 수.
pub fn ignored(origin: &Path, site: &Path) -> usize {
    let names = git(origin).names(&["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"]);
    let mut n = 0;
    for name in names.iter().map(|x| x.trim_end_matches('/')) {
        if n >= COUNT {
            break;
        }
        let (from, to) = (origin.join(name), site.join(name));
        // 링크는 원본의 것을 가리키고 있어, 베끼면 자리에서 고친 것이 원본에 닿는다
        let link = fs::symlink_metadata(&from).is_ok_and(|m| m.file_type().is_symlink());
        if link || to.exists() || name.split('/').any(|p| SKIP.contains(&p)) || weight(&from) > limit(&from) {
            continue;
        }
        n += copy(&from, &to).is_ok() as usize;
    }
    n
}

fn limit(p: &Path) -> u64 {
    if p.is_dir() {
        DIR_MAX
    } else {
        FILE_MAX
    }
}

/// 크기. 넘치면 세다 만다.
fn weight(p: &Path) -> u64 {
    if !p.is_dir() {
        return fs::metadata(p).map_or(u64::MAX, |m| m.len());
    }
    let mut sum = 0;
    for e in children(p) {
        sum += weight(&e.path());
        if sum > DIR_MAX {
            break;
        }
    }
    sum
}

fn children(dir: &Path) -> impl Iterator<Item = fs::DirEntry> {
    let real = |e: &fs::DirEntry| e.file_type().is_ok_and(|t| !t.is_symlink());
    fs::read_dir(dir).into_iter().flatten().flatten().filter(real).filter(|e| !SKIP.contains(&&*e.file_name().to_string_lossy()))
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        fs::create_dir_all(to.parent().unwrap_or(to))?;
        return fs::copy(from, to).map(|_| ());
    }
    fs::create_dir_all(to)?;
    children(from).try_for_each(|e| copy(&e.path(), &to.join(e.file_name())))
}

//! 이름이 맞는 폴더 찾기. 홈 전체를 뒤지지 않고 프로젝트를 모아 두는 자리만, 짧은 시간 안에서 얕게 본다.
use super::place::{called, name_of, Ground};
use super::words::{alias, common, norm};
use crate::os;
use parking_lot::Mutex;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 홈 아래에서 프로젝트를 모아 두는 이름들. 마지막은 Visual Studio 가 쓰는 자리.
const HOMES: [&str; 14] =
    ["Developer", "Projects", "Code", "src", "workspace", "Repos", "GitHub", "git", "Work", "dev", "Sites", "개발", "프로젝트", "source/repos"];
/// 문서 폴더 아래(GitHub Desktop 이 받아 두는 곳)와 드라이브 바로 아래에서 보는 이름들.
const SHELVES: [&str; 14] =
    ["GitHub", "GitLab", "Projects", "Developer", "Code", "Repos", "Workspace", "Work", "src", "git", "dev", "개발", "프로젝트", "저장소"];
const PATIENCE: Duration = Duration::from_millis(360);
const FRESH: Duration = Duration::from_secs(20);
const MOST_DIRS: usize = 240;
const MOST_ROWS: usize = 3200;

/// 찾은 폴더의 이름들과, 볼 수 없던 곳이 있었나.
#[derive(Debug, Default)]
pub struct Seen {
    pub paths: Vec<PathBuf>,
    pub denied: bool,
}

type Kept = Option<(Instant, Ground, Arc<Seen>)>;

/// 방금 둘러본 것. 화면은 찾은 다음에 보내므로 같은 것을 두 번 묻는다.
#[derive(Default)]
pub struct Looks {
    kept: Mutex<[Kept; 2]>,
}

/// 폴더 하나 아래에 있는 폴더들의 이름만 읽는다.
fn children(dir: &Path, most: usize) -> std::io::Result<Vec<(String, PathBuf, bool)>> {
    if os::asks_first(dir) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let rows = std::fs::read_dir(dir)?.flatten().take(most).filter_map(|e| {
        let kind = e.file_type().ok()?;
        (kind.is_dir() || kind.is_symlink()).then(|| (e.file_name().to_string_lossy().into_owned(), e.path(), kind.is_symlink()))
    });
    Ok(rows.collect())
}

fn denied(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::PermissionDenied
}

/// 프로젝트가 놓이는 자리와 거기서 몇 칸까지 볼지.
fn roots(g: &Ground, wide: bool) -> Vec<(PathBuf, usize)> {
    // macOS 는 다른 디스크를 열 때 사람에게 허용을 묻는다. 거기는 사람이 적거나 이어 둔 폴더만 연다
    let drives: &[PathBuf] = if cfg!(target_os = "macos") { &[] } else { &g.drives };
    let mut out = vec![(g.work.clone(), 2), (g.shop.join("projects"), 1)];
    out.extend(HOMES.iter().map(|n| (g.home.join(n), 2)));
    out.extend(drives.iter().flat_map(|d| SHELVES.iter().map(move |n| (d.join(n), 2))));
    if wide {
        out.extend([(g.docs.clone(), 3), (g.desktop.clone(), 1), (g.downloads.clone(), 1)]);
        out.extend(drives.iter().filter(|d| !g.home.starts_with(d)).map(|d| (d.clone(), 1)));
    }
    out
}

/// 넓게 볼 때(wide)는 사람이 폴더를 고르는 중이다. 문서와 바탕 화면, 다른 드라이브까지 본다.
pub fn around(looks: &Looks, g: &Ground, wide: bool, again: bool) -> Arc<Seen> {
    if let Some((at, ground, seen)) = &looks.kept.lock()[usize::from(wide)] {
        if !again && at.elapsed() < FRESH && ground == g {
            return seen.clone();
        }
    }
    let seen = Arc::new(walk(g, roots(g, wide)));
    looks.kept.lock()[usize::from(wide)] = Some((Instant::now(), g.clone(), seen.clone()));
    seen
}

fn walk(g: &Ground, roots: Vec<(PathBuf, usize)>) -> Seen {
    let start = Instant::now();
    let (mut seen, mut out) = (HashSet::new(), Seen::default());
    let mut pending: VecDeque<(PathBuf, usize)> = roots.into();
    while let Some((dir, depth)) = pending.pop_front() {
        if start.elapsed() > PATIENCE || seen.len() >= MOST_DIRS || out.paths.len() >= MOST_ROWS {
            break;
        }
        let drive = g.drives.contains(&dir);
        let Some(dir) = crate::result::files::real(&dir).filter(|d| drive || g.safe(d, true)) else { continue };
        if !seen.insert(dir.clone()) {
            continue;
        }
        let rows = match children(&dir, 550) {
            Ok(rows) => rows,
            Err(e) => {
                out.denied |= denied(&e);
                continue;
            }
        };
        for (_, path, link) in rows.into_iter().filter(|(_, p, _)| g.safe(p, true)) {
            if depth > 1 && !link && !path.join(".git").exists() {
                pending.push_back((path.clone(), depth - 1));
            }
            out.paths.push(path);
        }
    }
    out
}

/// 말에 나온 이름 그대로인 폴더를 문서 폴더의 개발 자리에서 찾는다. 문서 폴더를 통째로 훑지는 않는다.
pub fn shelved(g: &Ground, names: &[String]) -> Seen {
    let wanted: Vec<String> = names.iter().filter(|n| !common(n)).map(|n| alias(n)).filter(|k| k.chars().count() >= 2).collect();
    let mut out = Seen::default();
    for shelf in SHELVES.iter().map(|n| g.docs.join(n)).filter(|s| !wanted.is_empty() && s.is_dir() && !s.join(".git").exists()) {
        match children(&shelf, 2000) {
            Ok(rows) => out.paths.extend(rows.into_iter().filter(|(_, p, link)| !link && wanted.iter().any(|k| called(p, k))).map(|r| r.1)),
            Err(e) => out.denied |= denied(&e),
        }
    }
    out.paths.truncate(55);
    out
}

/// 바로 아래의 폴더가 곧 프로젝트인 자리인가.
pub fn is_shelf(g: &Ground, dir: &Path) -> bool {
    let name = norm(&name_of(dir));
    let one_of = |list: &[&str]| list.iter().any(|n| norm(n.rsplit('/').next().unwrap_or(n)) == name);
    match dir.parent() {
        Some(p) if p == g.docs => one_of(&SHELVES),
        Some(p) if g.drives.iter().any(|d| d == p) => one_of(&SHELVES),
        Some(p) if p == g.home => one_of(&HOMES) && !["work", "workspace"].contains(&name.as_str()),
        _ => dir == g.shop.join("projects") || dir == g.home.join("source").join("repos"),
    }
}

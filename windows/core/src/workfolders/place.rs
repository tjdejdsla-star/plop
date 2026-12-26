//! 어느 폴더가 일할 곳이 될 수 있나, 그리고 그 폴더를 화면과 AI 에 보일 모양. 이름과 표시 파일만 보고 내용은 읽지 않는다.
use super::words::{self, norm};
use crate::util::*;
use crate::{conf, os, paths};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// 어디에 있든 일할 곳이 아닌 이름(받아 온 것, 지어진 것, 운영체제의 것).
#[rustfmt::skip]
const SKIP: [&str; 36] = [
    "node_modules", "vendor", "target", "build", "dist", "deriveddata", "cache", "caches", "tmp", "temp", "__pycache__", "venv", "pods", "carthage",
    "bower_components", "library", "applications", "system", "private", "bin", "obj", "opt", "usr", "etc", "plop-일자리", "_정리대기", "정리대기",
    "android sdk", "appdata", "application data", "secret", "secrets", "credential", "credentials", "keybox", "system volume information",
];
/// 드라이브 바로 아래에서만 막는 이름. 프로젝트 안에는 같은 이름의 폴더가 있을 수 있다.
const SYSTEM: [&str; 9] = ["windows", "program files", "program files (x86)", "programdata", "users", "recovery", "perflogs", "msocache", "boot"];
/// 홈 바로 아래의 이 폴더들은 그 안의 것만 일할 곳이다.
const SHELVES: [&str; 14] = [
    "documents",
    "desktop",
    "downloads",
    "videos",
    "movies",
    "pictures",
    "music",
    "onedrive",
    "saved games",
    "contacts",
    "favorites",
    "links",
    "searches",
    "3d objects",
];
const MARKS: [(&str, &str); 11] = [
    ("appsscript.json", "Apps Script"),
    ("package.swift", "Swift"),
    ("package.json", "웹·Node.js"),
    ("pyproject.toml", "Python"),
    ("requirements.txt", "Python"),
    ("cargo.toml", "Rust"),
    ("go.mod", "Go"),
    ("pubspec.yaml", "Flutter"),
    ("build.gradle", "Android"),
    ("cmakelists.txt", "C·C++"),
    ("index.html", "웹"),
];
const ENDS: [(&str, &str); 4] = [(".xcodeproj", "Xcode"), (".sln", ".NET"), (".csproj", ".NET"), (".gs", "Apps Script")];
const PAPERS: [&str; 7] = [".pdf", ".docx", ".xlsx", ".pptx", ".hwp", ".hwpx", ".pages"];
/// 한 폴더에서 표시 파일을 찾느라 읽는 이름의 수
const PEEK: usize = 170;

/// 찾을 땅: 홈, 아는 폴더, 드라이브, plop 이 쓰는 자리.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub home: PathBuf,
    pub docs: PathBuf,
    pub desktop: PathBuf,
    pub downloads: PathBuf,
    pub drives: Vec<PathBuf>,
    pub work: PathBuf,
    pub shop: PathBuf,
}

/// 일할 수 있는 폴더 하나.
#[derive(Clone, Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub stamp: String,
    pub via: &'static str,
    pub kind: String,
}

impl Folder {
    pub fn name(&self) -> String {
        name_of(&self.path)
    }

    /// 표시 파일이 있어 프로젝트로 보이나.
    pub fn is_project(&self) -> bool {
        !["폴더", "문서"].contains(&self.kind.as_str())
    }

    pub fn contains(&self, other: &Folder) -> bool {
        self.path != other.path && other.path.starts_with(&self.path)
    }

    /// 마지막으로 바뀐 때. git 저장소면 git 이 마지막으로 만진 때.
    pub fn changed(&self) -> f64 {
        let at = |p: &str| self.path.join(p).metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs_f64());
        [".git/index", ".git/HEAD", ""].iter().find_map(|p| at(p)).unwrap_or(0.0)
    }
}

pub fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 링크를 풀고 `\\?\` 를 뗀 진짜 자리.
fn real(p: &Path) -> Option<PathBuf> {
    crate::result::files::real(p)
}

/// 글자 방향을 뒤집거나 보이지 않는 글자. 이름을 다르게 보이게 할 수 있어 받지 않는다.
fn tricky(c: char) -> bool {
    c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c)
}

impl Ground {
    pub fn now() -> Ground {
        let or = |p: PathBuf| real(&p).unwrap_or(p);
        let home = or(conf::home());
        let [docs, desktop, downloads] = os::known_folders();
        let at = |p: Option<PathBuf>, name: &str| p.map(or).unwrap_or_else(|| home.join(name));
        Ground {
            docs: at(docs, "Documents"),
            desktop: at(desktop, "Desktop"),
            downloads: at(downloads, "Downloads"),
            // 시험은 꽂아 둔 디스크를 둘러보지 않는다
            drives: if cfg!(test) { vec![] } else { os::drives() },
            work: or(conf::work_dir()),
            shop: or(conf::workshop_dir()),
            home,
        }
    }

    /// 홈 아래면 ~ 로 줄인 자리.
    pub fn short(&self, p: &Path) -> String {
        match p.strip_prefix(&self.home) {
            Ok(rest) => Path::new("~").join(rest).to_string_lossy().into_owned(),
            Err(_) => p.to_string_lossy().into_owned(),
        }
    }

    /// 사람이 적은 자리를 진짜 자리로. 온전한 길이 아니거나 `..` 가 있으면 받지 않는다.
    pub fn real(&self, text: &str) -> Option<PathBuf> {
        if text.is_empty() || text.len() > 3000 || text.chars().any(tricky) || !paths::plain(text) {
            return None;
        }
        let p = match text.strip_prefix(['~']).map(|r| r.trim_start_matches(['/', '\\'])) {
            Some(rest) => self.home.join(rest),
            None => PathBuf::from(text),
        };
        if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
            return None;
        }
        real(&p)
    }

    /// 홈이나 드라이브 아래에서의 이름들. 그 밖이면 None.
    fn steps(&self, p: &Path) -> Option<(Vec<String>, bool)> {
        let names = |rest: &Path| rest.components().map(|c| norm(&c.as_os_str().to_string_lossy())).collect::<Vec<_>>();
        if let Ok(rest) = p.strip_prefix(&self.home) {
            return Some((names(rest), true));
        }
        self.drives.iter().find_map(|d| p.strip_prefix(d).ok()).map(|rest| (names(rest), false))
    }

    /// 일할 곳이 될 수 있나. holds 는 그 안을 들여다보기만 할 때(문서 폴더처럼 담는 폴더도 된다).
    pub fn safe(&self, p: &Path, holds: bool) -> bool {
        let Some((names, home)) = self.steps(p) else { return false };
        let Some(first) = names.first() else { return false };
        if names.iter().any(|n| {
            n.is_empty() || n.starts_with(['.', '$']) || SKIP.contains(&n.as_str()) || [".app", ".xcodeproj", ".xcworkspace"].iter().any(|e| n.ends_with(e))
        }) {
            return false;
        }
        if !home && SYSTEM.contains(&first.as_str()) {
            return false;
        }
        let shelf = [&self.docs, &self.desktop, &self.downloads].iter().any(|s| **s == p) || (home && names.len() == 1 && SHELVES.contains(&first.as_str()));
        (holds || !shelf) && !self.blocked(p, &names)
    }

    /// 어느 단계에서도 프로젝트로 삼지 않는 곳: 홈과 디스크의 맨 위, plop 의 자료, 막아 둔 폴더.
    pub fn barred(&self, p: &Path) -> bool {
        let part = |c: Component| if let Component::Normal(n) = c { Some(norm(&n.to_string_lossy())) } else { None };
        let names = self.steps(p).map_or_else(|| p.components().filter_map(part).collect(), |(names, _)| names);
        names.is_empty() || self.blocked(p, &names)
    }

    /// plop 의 자료, 그리고 설정에서 막아 둔 폴더(운영 서버).
    fn blocked(&self, p: &Path, names: &[String]) -> bool {
        if real(&conf::data()).is_some_and(|d| p.starts_with(d)) {
            return true;
        }
        conf::get()["blocked_dirs"].as_array().into_iter().flatten().map(st).any(|raw| {
            let bare = norm(raw).trim_matches(['/', '\\']).to_string();
            let named = !bare.is_empty() && !bare.contains(['/', '\\']) && names.contains(&bare);
            named || self.real(raw).is_some_and(|b| p.starts_with(b))
        })
    }

    /// 이 폴더를 화면에 보일 모양으로. 일할 수 없는 곳이면 None.
    pub fn describe(&self, p: &Path, via: &'static str) -> Option<Folder> {
        let path = real(p)?;
        if !self.safe(&path, false) || !path.is_dir() {
            return None;
        }
        // 아직 허용하지 않은 곳이면 종류만 모르는 채로 둔다. 허용은 그 안에서 일을 시작할 때 묻는다
        let first: BTreeSet<String> = match os::asks_first(&path) {
            true => BTreeSet::new(),
            false => std::fs::read_dir(&path).ok()?.flatten().take(PEEK).map(|e| e.file_name().to_string_lossy().to_lowercase()).collect(),
        };
        Some(Folder { stamp: os::stamp(&path)?, kind: kind(&path, &first), path, via })
    }

    /// 화면이 돌려준 폴더가 아직 그 폴더인가. 옮겼거나 다른 폴더로 바뀌었으면 None.
    pub fn same(&self, row: &Value) -> Option<Value> {
        let path = self.real(st(&row["path"]))?;
        let stamp = os::stamp(&path)?;
        let fits = path.to_string_lossy() == st(&row["path"]) && stamp == st(&row["stamp"]) && path.is_dir() && self.safe(&path, false);
        fits.then(|| json!({"path": path.to_string_lossy(), "stamp": stamp}))
    }

    /// plop 이 결과를 만들어 두는 자리. 사람의 프로젝트로 잘못 보지 않는다.
    pub fn scratch(&self, p: &Path) -> bool {
        p.starts_with(&self.shop) && !p.starts_with(self.shop.join("projects"))
    }

    pub fn row(&self, f: &Folder) -> Value {
        json!({"path": f.path.to_string_lossy(), "short": self.short(&f.path), "name": f.name(), "stamp": f.stamp, "via": f.via, "kind": f.kind})
    }
}

/// 어떤 프로젝트인가: 표시 파일로 본 종류를 셋까지.
fn kind(path: &Path, first: &BTreeSet<String>) -> String {
    let ends = |e: &str| first.iter().any(|n| n.ends_with(e));
    let mut kinds: Vec<&str> = ENDS.iter().filter(|(e, _)| ends(e)).map(|(_, k)| *k).collect();
    kinds.extend(MARKS.iter().filter(|(m, _)| first.contains(*m)).map(|(_, k)| *k));
    let git = first.contains(".git");
    if git && kinds.is_empty() && ["app", "src"].iter().any(|c| first.contains(*c) && scripts(&path.join(c))) {
        kinds.push("Apps Script"); // clasp 로 받은 저장소는 .gs 를 한 칸 아래에 둔다
    }
    if git {
        kinds.push("Git");
    }
    if kinds.is_empty() && PAPERS.iter().any(|e| ends(e)) {
        kinds.push("문서");
    }
    let mut seen: Vec<&str> = vec![];
    kinds.retain(|k| {
        !seen.contains(k) && {
            seen.push(k);
            true
        }
    });
    kinds.truncate(3);
    if kinds.is_empty() {
        "폴더".into()
    } else {
        kinds.join(" · ")
    }
}

fn scripts(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| d.flatten().take(100).any(|e| e.file_name() == "appsscript.json" || e.file_name().to_string_lossy().ends_with(".gs")))
}

/// 두 이름이 같은 폴더를 부르나.
pub fn called(p: &Path, key: &str) -> bool {
    words::alias(&name_of(p)) == key
}

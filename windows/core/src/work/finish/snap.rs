//! 결과물의 판(server/finish.py 의 snap·put_back·sweep): 지금 결과물의 모습을 담고, 고쳤더니 나빠졌으면 앞선 판으로 되돌린다.
use super::KEEP_DAYS;
use crate::app::A;
use crate::result::{self, files};
use crate::site::tree;
use crate::store::Row;
use crate::util::*;
use crate::{conf, work};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 한 판에 담는 파일의 수와 크기
const FILES: usize = 200;
const BYTES: u64 = 200_000_000;
/// 확인하며 찍은 사진을 두는 폴더
const SHOTS: &str = "shot";
/// 파일을 쓰는 도구
const WRITES: [&str; 5] = ["write", "edit", "replace", "patch", "file_change"];

/// 자리 하나의 파일들.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub dir: PathBuf,
    pub tree: String,
    /// 담을 때 서 있던 커밋. 예전 기록에는 없다
    pub at: String,
}

/// 파일이 같으면 같은 모습이다. 그사이 커밋만 했어도 결과물은 그대로다.
impl PartialEq for Place {
    fn eq(&self, other: &Self) -> bool {
        (&self.dir, &self.tree) == (&other.dir, &other.tree)
    }
}

/// 결과물의 모습: git 자리는 나무 하나로, 나머지 파일은 내용의 이름으로.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snap {
    pub sites: BTreeMap<String, Place>,
    pub files: BTreeMap<PathBuf, String>,
    /// 이력은 남기되, 담지 못한 파일이 있으면 재시작 때 판정은 새로 받는다.
    partial: bool,
}

impl Snap {
    /// 결과가 글 그 자체라 담을 것이 없나.
    pub fn bare(&self) -> bool {
        self.sites.is_empty() && self.files.is_empty()
    }

    /// 틀림없이 같은 모습인가. 담지 못한 자리가 있으면 알 수 없다.
    pub fn same(&self, other: &Snap) -> bool {
        self.sites == other.sites && self.files == other.files && self.sites.values().all(|s| !s.tree.is_empty())
    }

    /// 직접 확인은 이미 보관 중인 결과에도 온다. 새 자리를 만들지 않고 확인받은 파일과 그 자리만 읽는다.
    pub(super) fn intact(&self) -> bool {
        if self.partial || self.sites.values().any(|site| site.tree.is_empty() || tree::tree(&site.dir).as_ref() != Some(&site.tree)) {
            return false;
        }
        let mut left = BYTES;
        self.files.iter().all(|(path, name)| {
            use std::io::Read;
            let Ok(meta) = fs::symlink_metadata(path) else { return false };
            if !meta.is_file() || meta.len() > left || files::real(path).as_deref() != Some(path.as_path()) {
                return false;
            }
            left -= meta.len();
            let mut body = vec![];
            fs::File::open(path).is_ok_and(|f| f.take(meta.len() + 1).read_to_end(&mut body).is_ok())
                && body.len() as u64 == meta.len()
                && head(&sha256_hex(&body), 32) == *name
        })
    }

    pub(super) fn can_resume(&self) -> bool {
        !self.partial && !self.bare() && self.sites.values().all(|s| !s.tree.is_empty())
    }
}

fn root() -> PathBuf {
    conf::data().join("finish")
}

fn shelf(jid: i64) -> PathBuf {
    root().join(jid.to_string())
}

/// 이 일의 이름으로 둔 결과물의 앞 이름.
fn mark(jid: i64) -> String {
    format!("플롭-{jid}-")
}

/// 확인하느라 찍은 사진은 결과물이 아니다.
fn is_shot(jid: i64) -> impl Fn(&Path) -> bool {
    let shot = Regex::new(&format!(r"(?i)^{}(?:검토(?:[^\w]|$)|(?:전|후|전후)(?:[^\w].*)?\.(?:png|jpe?g|webp|gif|mp4|mov)$)", mark(jid))).unwrap();
    move |p| shot.is_match(&nfc(&files::name(p)))
}

/// 폴더면 그 안의 파일 모두.
fn walk(p: PathBuf, out: &mut Vec<PathBuf>) {
    if !p.is_dir() {
        return out.push(p);
    }
    for e in fs::read_dir(&p).into_iter().flatten().flatten() {
        if out.len() < FILES && !e.file_type().is_ok_and(|t| t.is_symlink()) {
            walk(e.path(), out);
        }
    }
}

/// 이 일이 만든 파일들: 쓰는 도구가 고친 것, 답(text)에 적은 결과 파일, 이 일의 이름으로 둔 것.
fn paths(app: &A, j: &Row, text: &str) -> (BTreeSet<PathBuf>, bool) {
    let (jid, home) = (j.i("id"), work::home_of(app, j));
    let wrote = |c: &serde_json::Value| WRITES.iter().any(|w| st(&c["tool"]).to_lowercase().contains(w)) && !st(&c["file_path"]).is_empty();
    let calls = app.store.tool_calls(jid, 1000);
    let mut out: Vec<PathBuf> = calls.iter().filter(|c| wrote(c)).map(|c| home.join(st(&c["file_path"]))).collect();
    let told = result::digest(j, text).fin.path;
    out.extend(j.os("path").map(String::from).into_iter().chain(told).filter_map(|p| files::full(&p)));
    let (shot, mine) = (is_shot(jid), mark(jid));
    for e in fs::read_dir(conf::drafts_dir()).into_iter().flatten().flatten() {
        if nfc(&e.file_name().to_string_lossy()).starts_with(&mine) && !shot(&e.path()) {
            walk(e.path(), &mut out);
        }
    }
    let partial = calls.len() >= 1000 || out.len() >= FILES;
    (out.iter().filter(|p| !shot(p)).filter_map(|p| files::real(p)).filter(|p| p.is_file()).collect(), partial)
}

/// 지금 결과물의 모습을 담는다. 가지와 기록은 그대로다.
pub fn take(app: &A, jid: i64, text: &str) -> Snap {
    let Some(j) = app.store.job(jid) else { return Snap::default() };
    let mut s = Snap::default();
    for site in tree::open_now(&j) {
        let (tree, at) = (tree::tree(&site.dir).unwrap_or_default(), tree::head_of(&site.dir).unwrap_or_default());
        s.sites.insert(site.name, Place { dir: site.dir, tree, at });
    }
    let inside: Vec<PathBuf> = s.sites.values().filter_map(|s| files::real(&s.dir)).collect();
    let mut size = 0;
    let (paths, partial) = paths(app, &j, text);
    s.partial = partial;
    for p in paths.into_iter().filter(|p| !inside.iter().any(|d| p.starts_with(d))).take(FILES) {
        size += fs::metadata(&p).map_or(0, |m| m.len());
        if size > BYTES {
            s.partial = true;
            break;
        }
        let Ok(body) = fs::read(&p) else {
            s.partial = true;
            continue;
        };
        let name = head(&sha256_hex(&body), 32);
        let kept = shelf(jid).join(&name);
        if kept.exists() || write_file(&kept, &body).is_ok() {
            s.files.insert(p, name);
        } else {
            s.partial = true;
        }
    }
    s
}

/// 앞선 판(want)으로 되돌린다. now 는 방금 담은 모습, last 는 AI 가 마지막으로 만든 모습이다. 그 뒤에 다른 손이 바꾼 파일은 건드리지 않는다.
/// 되돌리지 못한 것의 이름을 돌려준다.
pub fn put_back(app: &A, jid: i64, want: &Snap, now: &Snap, last: Option<&Snap>) -> Vec<String> {
    let open: Vec<tree::Open> = app.store.job(jid).iter().flat_map(tree::open_now).collect();
    let mut left = vec![];
    for (name, cur) in &now.sites {
        let Some(site) = open.iter().find(|s| s.name == *name) else {
            left.push(name.clone());
            continue;
        };
        // 그 판 뒤에 연 자리는 처음 모습으로. 담을 때의 커밋을 모르면 처음 것 위에 얹되, 그사이 원본에 넣고 다시 연 자리면 어느 것 위인지 알 수 없다
        let old = want.sites.get(name).filter(|p| !p.tree.is_empty());
        let (tree, at) = old.map_or((&site.base, &site.base), |p| (&p.tree, if p.at.is_empty() { &site.base } else { &p.at }));
        let lost = site.again && old.is_some_and(|p| p.at.is_empty());
        if *tree != cur.tree && (lost || !tree::back(site, jid, tree, at)) {
            left.push(name.clone());
        }
    }
    for (p, body) in &now.files {
        let old = want.files.get(p);
        let touched = last.is_some_and(|l| l.files.get(p) != Some(body));
        if old != Some(body) && (touched || !put(jid, p, old, body)) {
            left.push(files::name(p));
        }
    }
    let gone = want.files.iter().filter(|(p, _)| !now.files.contains_key(*p));
    left.extend(gone.filter(|(p, old)| !put(jid, p, Some(old), "")).map(|(p, _)| files::name(p)));
    left
}

/// 파일 하나를 담아 둔 내용으로. 뒤에 새로 만든 파일이면 지우지 않고 옆으로 치워 둔다. 있던 파일인지 알 수 없으면 false.
fn put(jid: i64, p: &Path, old: Option<&String>, body: &str) -> bool {
    if let Some(old) = old {
        return fs::read(shelf(jid).join(old)).and_then(|b| write_file(p, &b)).is_ok();
    }
    let mine = files::real(&conf::drafts_dir()).and_then(|d| Some(p.strip_prefix(d).ok()?.components().next()?.as_os_str().to_string_lossy().into_owned()));
    if !mine.is_some_and(|first| nfc(&first).starts_with(&mark(jid))) {
        return false;
    }
    let aside = shelf(jid).join("aside");
    fs::create_dir_all(&aside).and_then(|()| move_to(p, &aside.join(format!("{}-{}", head(body, 8), files::name(p))))).is_ok()
}

/// 확인하며 찍은 사진을 담는다. 확인하던 폴더는 곧 치운다. 담은 자리를 돌려준다.
pub fn shot(jid: i64, look: i64, eye: i64, p: &Path) -> Option<PathBuf> {
    let to = shelf(jid).join(SHOTS).join(format!("{look}-{eye}-{}", files::name(p)));
    fs::create_dir_all(to.parent()?).ok()?;
    move_to(p, &to).ok().map(|()| to)
}

/// 끝난 지 오래된 일의 담아 둔 판을 치운다. 확인한 증거인 사진은 일이 있는 동안 남긴다.
pub fn sweep(app: &A) {
    let old = |j: &Row| ["done", "canceled"].contains(&j.s("status")) && j.f("finished") < now() - KEEP_DAYS * 86400.0;
    for e in fs::read_dir(root()).into_iter().flatten().flatten() {
        let Ok(id) = e.file_name().to_string_lossy().parse::<i64>() else { continue };
        let Some(j) = app.store.job(id) else {
            let _ = fs::remove_dir_all(e.path());
            continue;
        };
        for f in fs::read_dir(e.path()).into_iter().flatten().flatten().filter(|f| old(&j) && f.file_name() != SHOTS) {
            let _ = if f.path().is_dir() { fs::remove_dir_all(f.path()) } else { fs::remove_file(f.path()) };
        }
    }
}

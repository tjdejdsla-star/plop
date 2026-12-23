//! 프로젝트에 폴더와 저장소를 묶는다(server/projhome.py 의 folders·add_folder·clone·scan, workmore.py 의 projects/P/folders).
use super::{fit, rules};
use crate::prelude::*;
use crate::site::git::{git, last_line};
use crate::{os, paths, workfolders};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const CLONE: Duration = Duration::from_secs(600);
const DEEP: usize = 2;
const MOST: usize = 40;
const SKIP: [&str; 10] = ["node_modules", ".venv", "venv", "build", "dist", "DerivedData", ".build", "Pods", "Library", ".Trash"];
static ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(https://[\w.-]+/[\w.-]+/[\w.-]+?(\.git)?/?|git@[\w.-]+:[\w.-]+/[\w.-]+?(\.git)?|[\w.-]+/[\w.-]+)$").unwrap());

/// 묶은 폴더들. 첫 폴더는 규칙에 적은 것이고, 없으면 대화에서 기억해 둔 것이다.
pub fn bound(s: &Store, name: &str) -> Vec<String> {
    let mine = rules::own(name);
    let first = Some(st(&mine["dir"]).to_string()).filter(|d| !d.is_empty()).or_else(|| workfolders::kept(s, name));
    let mut out: Vec<String> = vec![];
    for d in first.into_iter().chain(mine["dirs"].as_array().into_iter().flatten().map(|d| st(d).to_string())) {
        if !d.is_empty() && !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// 묶은 폴더 가운데 지금 있는 것.
pub fn here(s: &Store, name: &str) -> Vec<PathBuf> {
    bound(s, name).into_iter().map(PathBuf::from).filter(|p| p.is_dir()).collect()
}

pub fn list(s: &Store, name: &str) -> Value {
    let all = bound(s, name);
    let row = |d: &String| {
        let p = Path::new(d);
        json!({"path": d, "name": workfolders::called(p), "git": p.join(".git").exists(), "here": p.is_dir()})
    };
    json!({"dir": all.first().map_or("", String::as_str), "dirs": all.get(1..).unwrap_or(&[]), "all": all.iter().map(row).collect::<Vec<_>>()})
}

fn no(why: impl Into<String>) -> Bad {
    Bad::new(400, why)
}

/// 첫 폴더가 비었거나 사라졌으면 그 자리에, 아니면 더 묶은 폴더로.
fn add(app: &A, name: &str, dir: &str) -> Result<(), Bad> {
    let p = fit::folder(dir).map_err(no)?.to_string_lossy().into_owned();
    let all = bound(&app.store, name);
    match all.first().filter(|d| Path::new(d).is_dir()) {
        None => rules::save(app, name, &json!({"dir": p})),
        Some(_) if all.contains(&p) => Ok(()),
        Some(first) => {
            let more: Vec<&String> = all[1..].iter().chain([&p]).collect();
            rules::save(app, name, &json!({"dir": first, "dirs": more}))
        }
    }
}

/// 이미 사라진 폴더도 뗄 수 있게 적힌 글로도 견준다.
fn remove(app: &A, name: &str, dir: &str) -> Result<(), Bad> {
    let real = fit::folder(dir).ok();
    let gone = |d: &String| d == dir.trim() || real.as_deref() == Some(Path::new(d));
    let left: Vec<String> = bound(&app.store, name).into_iter().filter(|d| !gone(d)).collect();
    rules::save(app, name, &json!({"dir": left.first().map_or("", String::as_str), "dirs": left.get(1..).unwrap_or(&[])}))
}

/// 그 폴더 안의 저장소들(두 단계까지).
fn scan(parent: &str) -> Result<Vec<PathBuf>, Bad> {
    fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        if out.len() >= MOST {
            return;
        }
        if d.join(".git").exists() {
            return out.push(d.into());
        }
        if deep == 0 {
            return;
        }
        let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let real = |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_dir());
        let mut kids: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(real).map(|e| e.path()).collect();
        kids.retain(|p| !name(p).starts_with('.') && !SKIP.contains(&name(p).as_str()));
        kids.sort();
        kids.iter().for_each(|p| walk(p, deep - 1, out));
    }
    let mut out = vec![];
    walk(&fit::folder(parent).map_err(no)?, DEEP, &mut out);
    Ok(out)
}

/// 저장소를 받아서 묶는다. 어디에, 무엇이라고 말할지.
fn clone(app: &A, name: &str, url: &str, into: &str) -> Result<(PathBuf, &'static str), Bad> {
    let url = url.trim();
    if !ADDRESS.is_match(url) || url.starts_with('-') {
        return Err(no("Git 주소 모양이 아니에요(https://…, git@…, 사용자/저장소)."));
    }
    let short = !url.starts_with("https://") && !url.starts_with("git@");
    let url = if short { format!("https://github.com/{url}.git") } else { url.to_string() };
    let root = [into.trim(), st(&conf::get()["projects"]["clone_root"])].into_iter().find(|s| !s.is_empty()).map(String::from);
    let parent = fit::folder(&root.unwrap_or_else(|| conf::work_dir().to_string_lossy().into_owned())).map_err(no)?;
    let (dest, say) = fetch(&url, &parent).map_err(no)?;
    add(app, name, &dest.to_string_lossy())?;
    Ok((dest, say))
}

pub(super) fn fetch(url: &str, parent: &Path) -> Result<(PathBuf, &'static str), String> {
    let last = url.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("");
    let repo = last.strip_suffix(".git").unwrap_or(last);
    if !paths::name(repo) {
        return Err("Git 주소 모양이 아니에요(https://…, git@…, 사용자/저장소).".into());
    }
    let dest = parent.join(repo);
    if dest.join(".git").exists() {
        return Ok((dest, "이미 받아 둔 폴더라 그대로 묶었어요."));
    }
    if dest.exists() {
        return Err(format!("같은 이름 폴더가 이미 있어요: {}", dest.display()));
    }
    let g = git(parent);
    // 처음 보는 서버냐고 묻는 창 앞에서 멈추지 않게. 사용자가 정해 둔 ssh 가 있으면 그것을 쓴다
    let ssh = if g.word(&["config", "core.sshCommand"]).is_none() { vec!["-c", "core.sshCommand=ssh -o BatchMode=yes"] } else { vec![] };
    let began = Instant::now();
    let did = g.call(&[ssh, vec!["clone", "--", url, &dest.to_string_lossy()]].concat(), CLONE);
    if did.ok() {
        return Ok((dest, "받아서 묶었어요."));
    }
    if began.elapsed() < CLONE {
        return Err(format!("받지 못했어요: {}", last_line(&did)));
    }
    // 끊긴 git 은 받다 만 폴더를 스스로 치우지 못한다. 남으면 다음에 받는 길을 막는다
    if dest.is_dir() {
        let _ = os::trash(&dest);
    }
    Err("받는 데 10분이 넘어서 멈췄어요.".into())
}

pub fn show(app: &A, rq: &Rq) -> Res {
    Ok(list(&app.store, &rules::named(rq.s(0))).into())
}

fn told(app: &A, name: &str, (dest, say): (PathBuf, &str)) -> Res {
    let mut out = list(&app.store, name);
    out["path"] = json!(dest);
    out["say"] = json!(say);
    Ok(out.into())
}

pub fn set(app: &A, rq: &Rq) -> Res {
    let (name, d) = (rules::named(rq.s(0)), rq.json()?);
    let said = |k: &str| Some(st(&d[k]).trim().to_string()).filter(|s| !s.is_empty());
    // scan 과 add 를 함께 보내면 '찾아서 모두 묶기'라 scan 을 먼저 본다
    if let Some(parent) = said("scan") {
        let found = scan(&parent)?;
        if truthy(&d["add"]) || truthy(&d["add_all"]) {
            for p in &found {
                add(app, &name, &p.to_string_lossy())?;
            }
        }
        let mut out = list(&app.store, &name);
        out["found"] = found.iter().map(|p| json!({"path": p, "name": workfolders::called(p)})).collect();
        return Ok(out.into());
    }
    if let Some(url) = said("clone") {
        let got = clone(app, &name, &url, st(&d["into"]))?;
        return told(app, &name, got);
    }
    match (said("add"), said("remove")) {
        (Some(p), _) => add(app, &name, &p)?,
        (_, Some(p)) => remove(app, &name, &p)?,
        _ => return bad(400, "add·remove·clone·scan 가운데 하나가 있어야 해요."),
    }
    Ok(list(&app.store, &name).into())
}

/// 명령줄이 쓰는 짧은 꼴: {path, on?} 또는 {url, into?}.
pub fn link(app: &A, rq: &Rq) -> Res {
    let (name, d) = (rules::named(rq.s(0)), rq.json()?);
    if truthy(&d["url"]) {
        let got = clone(app, &name, st(&d["url"]), st(&d["into"]))?;
        return told(app, &name, got);
    }
    match st(&d["path"]).trim() {
        "" => return bad(400, "path 나 url 이 있어야 해요."),
        p if d["on"] == false => remove(app, &name, p)?,
        p => add(app, &name, p)?,
    }
    Ok(list(&app.store, &name).into())
}

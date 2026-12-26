//! 저장소의 기록(server/workmore.py site_log, diffx.py blame): 무엇이 언제 바뀌었고, 어느 줄을 어느 일이 고쳤나.
use super::git::git;
use crate::prelude::*;
use crate::project::rules;
use crate::{paths, threads};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// plop 이 남긴 커밋의 표시.
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"plop #(\d+)").expect("고정 정규식"));
const FORM: &str = "--format=%H%x1f%an%x1f%at%x1f%s%x1f%b%x1e";

/// 커밋 하나.
struct Commit {
    sha: String,
    who: String,
    at: i64,
    title: String,
    /// plop 의 일이 한 것이면 그 번호
    job: Option<i64>,
}

fn read(out: &str) -> Vec<Commit> {
    let one = |c: &str| {
        let f: Vec<&str> = c.trim_start().splitn(5, '\u{1f}').collect();
        let [sha, who, at, title, body] = f[..] else { return None };
        let job = MARK.captures(title).or_else(|| MARK.captures(body)).and_then(|m| m[1].parse().ok());
        Some(Commit { sha: head(sha, 12), who: who.into(), at: at.parse().unwrap_or(0), title: head(title, 200), job })
    };
    out.split('\u{1e}').filter_map(one).collect()
}

/// 두 자리 사이의 커밋, 새것부터. 합친 커밋은 뺀다.
pub fn between(dir: &Path, range: &str) -> Vec<Value> {
    let out = git(dir).text(&["log", "--no-merges", "-n", "100", FORM, range]).unwrap_or_default();
    read(&out)
        .into_iter()
        .map(|c| json!({"sha": c.sha, "who": c.who, "at": c.at, "title": MARK.replace(&c.title, "").trim_start_matches([':', ' ']).to_string()}))
        .collect()
}

/// 폴더의 길이나 프로젝트의 이름이 가리키는 폴더.
fn place(s: &Store, repo: &str) -> Option<PathBuf> {
    let given = conf::expand(repo);
    let dir = if given.is_absolute() { given } else { rules::dir(s, repo)? };
    (paths::plain(&dir.to_string_lossy()) && dir.is_dir()).then_some(dir)
}

fn find(s: &Store, repo: &str) -> Result<PathBuf, Bad> {
    let dir = place(s, repo).ok_or(Bad::new(404, "그 저장소를 찾지 못했어요."))?;
    top(&dir).ok_or(Bad::new(400, "git 저장소가 아니에요."))
}

fn top(dir: &Path) -> Option<PathBuf> {
    git(dir).word(&["rev-parse", "--show-toplevel"]).map(|t| super::git::native(&t))
}

/// GET /site/log?repo=폴더|프로젝트&n=20
pub fn log(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let Some(repo) = rq.q("repo").map(str::trim).filter(|r| !r.is_empty()) else {
        return bad(400, "repo 를 주세요(폴더 경로나 프로젝트 이름).");
    };
    let dir = find(s, repo)?;
    let g = git(&dir);
    let out = g.text(&["log", "-n", &rq.q_int("n", 20, 1, 100).to_string(), FORM]).unwrap_or_default();
    let items: Vec<Value> = read(&out)
        .into_iter()
        .map(|c| {
            let mut v = json!({"sha": c.sha, "who": c.who, "at": c.at, "title": c.title});
            if let Some(job) = c.job.filter(|j| s.job(*j).is_some()) {
                v["job"] = json!(job);
                if let Some(t) = threads::of(s, "job", job) {
                    v["thread"] = json!(t);
                }
            }
            v
        })
        .collect();
    let branch = g.word(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    Ok(json!({"repo": dir, "branch": branch, "items": items}).into())
}

/// GET /site/blame?path=&line=&repo= → 그 줄을 마지막으로 고친 일. plop 의 일이 아니면 null.
pub fn blame(app: &A, rq: &Rq) -> Res {
    let (path, line) = (rq.q("path").unwrap_or("").trim(), rq.q("line").and_then(|l| l.parse::<u32>().ok()).unwrap_or(0));
    if path.is_empty() || line < 1 {
        return bad(400, "path 와 line(1부터)을 주세요.");
    }
    let within = rq.q("repo").filter(|r| !r.is_empty()).and_then(|r| place(&app.store, r));
    let file = within.unwrap_or_default().join(conf::expand(path));
    Ok(wrote(&app.store, &file, line).unwrap_or(Value::Null).into())
}

fn wrote(s: &Store, file: &Path, line: u32) -> Option<Value> {
    if !file.is_absolute() || !paths::plain(&file.to_string_lossy()) || !file.is_file() {
        return None;
    }
    let g = git(file.parent()?);
    let out = g.text(&["blame", "-L", &format!("{line},{line}"), "--porcelain", "--", file.file_name()?.to_str()?])?;
    let sha = out.split_whitespace().next()?;
    let own = read(&g.text(&["log", "-1", FORM, sha])?).pop()?;
    // 커밋 글을 프로젝트의 틀로 적은 일은 합친 커밋에만 표시가 있다. 그 커밋을 처음 받아들인 합치기를 본다
    let merged = || {
        let m = read(&g.text(&["log", "--merges", "--ancestry-path", FORM, &format!("{sha}..HEAD")])?).pop()?;
        let was_there = g.ok(&["merge-base", "--is-ancestor", sha, &format!("{}^1", m.sha)]);
        m.job.filter(|_| !was_there)
    };
    let j = s.job(own.job.or_else(merged)?)?;
    let pick = j.json("pick");
    let engine = [st(&pick["label"]), st(&pick["engine"]), j.s("engine")].into_iter().find(|e| !e.is_empty()).unwrap_or("");
    Some(json!({"job": j.i("id"), "engine": engine, "title": j.s("title"), "commit": own.sha}))
}

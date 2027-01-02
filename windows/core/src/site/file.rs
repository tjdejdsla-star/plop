//! 파일 하나나 그 안의 한 덩이만 되돌리기(server/diffx.py 의 revert_file). 아직 합치기 앞이면 자리에서, 합친 뒤면 원본에 커밋 하나를 더해 되돌린다.
//! 되돌린 것은 자리의 기록에 남아 다시 넣을 수 있다.
use super::git::{git, last_line, name_tag};
use super::rec::{self, Round, Site, Taken};
use super::{diff, undo, Sites};
use crate::prelude::*;
use std::path::Path;

/// 무엇을 되돌리나. 덩이는 바뀐 글의 `@@ -옛줄 +새줄 @@` 로 가리킨다.
struct What {
    path: String,
    hunk: Option<(i64, i64)>,
}

/// POST /site/N/revert-file {path, hunk?: {old, new}, confirm} 또는 {redo: 되돌린 커밋, confirm}
pub fn revert(app: &A, rq: &Rq) -> Res {
    let (job, d) = (rq.n(0), rq.json()?);
    super::still(app, job)?;
    if d["confirm"] != true {
        return bad(400, "파일 되돌리기는 한 번 묻고 해요(confirm 이 없어요).");
    }
    let owner = app.store.job(job).map_or(job, |j| rec::owner(&j));
    let sites = app.of::<Sites>();
    let hunk = d["hunk"]["old"].as_i64().zip(d["hunk"]["new"].as_i64());
    let what = What { path: st(&d["path"]).into(), hunk };
    let again = d["redo"].as_str();
    let done = sites.on_job(owner, || {
        let mut rec = rec::load(owner);
        let got = rec.sites.iter_mut().rev().find_map(|s| match again {
            Some(commit) => put_back(&sites, s, commit, job),
            None => take_out(&sites, s, &what, job),
        });
        if matches!(got, Some(Ok(_))) {
            rec::save(app, &rec);
        }
        got
    });
    match done {
        None if again.is_some() => bad(404, "다시 넣을 것을 찾지 못했어요."),
        None => bad(404, "이 일이 바꾼 파일 가운데 그것을 찾지 못했어요."),
        Some(Err(why)) => Ok(Reply::Code(409, json!({"ok": false, "error": why}))),
        Some(Ok(v)) => {
            app.store.note_quiet(job, &format!("{} {}", st(&v["say"]), st(&v["path"])));
            if let Some(j) = app.store.job(job) {
                crate::result::recount(app, &j);
            }
            app.store.changed();
            Ok(v.into())
        }
    }
}

/// 되돌려 둔 것들. 변경 창이 "다시 합치기"를 보인다.
pub fn taken(job: i64) -> Vec<Value> {
    let row = |s: &Site, t: &Taken| {
        let mut v = json!({"site": s.name, "path": t.path, "commit": t.commit, "at": t.at});
        if let Some((old, new)) = t.hunk {
            v["hunk"] = json!({"old": old, "new": new});
        }
        v
    };
    let of = |s: &Site| s.taken.iter().filter(|t| t.again.is_none()).map(|t| row(s, t)).collect::<Vec<_>>();
    rec::load(job).sites.iter().flat_map(of).collect()
}

/// 저장소 안의 길로. 밖을 가리키면 None.
fn inside(s: &Site, path: &str) -> Option<String> {
    let at = Path::new(path);
    let rel = if at.is_absolute() { at.strip_prefix(&s.origin).ok()? } else { at };
    let plain = rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) && !path.is_empty();
    plain.then(|| rel.to_string_lossy().replace('\\', "/"))
}

fn take_out(sites: &Sites, s: &mut Site, what: &What, job: i64) -> Option<Result<Value, String>> {
    let what = What { path: inside(s, &what.path)?, hunk: what.hunk };
    let (how, got) = if s.state.waits() && s.standing() {
        let base = diff::view(s).map_or_else(|| s.base.clone(), |v| v.base);
        ("site", back(&s.dir, &base, None, &what, job))
    } else {
        let r = s.rounds.iter().rev().find(|r| r.reverted.is_none() && r.files.contains(&what.path))?.clone();
        ("commit", sites.on_repo(s.origin.clone(), || in_origin(s, &r, &what, job)))
    };
    Some(got.map(|commit| {
        s.taken.push(Taken { path: what.path.clone(), hunk: what.hunk, commit: commit.clone(), again: None, at: now() });
        let say = if what.hunk.is_some() { "그 부분만 되돌렸어요." } else { "그 파일만 되돌렸어요." };
        let undo = json!({"path": format!("/site/{job}/revert-file"), "body": {"redo": commit, "confirm": true}});
        json!({"ok": true, "how": how, "path": what.path, "commit": head(&commit, 12), "say": say, "undo": undo})
    }))
}

/// 되돌린 커밋을 되돌린다.
fn put_back(sites: &Sites, s: &mut Site, commit: &str, job: i64) -> Option<Result<Value, String>> {
    let at = s.taken.iter().position(|t| t.again.is_none() && t.commit == commit)?;
    let here = s.state.waits() && s.standing();
    let dir = if here { s.dir.clone() } else { s.origin.clone() };
    let made = sites.on_repo(s.origin.clone(), || {
        if !here {
            stands(s)?;
        }
        undo::revert(&dir, job, &[commit]).map_err(|why| format!("{why} 다시 적용하지 못했어요."))
    });
    Some(made.map(|made| {
        s.taken[at].again = Some(made.unwrap_or_default());
        json!({"ok": true, "how": if here { "site" } else { "commit" }, "path": s.taken[at].path, "say": "되돌린 내용을 다시 적용했어요."})
    }))
}

/// 원본이 그 가지에 있나.
fn stands(s: &Site) -> Result<(), String> {
    let cur = git(&s.origin).word(&["symbolic-ref", "--short", "-q", "HEAD"]);
    match s.base_branch.as_ref().filter(|b| cur.as_ref() != Some(b)) {
        Some(b) => Err(format!("원본이 {b} 브랜치에 있지 않아서 되돌리지 않았어요.")),
        None => Ok(()),
    }
}

fn in_origin(s: &Site, r: &Round, what: &What, job: i64) -> Result<String, String> {
    let (g, path) = (git(&s.origin), what.path.as_str());
    if g.text(&["status", "--porcelain", "--", path]).is_none_or(|t| !t.is_empty()) {
        return Err("원본에서 그 파일을 저장하지 않고 고치는 중이라 건드리지 않았어요.".into());
    }
    stands(s)?;
    // 덩이는 둘레의 줄이 그대로인지 git 이 본다. 파일째 돌릴 때는 뒤에 한 남의 일까지 지우지 않게 먼저 본다
    if what.hunk.is_none() && !g.ok(&["diff", "--quiet", &r.merge, "HEAD", "--", path]) && !ours(s, r, path) {
        return Err("합친 뒤에 그 파일이 또 바뀌어서 되돌리지 않았어요.".into());
    }
    back(&s.origin, &r.before, Some(&r.merge), what, job)
}

/// 합친 뒤에 그 파일을 바꾼 것이 모두 여기서 되돌리거나 다시 넣은 것인가.
fn ours(s: &Site, r: &Round, path: &str) -> bool {
    let log = git(&s.origin).text(&["log", "--format=%H", &format!("{}..HEAD", r.merge), "--", path]).unwrap_or_default();
    !log.is_empty() && log.lines().all(|c| s.taken.iter().any(|t| t.commit == c || t.again.as_deref() == Some(c)))
}

/// 그 커밋(to)의 모습으로 돌리고 커밋한다 → 그 커밋. 그때 없던 파일이면 지운 것으로 적는다.
fn back(dir: &Path, to: &str, tip: Option<&str>, what: &What, job: i64) -> Result<String, String> {
    let (g, path) = (git(dir), what.path.as_str());
    let was = g.word(&["rev-parse", "HEAD"]);
    match what.hunk {
        Some(hunk) => lift(dir, to, tip, path, hunk, job)?,
        None => {
            let there = g.ok(&["cat-file", "-e", &format!("{to}:{path}")]);
            let set = if there { g.run(&["checkout", to, "--", path]) } else { g.run(&["rm", "-q", "-f", "--", path]) };
            if !set.ok() {
                return Err(format!("되돌리지 못했어요: {}", last_line(&set)));
            }
        }
    }
    let words = format!("plop #{job} 되돌림: {path}");
    let mut args = name_tag(dir);
    args.extend(["commit", "-q", "--no-verify", "-m", &words, "--", path]);
    let made = g.run(&args);
    let new = g.word(&["rev-parse", "HEAD"]);
    match new.filter(|n| Some(n) != was.as_ref()) {
        Some(new) => Ok(new),
        None if g.ok(&["diff", "--quiet", "HEAD", "--", path]) => Err("이미 되돌린 것이에요.".into()),
        None => Err(format!("되돌림 커밋을 만들지 못했어요: {}", last_line(&made))),
    }
}

/// 바뀐 글에서 덩이 하나만 꺼내 거꾸로 댄다. 둘레가 그사이 또 바뀌었으면 git 이 거절하고 파일은 그대로다.
fn lift(dir: &Path, base: &str, tip: Option<&str>, path: &str, hunk: (i64, i64), job: i64) -> Result<(), String> {
    let g = git(dir);
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-renames", base];
    args.extend(tip);
    args.extend(["--", path]);
    let one = cut(&g.run(&args).out, hunk).ok_or("그 부분을 찾지 못했어요. 새로 고친 뒤 다시 해 주세요.")?;
    let at = conf::data().join("changes").join(format!("{job}-one.patch"));
    write_file(&at, one.as_bytes()).map_err(|e| e.to_string())?;
    let put = g.run(&["apply", "-R", "--index", "--recount", "--whitespace=nowarn", &at.to_string_lossy()]);
    let _ = std::fs::remove_file(&at);
    if put.ok() {
        Ok(())
    } else {
        Err("그 부분이 뒤에 또 바뀌어서 되돌리지 않았어요.".into())
    }
}

/// 파일 하나의 바뀐 글에서 머리와 그 덩이만.
fn cut(text: &str, (old, new): (i64, i64)) -> Option<String> {
    let first = text.find("\n@@ ")? + 1;
    let starts = |h: &str| {
        let mut nums = h.split(' ').skip(1).take(2).map(|n| n.get(1..)?.split(',').next()?.parse::<i64>().ok());
        (nums.next().flatten(), nums.next().flatten()) == (Some(old), Some(new))
    };
    let mut at = first;
    while at < text.len() {
        let end = text[at..].find("\n@@ ").map_or(text.len(), |n| at + n + 1);
        if starts(&text[at..end]) {
            return Some(format!("{}{}", &text[..first], &text[at..end]));
        }
        at = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n-하나\n+둘\n 셋\n@@ -10,2 +10,3 @@ fn x\n 넷\n+다섯\n 여섯\n";

    #[test]
    fn only_the_chosen_piece_is_cut_out() {
        assert_eq!(cut(TWO, (10, 10)).as_deref(), Some("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -10,2 +10,3 @@ fn x\n 넷\n+다섯\n 여섯\n"));
        assert_eq!(cut(TWO, (1, 1)).as_deref(), Some("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n-하나\n+둘\n 셋\n"));
        assert_eq!(cut(TWO, (3, 3)), None);
        assert_eq!(cut("", (1, 1)), None);
    }
}

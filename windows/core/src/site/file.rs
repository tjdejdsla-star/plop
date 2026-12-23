//! 파일 하나만 되돌리기(server/diffx.py 의 revert_file). 아직 합치기 앞이면 자리에서, 합친 뒤면 원본에 커밋 하나를 더해 되돌린다.
use super::git::{git, last_line, name_tag};
use super::rec::{self, Round, Site};
use super::Sites;
use crate::prelude::*;
use std::path::Path;

pub fn revert(app: &A, rq: &Rq) -> Res {
    let (job, d) = (rq.n(0), rq.json()?);
    super::still(app, job)?;
    if d["confirm"] != true {
        return bad(400, "파일 되돌리기 은 한 번 묻고 해요(confirm 이 없어요).");
    }
    let owner = app.store.job(job).map_or(job, |j| rec::owner(&j));
    let sites = app.of::<Sites>();
    let done = sites.on_job(owner, || {
        let rec = rec::load(owner);
        rec.sites.iter().rev().find_map(|s| {
            let path = inside(s, st(&d["path"]))?;
            if s.state.waits() && s.standing() {
                return Some(back(&s.dir, &s.base, &path, job).map(|_| json!({"ok": true, "how": "site", "path": path})));
            }
            let r = s.rounds.iter().rev().find(|r| r.reverted.is_none() && r.files.contains(&path))?;
            Some(sites.on_repo(s.origin.clone(), || in_origin(s, r, &path, job)))
        })
    });
    match done {
        None => bad(404, "이 일이 바꾼 파일 가운데 그것을 찾지 못했어요."),
        Some(Err(why)) => Ok(Reply::Code(409, json!({"ok": false, "error": why}))),
        Some(Ok(v)) => {
            app.store.note_quiet(job, &format!("파일 하나를 되돌렸어요: {}", st(&v["path"])));
            if let Some(j) = app.store.job(job) {
                crate::result::recount(app, &j);
            }
            app.store.changed();
            Ok(v.into())
        }
    }
}

/// 저장소 안의 길로. 밖을 가리키면 None.
fn inside(s: &Site, path: &str) -> Option<String> {
    let at = Path::new(path);
    let rel = if at.is_absolute() { at.strip_prefix(&s.origin).ok()? } else { at };
    let plain = rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) && !path.is_empty();
    plain.then(|| rel.to_string_lossy().replace('\\', "/"))
}

fn in_origin(s: &Site, r: &Round, path: &str, job: i64) -> Result<Value, String> {
    let g = git(&s.origin);
    if g.text(&["status", "--porcelain", "--", path]).is_none_or(|t| !t.is_empty()) {
        return Err("원본에서 그 파일을 저장하지 않고 고치는 중이라 건드리지 않았어요.".into());
    }
    if let Some(b) = s.base_branch.as_ref().filter(|b| g.word(&["symbolic-ref", "--short", "-q", "HEAD"]).as_ref() != Some(b)) {
        return Err(format!("원본이 {b} 가지가 아니라서 되돌리지 않았어요."));
    }
    if !g.ok(&["diff", "--quiet", &r.merge, "HEAD", "--", path]) {
        return Err("합친 뒤에 그 파일이 또 바뀌어서 되돌리지 않았어요.".into());
    }
    back(&s.origin, &r.before, path, job)?;
    let tip = g.word(&["rev-parse", "--short=12", "HEAD"]);
    Ok(json!({"ok": true, "how": "commit", "path": path, "commit": tip}))
}

/// 그 커밋의 모습으로 돌리고 커밋한다. 그때 없던 파일이면 지운 것으로 적는다.
fn back(dir: &Path, to: &str, path: &str, job: i64) -> Result<(), String> {
    let g = git(dir);
    let was = g.ok(&["cat-file", "-e", &format!("{to}:{path}")]);
    let set = if was { g.run(&["checkout", to, "--", path]) } else { g.run(&["rm", "-q", "-f", "--", path]) };
    if !set.ok() {
        return Err(format!("되돌리지 못했어요: {}", last_line(&set)));
    }
    let words = format!("plop #{job} 되돌림: {path}");
    let mut args = name_tag(dir);
    args.extend(["commit", "-q", "--no-verify", "-m", &words, "--", path]);
    let made = g.run(&args);
    if made.ok() || g.ok(&["diff", "--quiet", "HEAD", "--", path]) {
        Ok(())
    } else {
        Err(format!("되돌림 커밋을 만들지 못했어요: {}", last_line(&made)))
    }
}

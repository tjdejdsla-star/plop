//! 원본에 저장하지 않은 바뀜까지 받아 합치기. 걸린 파일만 커밋 하나에 담아 AI 가 자리에서 둘을 합치게 하고,
//! 원본에 넣을 때 그 바뀜이 그때 그대로면 물려 두고 합친 것으로 바꾼다. 그사이 또 고쳤으면 손대지 않는다.
use super::git::{git, name_tag, Git};
use super::rec::Site;
use super::safe;
use std::fs;

/// 원본에서 고치던 파일들을 담은 커밋. 원본 폴더는 그대로 두고 자리에서 만든다.
pub fn snapshot(s: &Site, job: i64) -> Option<String> {
    let before = git(&s.origin).word(&["rev-parse", "HEAD"])?;
    if s.stuck.is_empty() || !s.standing() || !git(&s.dir).ok(&["checkout", "-q", "--detach", &before]) {
        return None;
    }
    let g = git(&s.dir);
    for f in &s.stuck {
        let (from, to) = (s.origin.join(f), s.dir.join(f));
        if from.is_file() {
            to.parent().and_then(|up| fs::create_dir_all(up).ok());
            let _ = fs::copy(&from, &to);
        } else {
            let _ = fs::remove_file(&to);
        }
    }
    let mut args = name_tag(&s.dir);
    args.extend(["commit", "-q", "--no-verify", "-m", "원본에 저장하지 않은 변경 내용"]);
    let made = with(&g, &["add", "-A", "--"], &s.stuck) && g.ok(&args);
    let kept = g.word(&["rev-parse", "HEAD"]).filter(|_| made);
    g.run(&["reset", "-q", "--hard"]);
    g.run(&["checkout", "-q", &s.branch]);
    kept.inspect(|c| safe::pin(&s.origin, job, c))
}

fn with(g: &Git<'_>, args: &[&str], files: &[String]) -> bool {
    g.ok(&[args, &files.iter().map(String::as_str).collect::<Vec<_>>()].concat())
}

/// 합치는 동안 그 바뀜을 물린다. 물린 파일을 준다. 가지가 그 커밋을 받아들였고 원본이 그때 그대로일 때만 한다.
pub fn step_aside(s: &Site) -> Vec<String> {
    let Some(took) = &s.took else { return vec![] };
    let g = git(&s.origin);
    let files = g.names(&["diff", "--name-only", "-z", &format!("{took}^"), took]);
    let now = |f: &String| g.word(&["hash-object", "--", f]);
    let then = |f: &String| g.word(&["rev-parse", "--verify", "--quiet", &format!("{took}:{f}")]);
    if !g.ok(&["merge-base", "--is-ancestor", took, &s.branch]) || files.iter().any(|f| now(f) != then(f)) {
        return vec![];
    }
    for f in &files {
        g.run(&["reset", "-q", "--", f]);
        if !g.ok(&["checkout", "-q", "HEAD", "--", f]) {
            let _ = fs::remove_file(s.origin.join(f)); // 새로 만든 파일. 커밋에 담겨 있다
        }
    }
    files
}

/// 합치지 못했으면 물린 것을 제자리에.
pub fn step_back(s: &Site, files: &[String]) {
    let (g, Some(took)) = (git(&s.origin), &s.took) else { return };
    for f in files {
        if g.ok(&["checkout", "-q", took, "--", f]) {
            g.run(&["reset", "-q", "--", f]);
        } else {
            let _ = fs::remove_file(s.origin.join(f));
        }
    }
}

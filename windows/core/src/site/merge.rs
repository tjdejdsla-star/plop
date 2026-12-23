//! 자리에서 고친 것을 원본에 합친다(server/worksite.py 의 _commit_site·merge_one).
//! 원본에 겹침 표시가 남는 일이 없게, 자리에서 먼저 합쳐 보고 되는 것만 원본에 넣는다.
use super::git::{git, last_line, name_tag};
use super::rec::{Round, Site, State};
use super::{safe, took};
use crate::project::note::commit_line;
use crate::util::*;

const FILES_KEPT: usize = 200;
pub const DIRTY: &str = "원본 폴더에 저장 안 한 다른 바뀜이 같은 파일에 있어서 합치지 않았어요";
const MINE: &str = "원본 폴더에서 고치던 것과 같은 줄을 바꿔서 합치지 않았어요";
const BUSY: &str = "원본 폴더에서 하던 합치기가 끝나지 않아서 합치지 않았어요";

/// 합쳐 본 끝.
#[derive(Debug, PartialEq)]
pub enum Put {
    /// 합친 파일 수
    Merged(usize),
    /// 바뀐 것이 없다
    Empty,
    /// 다른 작업이 같은 곳을 먼저 바꿨다(겹친 파일)
    Clash(Vec<String>),
    /// 원본을 그대로 두고 자리에 남겼다(까닭의 이름, 까닭, 걸린 파일)
    Held(&'static str, String, Vec<String>),
}

/// 합치지 못한 까닭: 이름과 말
type Why = (&'static str, String);

fn held((code, why): Why) -> Put {
    Put::Held(code, why, vec![])
}

/// 자리에 남은 것을 가지에 담은 끝.
#[derive(Debug, PartialEq)]
pub enum Kept {
    Done,
    /// 겹침을 풀다 만 파일이 있다
    Torn(Vec<String>),
    Failed(String),
}

/// AI 가 커밋하지 않은 것까지 이 일의 가지에 담는다.
pub fn commit(s: &Site, job: i64, title: &str) -> Kept {
    if !s.standing() {
        return Kept::Done;
    }
    let g = git(&s.dir);
    let torn = g.names(&["diff", "--name-only", "--diff-filter=U", "-z"]);
    if !torn.is_empty() {
        return Kept::Torn(torn);
    }
    let added = g.long(&["add", "-A"]);
    if !added.ok() {
        return Kept::Failed(last_line(&added));
    }
    // 줄 끝 설정 탓에 처음부터 바뀐 것으로 보이던 파일은 정말 고쳤을 때만 담는다
    for p in s.noise.iter().filter(|p| g.ok(&["diff", "--cached", "--quiet", "--ignore-space-at-eol", "--", p])) {
        g.run(&["reset", "-q", "--", p]);
    }
    if g.ok(&["diff", "--cached", "--quiet"]) && !g.ok(&["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]) {
        return Kept::Done;
    }
    let title = subject(title, "고친 것");
    let form = s.commit.as_deref().and_then(|form| commit_line(form, job, &title));
    let words = form.unwrap_or_else(|| format!("plop #{job}: {title}"));
    let mut args = name_tag(&s.dir);
    args.extend(["commit", "--no-verify", "-q", "-m", &words]);
    let made = g.long(&args);
    if made.ok() {
        Kept::Done
    } else {
        Kept::Failed(last_line(&made))
    }
}

fn subject(title: &str, or: &str) -> String {
    match head(&one_line(title), 72) {
        t if t.is_empty() => or.into(),
        t => t,
    }
}

/// 여러 AI 로 견주는 안: 가지에 담기만 하고 원본에는 넣지 않는다.
pub fn keep(s: &Site, job: i64, title: &str) -> Put {
    match commit(s, job, title) {
        Kept::Torn(files) => Put::Held("torn", "겹침 표시가 남아 있어요".into(), files),
        Kept::Failed(why) => held(("unkept", format!("고친 것을 가지에 담지 못했어요({why})"))),
        Kept::Done if git(&s.origin).ok(&["diff", "--quiet", &format!("HEAD...{}", s.branch)]) => Put::Empty,
        Kept::Done => held(("race", "여러 AI 로 견주는 안이라 고른 것만 넣어요".into())),
    }
}

/// 자리 하나를 원본의 가지에 합친다. mine 이면 사람이 고치던 것 위에 얹어서라도 합친다(같은 줄이면 그만둔다).
pub fn put(s: &mut Site, job: i64, title: &str, mine: bool) -> Put {
    match commit(s, job, title) {
        Kept::Done => {}
        Kept::Torn(files) => return Put::Clash(files),
        Kept::Failed(why) => return held(("unkept", format!("고친 것을 가지에 담지 못했어요({why})"))),
    }
    if let Err(why) = ready(s, mine) {
        return held(why);
    }
    let aside = took::step_aside(s);
    let got = join(s, job, title, mine);
    if !aside.is_empty() && !matches!(got, Put::Merged(_)) {
        took::step_back(s, &aside);
    }
    got
}

fn join(s: &mut Site, job: i64, title: &str, mine: bool) -> Put {
    let g = git(&s.origin);
    let Some(before) = g.word(&["rev-parse", "HEAD"]) else { return held(("other", "원본 폴더를 읽지 못했어요".into())) };
    match g.word(&["rev-list", "--count", &format!("{before}..{}", s.branch)]).as_deref() {
        Some("0") => return Put::Empty,
        None => return held(("lost", format!("가지 {} 를 찾지 못해서 합치지 않았어요", s.branch))),
        _ => {}
    }
    let since = format!("{before}...{}", s.branch);
    let mut files = g.names(&["diff", "--name-only", "-z", &since]);
    if files.is_empty() && g.ok(&["diff", "--quiet", &since]) {
        return Put::Empty; // 되돌릴 것도 없는 빈 합치기를 사람의 기록에 남기지 않는다
    }
    let kept = safe::backup(&s.origin, job, "합치기 전").filter(|_| mine);
    match rehearse(s, &before, kept.as_deref()) {
        Trial::Clean => {}
        Trial::Clash(files) => return Put::Clash(files),
        Trial::Mine(at) => return Put::Held("dirty", MINE.into(), if at.is_empty() { files } else { at }),
    }
    let words = format!("plop #{job} 합치기: {}", subject(title, "고친 것"));
    let mut args = name_tag(&s.origin);
    if kept.is_some() {
        args.extend(["-c", "merge.autoStash=true"]);
    }
    args.extend(["merge", "--no-ff", "--no-edit", "--no-verify", "-m", &words, &s.branch]);
    let said = g.long(&args);
    if !said.ok() {
        // 앞에서 하다 만 합치기가 없는 것을 보았으니 이 합치기는 plop 의 것이다
        if g.ok(&["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]) {
            g.run(&["merge", "--abort"]);
        }
        let all = format!("{}\n{}", said.err, said.out);
        if all.contains("local changes") || all.contains("untracked working tree files") {
            return Put::Held("dirty", DIRTY.into(), listed(&all));
        }
        return held(("other", format!("합치지 못했어요({})", last_line(&said))));
    }
    let n = files.len();
    files.truncate(FILES_KEPT);
    let merge = g.word(&["rev-parse", "HEAD"]).unwrap_or_default();
    s.rounds.push(Round { at: now(), before, merge, files, branch: s.base_branch.clone().unwrap_or_default(), ..Default::default() });
    s.settled(State::Merged);
    s.merged_at = Some(now());
    Put::Merged(n)
}

/// 원본 폴더가 합쳐도 되는 모습인가. 어느 가지에도 있지 않던 원본이 가지로 돌아왔으면 사람이 누른 때에만 그 가지에 합친다.
fn ready(s: &mut Site, by_hand: bool) -> Result<(), Why> {
    if !s.origin.is_dir() {
        return Err(("gone", format!("원본 폴더가 없어졌어요({})", s.origin.display())));
    }
    let cur = git(&s.origin).word(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    if s.base_branch.is_none() && by_hand {
        s.base_branch = cur.clone();
    }
    let Some(base) = &s.base_branch else { return Err(("loose", "원본 폴더가 가지 없이 떠 있어서(detached) 합치지 않았어요".into())) };
    if cur.as_ref() != Some(base) {
        let cur = cur.unwrap_or_else(|| "가지 없음".into());
        return Err(("moved", format!("원본 폴더가 그사이 다른 가지({cur})로 바뀌어서 합치지 않았어요")));
    }
    if safe::busy(&s.origin) {
        return Err(("busy", BUSY.into()));
    }
    Ok(())
}

/// git 이 걸린다고 적어 준 파일들.
fn listed(said: &str) -> Vec<String> {
    said.lines().filter_map(|l| l.strip_prefix('\t')).map(|l| l.trim().to_string()).collect()
}

enum Trial {
    Clean,
    Clash(Vec<String>),
    /// 사람이 고치던 것과 같은 줄이다(걸린 파일)
    Mine(Vec<String>),
}

/// 자리에서 미리 합쳐 본다. mine 은 사람이 고치던 것(떠 둔 커밋). 해 보고 나면 자리는 그대로다.
fn rehearse(s: &Site, before: &str, mine: Option<&str>) -> Trial {
    let behind = !git(&s.origin).ok(&["merge-base", "--is-ancestor", before, &s.branch]);
    if !behind && mine.is_none() {
        return Trial::Clean;
    }
    if !s.standing() && !git(&s.origin).long(&["worktree", "add", &s.dir.to_string_lossy(), &s.branch]).ok() {
        return Trial::Clean; // 원본에서도 git 이 겹침을 막고, 걸리면 물린다
    }
    let g = git(&s.dir);
    g.run(&["checkout", "-q", "--detach"]);
    let mut out = Trial::Clean;
    if behind {
        let mut args = name_tag(&s.dir);
        args.extend(["merge", "-q", "--no-edit", "--no-verify", "-m", "plop", before]);
        if !g.long(&args).ok() {
            let files = g.names(&["diff", "--name-only", "--diff-filter=U", "-z"]);
            g.run(&["merge", "--abort"]);
            if !files.is_empty() {
                out = Trial::Clash(files);
            }
        }
    }
    if matches!(out, Trial::Clean) && mine.is_some_and(|m| !g.ok(&["stash", "apply", "-q", m])) {
        out = Trial::Mine(g.names(&["diff", "--name-only", "--diff-filter=U", "-z"]));
    }
    g.run(&["reset", "-q", "--hard"]);
    g.run(&["checkout", "-q", &s.branch]);
    out
}

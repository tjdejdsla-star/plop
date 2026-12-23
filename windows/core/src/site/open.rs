//! 자리를 낸다(server/worksite.py 의 open_site·install 의 run_one).
use super::git::{git, last_line, same};
use super::rec::{self, owner, Rec, Site, State};
use super::repo::{self, Repo};
use super::{copy, root, safe, Sites};
use crate::app::A;
use crate::permissions::levels::{self, Level};
use crate::store::Row;
use crate::util::*;
use crate::{conf, note};
use std::path::{Path, PathBuf};

const NO_SITE: &str = "작업 자리를 내지 못해 원래 폴더에서 바로 해요.";
/// 원본에서 사람이 고치던 파일을 AI 에게 알려 줄 수
const DIRTY_MAX: usize = 20;

/// 이 일이 설 폴더. 코드를 고칠 수 있는 일이면 자리를 내고 그 안을, 아니면 받은 폴더를 그대로 준다.
pub fn enter(app: &A, j: &Row, home: PathBuf) -> PathBuf {
    if !suits(app, j, &home) {
        // 읽기만 하는 미션도 앞선 미션이 자리에서 고친 것을 보아야 한다
        return super::standing(j, &home).unwrap_or(home);
    }
    let repo = match repo::find(&home) {
        Ok(r) => r,
        Err(why) => {
            if !why.is_empty() {
                app.store.note_quiet(j.i("id"), why);
            }
            return home;
        }
    };
    let job = owner(j);
    let got = app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        let stand = app.of::<Sites>().on_repo(repo.top.clone(), || settle_in(&mut rec, &repo, job)).map(|s| {
            s.title = head(j.s("title"), 80);
            s.stand()
        });
        rec::save(app, &rec);
        stand
    });
    got.unwrap_or_else(|why| {
        note!("자리를 내지 못했어요: {why}");
        app.store.note_quiet(j.i("id"), NO_SITE);
        home
    })
}

/// 저장소를 보지 않고도 아는 것: 고칠 수 있는 일이고, 정해 둔 폴더가 있고, 자리를 쓰기로 했나.
pub fn suits(app: &A, j: &Row, home: &Path) -> bool {
    let c = conf::get();
    let kind = matches!(j.s("kind"), "" | "mission");
    // 읽고 답하는 일은 저장하지 않은 것까지 보아야 해서 원본에서 한다
    let reads = matches!(j.s("need"), "think" | "research");
    let level = levels::effective(&c, &app.store, &levels::facts(&app.store, Some(j))).0;
    kind && !reads && !truthy(&c["site"]["off"]) && home != conf::work_dir() && level != Level::Read
}

/// 있던 자리를 다시 쓰거나 새로 낸다.
fn settle_in<'a>(rec: &'a mut Rec, repo: &Repo, job: i64) -> Result<&'a mut Site, String> {
    let at = rec.sites.iter().position(|s| same(&s.origin, &repo.top));
    if let Some(i) = at.filter(|i| rec.sites[*i].standing() && rec.sites[*i].state.waits()) {
        let s = &mut rec.sites[i];
        (s.state, s.why, s.sub) = (State::Open, None, repo.sub.clone());
        return Ok(s);
    }
    let old = at.map(|i| rec.sites.remove(i));
    let taken: Vec<String> = rec.sites.iter().map(|s| s.name.clone()).collect();
    let made = make(repo, job, old.as_ref(), &taken);
    // 내지 못해도 앞서 합친 기록은 남아야 되돌릴 수 있다
    let (s, out) = match made {
        Ok(s) => (s, Ok(())),
        Err(e) => (old.unwrap_or_default(), Err(e)),
    };
    if out.is_ok() || !s.branch.is_empty() {
        rec.sites.push(s);
    }
    out?;
    rec.sites.last_mut().ok_or_else(String::new)
}

fn make(repo: &Repo, job: i64, old: Option<&Site>, taken: &[String]) -> Result<Site, String> {
    let g = git(&repo.top);
    g.run(&["worktree", "prune"]);
    let head = g.word(&["rev-parse", "HEAD"]).ok_or("HEAD 를 읽지 못했어요")?;
    let base_branch = g.word(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let branch = free_branch(&repo.top, job)?;
    let name = free_name(&repo.top, taken);
    let dir = free_dir(&root().join(job.to_string()), &name)?;
    let to = dir.to_string_lossy().into_owned();
    let tip = g.word(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]);
    let left = tip.as_deref().filter(|t| !g.ok(&["merge-base", "--is-ancestor", t, &head]));
    // 합치지 않고 둔 것이 가지에 있으면 거기서 이어 한다. 사람이 버린 것이면 새로 시작하되 두 주 동안은 찾을 수 있다
    let made = match left {
        Some(_) if old.is_none_or(|s| s.state.waits()) => g.long(&["worktree", "add", &to, &branch]),
        left => {
            if let Some(t) = left {
                safe::pin(&repo.top, job, t);
            }
            g.long(&["worktree", "add", "-B", &branch, &to, &head])
        }
    };
    let site = git(&dir);
    let Some(base) = site.word(&["rev-parse", "HEAD"]).filter(|_| same_top(&dir)) else {
        let _ = std::fs::remove_dir_all(&dir);
        g.run(&["worktree", "prune"]);
        return Err(last_line(&made));
    };
    copy::ignored(&repo.top, &dir);
    let mut dirty = g.names(&["diff", "--name-only", "-z", "HEAD"]);
    dirty.truncate(DIRTY_MAX);
    Ok(Site {
        kind: "git".into(),
        name,
        origin: repo.top.clone(),
        sub: repo.sub.clone(),
        branch,
        base_branch,
        base,
        opened: now(),
        noise: site.names(&["diff", "--name-only", "-z"]),
        dirty,
        hosted: crate::gitpr::remote::of(&repo.top).is_some(),
        dir,
        // 이어서 하는 일이면 앞에서 합친 것과 만들어 둔 PR 을 잇는다
        ..old.map(Site::carried).unwrap_or_default()
    })
}

/// 반쯤 만들다 만 폴더에서는 git 이 위쪽의 다른 저장소를 찾아 답한다.
fn same_top(dir: &Path) -> bool {
    git(dir).word(&["rev-parse", "--show-toplevel"]).is_some_and(|t| same(Path::new(&t), dir))
}

/// 이 일의 가지 이름. 사람이 그 가지를 다른 폴더에서 열어 두었으면 다음 이름.
fn free_branch(top: &Path, job: i64) -> Result<String, String> {
    let open = git(top).text(&["worktree", "list", "--porcelain"]).unwrap_or_default();
    let used = |b: &String| open.lines().any(|l| l.strip_prefix("branch refs/heads/") == Some(b));
    let names = std::iter::once(format!("plop-{job}")).chain((2..10).map(|n| format!("plop-{job}-{n}")));
    names.into_iter().find(|b| !used(b)).ok_or_else(|| "쓸 수 있는 가지 이름이 없어요".into())
}

fn free_name(top: &Path, taken: &[String]) -> String {
    let mut name = top.file_name().map_or_else(|| "repo".into(), |n| n.to_string_lossy().into_owned());
    while taken.contains(&name) {
        name += "-2";
    }
    name
}

/// 비어 있는 폴더. 앞서 치우지 못한 것이 남아 있으면(윈도우에서 파일이 열려 있을 때) 옆자리를 쓴다.
fn free_dir(under: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(under).map_err(|e| e.to_string())?;
    let names = std::iter::once(name.to_string()).chain((2..10).map(|n| format!("{name}-{n}")));
    let free = |d: &PathBuf| {
        // 기록이 없는 자리라도 살아 있으면 고친 것이 들어 있을 수 있다
        if d.exists() && !same_top(d) {
            let _ = std::fs::remove_dir_all(d);
        }
        !d.exists()
    };
    names.map(|n| under.join(n)).find(free).ok_or_else(|| "자리를 낼 폴더를 비우지 못했어요".into())
}

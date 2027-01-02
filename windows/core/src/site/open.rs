//! 자리를 낸다(server/worksite.py 의 open_site·install 의 run_one).
use super::git::{git, last_line, same};
use super::mode::{self, Mode};
use super::rec::{self, owner, Rec, Site, State};
use super::repo::{self, Repo};
use super::{copy, root, safe, share, Sites};
use crate::app::A;
use crate::permissions::levels::{self, Level};
use crate::project::{note, rules};
use crate::store::Row;
use crate::util::*;
use crate::{conf, note};
use std::path::{Path, PathBuf};

const NO_SITE: &str = "별도 작업 폴더를 만들지 못해 원래 폴더에서 바로 작업해요.";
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
    let plan = Plan::of(app, j, &repo.top);
    let from = match mode::of(&app.store, j) {
        Mode::Reuse(n) if n != job && !super::active(app, n) => take_over(app, n, &repo.top),
        _ => None,
    };
    let got = app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        rec.sites.extend(from.filter(|f| !rec.sites.iter().any(|s| same(&s.origin, &f.origin))));
        let stand = app.of::<Sites>().on_repo(repo.top.clone(), || settle_in(&mut rec, &repo, job, &plan)).map(|s| {
            s.title = head(j.s("title"), 80);
            (s.commit, s.no_pr) = (plan.commit.clone(), plan.no_pr);
            s.stand()
        });
        rec::save(app, &rec);
        stand
    });
    got.unwrap_or_else(|why| {
        note!("작업 폴더를 만들지 못했어요: {why}");
        app.store.note_quiet(j.i("id"), NO_SITE);
        home
    })
}

/// 이 저장소에 걸리는 프로젝트 규칙에서 자리를 낼 때 쓰는 것.
struct Plan {
    prefix: String,
    setup: Vec<String>,
    shared: Vec<String>,
    sparse: Vec<String>,
    commit: Option<String>,
    no_pr: bool,
}

impl Plan {
    fn of(app: &A, j: &Row, top: &Path) -> Plan {
        let name = note::project(app, j);
        let r = rules::at(name.as_deref(), top);
        let list = |k: &str| r[k].as_array().into_iter().flatten().map(|v| st(v).to_string()).collect();
        let form = Some(st(&r["commit"]).to_string()).filter(|c| !c.is_empty());
        Plan {
            prefix: st(&r["branch_prefix"]).into(),
            setup: if r["policy"] == "skip" { vec![] } else { list("setup") },
            shared: list("shared"),
            sparse: list("sparse"),
            commit: form.or_else(|| note::remembered(&app.store, &name?)),
            no_pr: r["pr"] == "never",
        }
    }
}

/// 앞 일의 가지와 자리를 넘겨받는다. 되돌리기는 그 일의 몫이라 합친 기록은 두고 온다.
fn take_over(app: &A, from: i64, top: &Path) -> Option<Site> {
    app.of::<Sites>().on_job(from, || {
        let mut rec = rec::load(from);
        let s = rec.sites.iter_mut().find(|s| same(&s.origin, top) && !s.branch.is_empty() && !s.branch_gone)?;
        let state = if s.standing() && s.state.waits() { State::Open } else { State::Left };
        let taken = Site { state, rounds: vec![], why: None, held_at: None, merged_at: None, opened: now(), ..s.clone() };
        s.state = State::Reused;
        rec::save(app, &rec);
        Some(taken)
    })
}

/// 저장소를 보지 않고도 아는 것: 고칠 수 있는 일이고, 정해 둔 폴더가 있고, 자리를 쓰기로 했나.
pub fn suits(app: &A, j: &Row, home: &Path) -> bool {
    let c = conf::get();
    let kind = matches!(j.s("kind"), "" | "mission");
    // 읽고 답하는 일은 저장하지 않은 것까지 보아야 해서 원본에서 한다
    let reads = matches!(j.s("need"), "think" | "research");
    let level = levels::effective(&c, &app.store, &levels::facts(&app.store, Some(j))).0;
    let direct = mode::of(&app.store, j) == Mode::Direct;
    kind && !reads && !direct && !truthy(&c["site"]["off"]) && home != conf::work_dir() && level != Level::Read
}

/// 있던 자리를 다시 쓰거나 새로 낸다.
fn settle_in<'a>(rec: &'a mut Rec, repo: &Repo, job: i64, plan: &Plan) -> Result<&'a mut Site, String> {
    let at = rec.sites.iter().position(|s| same(&s.origin, &repo.top));
    if let Some(i) = at.filter(|i| rec.sites[*i].standing() && rec.sites[*i].state.waits()) {
        let s = &mut rec.sites[i];
        (s.state, s.why, s.sub) = (State::Open, None, repo.sub.clone());
        return Ok(s);
    }
    let old = at.map(|i| rec.sites.remove(i));
    let taken: Vec<String> = rec.sites.iter().map(|s| s.name.clone()).collect();
    let made = make(repo, job, old.as_ref(), &taken, plan);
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

fn make(repo: &Repo, job: i64, old: Option<&Site>, taken: &[String], plan: &Plan) -> Result<Site, String> {
    let g = git(&repo.top);
    g.run(&["worktree", "prune"]);
    let head = g.word(&["rev-parse", "HEAD"]).ok_or("HEAD 를 읽지 못했어요")?;
    let base_branch = g.word(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let branch = free_branch(&repo.top, job, &plan.prefix, old)?;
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
    if !plan.sparse.is_empty() {
        site.long(&[&["sparse-checkout", "set", "--cone", "--"][..], &plan.sparse.iter().map(String::as_str).collect::<Vec<_>>()].concat());
    }
    let shared = share::link(&repo.top, &dir, &plan.shared);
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
        setup: plan.setup.clone(),
        shared,
        dir,
        // 이어서 하는 일이면 앞에서 합친 것과 만들어 둔 PR 을 잇는다
        ..old.map(Site::carried).unwrap_or_default()
    })
}

/// 반쯤 만들다 만 폴더에서는 git 이 위쪽의 다른 저장소를 찾아 답한다.
fn same_top(dir: &Path) -> bool {
    git(dir).word(&["rev-parse", "--show-toplevel"]).is_some_and(|t| same(Path::new(&t), dir))
}

/// 이 일의 가지 이름. 앞서 쓰던 가지가 있으면 그것이고, 사람이 그 가지를 다른 폴더에서 열어 두었으면 다음 이름.
fn free_branch(top: &Path, job: i64, prefix: &str, old: Option<&Site>) -> Result<String, String> {
    let open = git(top).text(&["worktree", "list", "--porcelain"]).unwrap_or_default();
    let used = |b: &String| open.lines().any(|l| l.strip_prefix("branch refs/heads/") == Some(b));
    let kept = old.map(|s| s.branch.clone()).filter(|b| !b.is_empty());
    let names = kept.into_iter().chain([format!("{prefix}{job}")]).chain((2..10).map(|n| format!("{prefix}{job}-{n}")));
    names.into_iter().find(|b| !used(b)).ok_or_else(|| "쓸 수 있는 브랜치 이름이 없어요".into())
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
    names.map(|n| under.join(n)).find(free).ok_or_else(|| "작업 폴더를 만들 위치를 비우지 못했어요".into())
}

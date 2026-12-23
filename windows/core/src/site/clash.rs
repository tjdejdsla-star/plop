//! 원본과 겹쳐서 합치지 못한 자리 풀기(server/diffx.py 의 conflicts·resolve): 겹친 곳에서 한쪽 것을 고르거나, 하던 일이 다시 풀게 한다.
use super::git::{git, last_line, name_tag, Git};
use super::merge::{commit, Kept};
use super::rec::{self, Site};
use super::{routes, settle, still, Sites};
use crate::prelude::*;
use crate::work;

/// 겹친 곳에 남길 쪽.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Origin,
    Job,
}

impl Side {
    /// 자리에서 원본을 받아들이므로 git 이 보기에 자리가 ours, 원본이 theirs 다.
    fn name(self) -> &'static str {
        if self == Side::Origin {
            "theirs"
        } else {
            "ours"
        }
    }
}

/// 지금 원본에 합치면 겹치는 파일. 아무것도 바꾸지 않고 셈만 해 본다.
pub fn files(job: i64) -> Vec<String> {
    let mut out: Vec<String> = rec::load(job).sites.iter().filter(|s| s.state.waits() && s.origin.is_dir()).flat_map(clash).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn clash(s: &Site) -> Vec<String> {
    tried(s).1
}

/// 합쳐 본 모습(겹침 표시가 든 트리)과 겹친 파일.
pub fn tried(s: &Site) -> (Option<String>, Vec<String>) {
    let base = s.base_branch.as_deref().unwrap_or("HEAD");
    let o = git(&s.origin).run(&["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", base, &s.branch]);
    if o.code != 1 {
        return (None, vec![]); // 0 은 겹치지 않는다는 답이고, 나머지는 셈하지 못한 것이다(git 2.38 앞에는 이 셈이 없다)
    }
    let mut parts = o.out.split('\0').filter(|f| !f.is_empty()).map(String::from);
    (parts.next(), parts.collect())
}

/// POST /site/N/resolve {choice: mine(원본 것) | theirs(이 일 것) | redo(다시 풀게)}
pub fn resolve(app: &A, rq: &Rq) -> Res {
    let (id, d) = (rq.n(0), rq.json()?);
    let side = match st(&d["choice"]) {
        "mine" => Some(Side::Origin),
        "theirs" => Some(Side::Job),
        "redo" => None,
        _ => return bad(400, "choice 는 mine, theirs, redo 가운데 하나예요."),
    };
    still(app, id)?;
    let Some(side) = side else {
        redo(app, id).map_err(|why| Bad::new(409, why))?;
        return Ok(json!({"ok": true, "choice": "redo", "job": id}).into());
    };
    let title = app.store.job(id).map(|j| j.s("title").to_string()).unwrap_or_default();
    app.of::<Sites>().on_job(id, || settle_all(id, &title, side)).map_err(|why| Bad::new(409, why))?;
    app.store.note_quiet(id, if side == Side::Origin { "겹친 곳은 원본 것으로 두었어요." } else { "겹친 곳은 이 일 것으로 두었어요." });
    let mut out = routes::merge(app, id);
    let got = |k: &str| truthy(&out["result"][k]);
    if got("empty") && !["merged", "held", "conflict"].iter().any(|k| got(k)) {
        (out["ok"], out["say"]) = (json!(true), json!("겹친 곳을 원본 것으로 두니 더 합칠 것이 없어요."));
    }
    out["choice"] = d["choice"].clone();
    Ok(out.into())
}

/// 하던 일이 최신 원본을 받아 겹침을 풀게 이어서 시킨다. 끝나면 여느 때처럼 원본에 합친다.
pub fn redo(app: &A, id: i64) -> Result<(), String> {
    let rec = rec::load(id);
    let site = rec.sites.iter().find(|s| s.state.waits()).ok_or(NOWHERE)?;
    work::say(app, id, &settle::again(id, &site.name, &files(id), None))
}

const NOWHERE: &str = "겹침을 풀 자리가 없어요.";

fn settle_all(job: i64, title: &str, side: Side) -> Result<(), String> {
    let rec = rec::load(job);
    let waiting: Vec<&Site> = rec.sites.iter().filter(|s| s.state.waits()).collect();
    if waiting.is_empty() {
        return Err(NOWHERE.into());
    }
    if waiting.iter().any(|s| !s.standing()) {
        return Err("작업 자리가 치워져서 고를 수 없어요. '다시 풀게 하기'를 눌러 주세요.".into());
    }
    waiting.into_iter().try_for_each(|s| take(s, job, title, side).map_err(|why| format!("겹침을 풀지 못했어요: {why}")))
}

/// 자리에 최신 원본을 받아들이되, 겹친 곳은 고른 쪽으로 한다.
fn take(s: &Site, job: i64, title: &str, side: Side) -> Result<(), String> {
    let g = git(&s.dir);
    match commit(s, job, title) {
        Kept::Done => {}
        Kept::Torn(_) => finish(&g, s, side)?, // AI 가 풀다 만 겹침부터 고른 쪽으로 맺는다
        Kept::Failed(why) => return Err(why),
    }
    let mut args = name_tag(&s.dir);
    args.extend(["merge", "-q", "--no-edit", "--no-verify", "-X", side.name(), s.base_branch.as_deref().unwrap_or("HEAD")]);
    let said = g.long(&args);
    if said.ok() {
        return Ok(());
    }
    if g.names(&UNMERGED).is_empty() {
        g.run(&["merge", "--abort"]);
        return Err(last_line(&said));
    }
    finish(&g, s, side)
}

const UNMERGED: [&str; 4] = ["diff", "--name-only", "--diff-filter=U", "-z"];

/// 한쪽이 지우고 한쪽이 고친 파일처럼 git 이 스스로 고르지 못한 것까지 고른 쪽으로 하고 커밋한다.
fn finish(g: &Git<'_>, s: &Site, side: Side) -> Result<(), String> {
    for f in g.names(&UNMERGED) {
        let kept = g.ok(&["checkout", &format!("--{}", side.name()), "--", &f]) && g.ok(&["add", "-A", "--", &f]);
        if !kept {
            g.run(&["rm", "-q", "-f", "--", &f]);
        }
    }
    let mut args = name_tag(&s.dir);
    args.extend(["commit", "-q", "--no-edit", "--no-verify"]);
    let made = g.long(&args);
    if made.ok() {
        return Ok(());
    }
    g.run(&["merge", "--abort"]);
    Err(last_line(&made))
}

/// 겹쳐서 못 합친 일의 단추.
pub fn buttons(job: i64) -> Vec<Value> {
    let one = |id: &str, label: &str, choice: &str, ask: &str| json!({"id": id, "label": label, "do": "post", "url": format!("/site/{job}/resolve"), "body": {"choice": choice}, "place": "row", "ask": ask});
    vec![
        one("site_redo", "다시 풀게 하기", "redo", "최신 원본을 받아 겹친 곳을 다시 풀게 할까요?"),
        one("site_theirs", "이 일 것으로 합치기", "theirs", "겹친 곳은 이 일이 고친 것으로 하고 원본에 합칠까요? 나중에 되돌리기로 돌릴 수 있어요."),
        one("site_mine", "원본 것으로 합치기", "mine", "겹친 곳은 원본 것을 그대로 두고 나머지만 합칠까요? 나중에 되돌리기로 돌릴 수 있어요."),
    ]
}

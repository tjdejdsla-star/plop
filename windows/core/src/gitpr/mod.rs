//! GitHub(server/gitpr.py): 일이 고친 가지를 올려 PR 을 만들고, 검사와 리뷰를 보고, 합친다.
//! 밖으로 나가는 일이라 사람이 단추를 눌렀을 때(confirm)만 한다. 저절로 올리는 것은 없다.
//!
//!   gh     GitHub 프로그램 부르기, 깔기와 로그인      remote   저장소가 어느 누리집에 있나
//!   make   가지를 올리고 PR 만들기                    look     PR 의 지금 모습
//!   act    합치기, 닫기, 댓글 …                       watch    바뀐 것을 스레드에 알리기
//!   links  맡긴 글에 든 이슈·PR 주소                 fix      실패한 검사를 내 차례로
//!   own    올릴 글 미리 보기, 댓글 반영하기          auto     통과하면 합치기, 실패하면 고치기
//!   back   합친 PR 되돌리기                          why      실패한 검사의 까닭 한 줄
mod act;
mod auto;
mod back;
pub mod fix;
mod gh;
pub mod links;
mod look;
mod make;
mod own;
pub mod remote;
mod watch;
mod why;

#[cfg(test)]
pub use gh::Gh;

use crate::prelude::*;
use crate::route::words::neun_apart;
use crate::site::git::git;
use crate::site::rec::{self, Site};

/// PR 을 보러 가는 사이
const EVERY: u64 = 300;

fn confirmed(d: &Value, what: &str) -> Result<(), Bad> {
    if d["confirm"] == true {
        Ok(())
    } else {
        Err(Bad::new(400, format!("{} 한 번 묻고 해요(confirm 이 없어요).", neun_apart(what))))
    }
}

/// GitHub 저장소("주인/저장소")를 누가 보나: public, private, internal. gh 가 없거나 물어볼 수 없으면 None.
pub fn visibility(app: &A, repo: &str) -> Option<String> {
    let path = format!("repos/{repo}");
    let got = gh::quick(app, &["api", &path, "--jq", ".visibility"]);
    Some(got.out.trim().to_string()).filter(|v| got.ok() && !v.is_empty())
}

/// 하지 못했다는 답. 까닭(error)과 함께 고를 것을 싣는다.
fn refuse(mut why: Value) -> Res {
    why["ok"] = json!(false);
    Ok(Reply::Code(409, why))
}

/// 자리의 주인인 일. 미션은 나누기 앞의 일이 자리를 함께 쓴다.
fn owner(app: &A, job: i64) -> i64 {
    app.store.job(job).map_or(job, |j| rec::owner(&j))
}

/// 올릴 커밋. 합친 뒤 가지를 치웠어도 그때의 커밋은 남아 있다.
fn tip(s: &Site) -> Option<String> {
    let name = format!("refs/heads/{}", s.branch);
    git(&s.origin).word(&["rev-parse", "--verify", "--quiet", &name]).or_else(|| s.rounds.last().map(|r| r.branch.clone()))
}

/// 올릴 것이 있는 자리들.
fn places(app: &A, job: i64) -> Vec<Site> {
    let apart = |s: &Site| tip(s).is_some_and(|t| t != s.base);
    rec::load(owner(app, job)).sites.into_iter().filter(|s| !s.branch.is_empty() && s.origin.is_dir() && apart(s)).collect()
}

/// PR 을 만들어 둔 자리들.
fn sites(app: &A, job: i64) -> Result<Vec<Site>, Bad> {
    let all: Vec<Site> = rec::load(owner(app, job)).sites.into_iter().filter(|s| s.pr_number.is_some() && s.pr_repo.is_some()).collect();
    if all.is_empty() {
        return bad(404, "이 일에는 만든 PR 이 없어요.");
    }
    Ok(all)
}

/// 자리의 기록에 적는다.
fn write(app: &A, job: i64, s: &Site, f: impl FnOnce(&mut Site)) {
    crate::site::amend(app, owner(app, job), &s.origin, f);
}

/// 결과 화면의 단추. 개발하는 사람의 보기(전문가)에서만 보인다.
fn buttons(job: i64, m: &crate::site::Mark) -> Vec<Value> {
    let post = |id: &str, label: &str, url: String, ask: &str| json!({"id": id, "label": label, "do": "post", "url": url, "body": {"confirm": true}, "place": "row", "level": "expert", "ask": ask});
    let send = |label: &str, ask: &str| post("x_pr", label, format!("/site/{job}/pr"), ask);
    let pr = &m.pr;
    if pr.is_null() {
        return if m.hosted { vec![send("PR 만들기", "GitHub 에 이 일의 가지를 올리고 PR 을 만들까요?")] } else { vec![] };
    }
    if !["open", "draft"].contains(&st(&pr["state"])) {
        return vec![];
    }
    let see = json!({"id": "x_pr_open", "label": "PR 보기", "do": "link", "url": pr["url"], "place": "row", "level": "expert"});
    let merge = format!("GitHub 에서 이 PR 을 합칠까요? {}", act::MAIL);
    let mut out = vec![see, post("x_pr_merge", "PR 합치기", format!("/site/{job}/pr/merge"), &merge)];
    if pr["behind"] == true {
        out.insert(1, send("PR 에 고친 것 올리기", "그 뒤에 더 고친 것을 GitHub 의 PR 에 올릴까요?"));
    }
    out
}

/// 결과 카드의 PR 한 줄. 만든 PR 이 없으면 None.
pub fn line(app: &A, job: i64) -> Option<Value> {
    let pr = crate::site::mark(app, job).pr;
    let n = pr["number"].as_i64()?;
    let (state, text) = match (st(&pr["state"]), st(&pr["checks"])) {
        ("merged", _) if pr["back"]["merged"] == true => ("off", "GitHub에서 되돌렸어요"),
        ("merged", _) => ("in", "GitHub에서 PR을 합쳤어요"),
        ("closed", _) => ("off", "PR을 닫았어요"),
        (_, "fail") => ("held", "PR의 검사가 실패했어요"),
        (_, "pending") => ("run", "PR의 검사가 돌고 있어요"),
        _ => ("in", "GitHub에 PR을 올렸어요"),
    };
    let send = json!({"id": "push", "label": "고친 것 올리기", "call": {"path": format!("/site/{job}/pr"), "body": {"confirm": true}}});
    let behind = pr["behind"] == true && !["merged", "closed"].contains(&st(&pr["state"]));
    let told = Some(look::told(&pr)).filter(|t| !t.is_empty() && pr["state"] != "merged" && pr["state"] != "closed");
    let line = match told {
        _ if behind => format!("PR #{n} · 그 뒤에 더 고친 것은 아직 안 올렸어요."),
        Some(t) => format!("PR #{n} · {t}"),
        None => format!("PR #{n}"),
    };
    Some(json!({"id": "pr", "state": state, "text": text, "line": line, "acts": if behind { vec![send] } else { vec![] }}))
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let tools = out.entry("tools").or_insert_with(|| json!({}));
    tools["gh"] = gh::state(app);
    for d in out.get_mut("done").and_then(Value::as_array_mut).into_iter().flatten().filter(|d| d["closed"].is_null()) {
        let Some(job) = d["id"].as_i64() else { continue };
        decorate(app, job, d);
    }
}

/// 결과 하나에 PR 의 모습과 단추를 더한다.
pub fn decorate(app: &A, job: i64, d: &mut Value) {
    let m = crate::site::mark(app, job);
    if !m.pr.is_null() {
        if !d["x"].is_object() {
            d["x"] = json!({});
        }
        d["x"]["pr"] = json!({"number": m.pr["number"], "state": m.pr["state"], "checks": m.pr["checks"]});
    }
    if let Some(next) = d["next"].as_array_mut() {
        next.extend(buttons(job, &m));
    }
}

fn routes(r: &mut Router) {
    r.get("/gh", gh::show);
    r.post("/gh/setup", gh::setup);
    r.post("/site/{n}/pr", make::make);
    r.get("/site/{n}/pr", look::show);
    r.get("/site/{n}/pr/comments", look::comments);
    r.get("/site/{n}/pr/draft", own::draft);
    r.get("/site/{n}/pr/why", why::show);
    r.post("/site/{n}/pr/{s}", act::act);
    links::routes(r);
}

pub const PIECE: Piece = Piece { name: "gitpr", routes, state, every: EVERY, tick: watch::tick, finished: links::finished, ..Piece::NONE };

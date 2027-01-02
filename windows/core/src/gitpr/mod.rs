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
use std::collections::HashMap;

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

/// 화면이 보고 있던 PR(number)이 그사이 바뀌었으면 막는다. 번호를 보내지 않으면 그대로 지나간다.
fn still(d: &Value, sites: &[Site]) -> Result<(), Bad> {
    let now = |n: &Value| sites.iter().any(|s| s.pr_number.is_some_and(|p| n.to_string().trim_matches('"') == p.to_string()));
    match &d["number"] {
        n if n.is_null() || now(n) => Ok(()),
        _ => bad(409, "보고 있던 PR 이 지금 것과 달라요. 화면을 새로 연 뒤 다시 해 주세요."),
    }
}

/// 자리의 기록에 적는다.
fn write(app: &A, job: i64, s: &Site, f: impl FnOnce(&mut Site)) {
    crate::site::amend(app, owner(app, job), &s.origin, f);
}

/// 아직 PR 이 없고 낼 수 있을 때의 단추. 누르는 것이 허락이라 다시 묻지 않는다.
pub fn button(app: &A, job: i64) -> Option<Value> {
    let m = crate::site::mark(app, job);
    let can = m.pr.is_null() && m.hosted && gh::state(app)["state"] == "ready";
    can.then(|| json!({"id": "x_pr", "label": "PR 만들기", "do": "post", "url": format!("/site/{job}/pr"), "body": {"confirm": true}, "place": "row"}))
}

/// 결과 카드의 PR 한 줄. 누르면 바뀐 것 화면의 PR 자리가 열린다. 만든 PR 이 없으면 None.
pub fn line(app: &A, job: i64, busy: bool, need: &str) -> Option<Value> {
    let pr = crate::site::mark(app, job).pr;
    let n = pr["number"].as_i64()?;
    let asked = need == format!("pr:{job}"); // 검사가 실패했다는 것은 내 차례 카드가 말하고 있다
    let (state, text) = match (st(&pr["state"]), st(&pr["checks"])) {
        ("merged", _) if pr["back"]["merged"] == true => ("off", "GitHub에서 되돌렸어요"),
        ("merged", _) => ("in", "GitHub에서 PR을 합쳤어요"),
        ("closed", _) => ("off", "PR을 닫았어요"),
        (_, "fail") if !asked => ("held", "PR의 검사가 실패했어요"),
        (_, "running") => ("run", "PR 검사가 진행 중이에요"),
        _ => ("in", "GitHub에 PR을 올렸어요"),
    };
    let act =
        |id: &str, label: &str, path: &str, body: Value| json!([{"id": id, "label": label, "call": {"path": format!("/site/{job}/pr{path}"), "body": body}}]);
    let behind = pr["behind"] == true && !["merged", "closed"].contains(&st(&pr["state"]));
    let (line, acts) = match () {
        _ if busy || asked => ("", json!([])),
        _ if behind => ("그 뒤에 수정한 내용은 아직 올리지 않았어요.", act("push", "변경 내용 올리기", "", json!({"confirm": true}))),
        _ if state == "held" => (st(&pr["why"]), act("fix", "고치기", "/fix", json!({}))),
        _ => ("", json!([])),
    };
    Some(json!({"id": "pr", "job": job, "url": pr["url"], "state": state, "text": text, "note": format!("#{n}"), "open": "pr", "line": line, "acts": acts}))
}

/// 스레드의 줄마다 만들어 둔 PR 을 적는다.
pub fn tag<'a>(app: &A, rows: impl IntoIterator<Item = &'a mut Value>) {
    let of = |(job, pr)| Some((crate::threads::of(&app.store, "job", job)?, pr));
    let by: HashMap<i64, Value> = crate::site::pulls(app).into_iter().filter_map(of).collect();
    for d in rows {
        if let Some(pr) = by.get(&int(&d["id"])) {
            d["pr"] = json!({"number": pr["number"], "state": pr["state"], "checks": pr["checks"]});
        }
    }
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let tools = out.entry("tools").or_insert_with(|| json!({}));
    tools["gh"] = gh::state(app);
    for d in out.get_mut("done").and_then(Value::as_array_mut).into_iter().flatten().filter(|d| d["closed"].is_null()) {
        let Some(job) = d["id"].as_i64() else { continue };
        decorate(app, job, d);
    }
}

/// 결과 하나에 PR 의 모습을 더한다.
pub fn decorate(app: &A, job: i64, d: &mut Value) {
    let pr = crate::site::mark(app, job).pr;
    if pr.is_null() {
        return;
    }
    if !d["x"].is_object() {
        d["x"] = json!({});
    }
    d["x"]["pr"] = json!({"number": pr["number"], "state": pr["state"], "checks": pr["checks"]});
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

//! PR 의 지금 모습: 상태, 검사, 리뷰, 댓글(server/gitpr.py 의 view·comments·failed_detail).
use super::{auto, gh, own, sites, tip};
use crate::prelude::*;
use crate::site::rec::Site;

const FIELDS: &str = "number,url,title,body,state,isDraft,baseRefName,mergeable,reviewDecision,statusCheckRollup,latestReviews,comments,reviews,headRefOid";
const BAD: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE"];
const LOG_LINES: usize = 40;
const LOG_MOST: usize = 4000;
const GOOD: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];

/// 검사 하나의 끝.
fn end(c: &Value) -> &'static str {
    let end = [&c["conclusion"], &c["state"]].into_iter().map(st).find(|s| !s.is_empty()).unwrap_or("").to_uppercase();
    match end.as_str() {
        e if BAD.contains(&e) => "fail",
        "SKIPPED" => "skip",
        e if GOOD.contains(&e) => "pass",
        _ => "running",
    }
}

/// 검사마다 {name, state, url}
fn jobs(all: &Value) -> Vec<Value> {
    let first = |c: &Value, keys: [&str; 2]| keys.iter().map(|k| st(&c[*k]).to_string()).find(|s| !s.is_empty());
    let row = |c: &Value| json!({"name": first(c, ["name", "context"]), "state": end(c), "url": first(c, ["detailsUrl", "targetUrl"])});
    all.as_array().into_iter().flatten().map(row).collect()
}

/// 검사 여럿을 한마디로.
fn checks(all: &Value) -> &'static str {
    let all: Vec<&str> = all.as_array().into_iter().flatten().map(end).collect();
    match () {
        _ if all.is_empty() => "none",
        _ if all.contains(&"fail") => "fail",
        _ if all.contains(&"running") => "running",
        _ => "pass",
    }
}

/// "검사 3개 통과 · 댓글 1개". 셀 것이 없으면 빈 글.
pub fn told(last: &Value) -> String {
    let n = &last["count"];
    let jobs = match st(&last["checks"]) {
        "fail" => format!("검사 {}개 실패", int(&n["fail"]).max(1)),
        "running" => format!("검사 {}개 도는 중", int(&n["running"]).max(1)),
        "pass" if int(&n["pass"]) > 0 => format!("검사 {}개 통과", int(&n["pass"])),
        _ => String::new(),
    };
    let talk = Some(int(&n["talk"])).filter(|n| *n > 0).map(|n| format!("댓글 {n}개")).unwrap_or_default();
    [jobs, talk].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn view(app: &A, s: &Site) -> Result<Value, String> {
    let (number, repo) = (s.pr_number.unwrap_or(0), s.pr_repo.as_deref().unwrap_or(""));
    let v = gh::ask(app, &["pr", "view", &number.to_string(), "--repo", repo, "--json", FIELDS])?;
    let state = match st(&v["state"]).to_lowercase() {
        s if s == "open" && v["isDraft"] == true => "draft".into(),
        s if s.is_empty() => "open".into(),
        s => s,
    };
    let reviews = v["latestReviews"].as_array().map_or(0, Vec::len);
    let review = match st(&v["reviewDecision"]) {
        "APPROVED" => "approved",
        "CHANGES_REQUESTED" => "changes",
        _ if reviews > 0 => "commented",
        _ => "none",
    };
    let mergeable = match st(&v["mergeable"]) {
        "MERGEABLE" => json!(true),
        "CONFLICTING" => json!(false),
        _ => Value::Null,
    };
    let jobs = jobs(&v["statusCheckRollup"]);
    let of = |state: &str| jobs.iter().filter(|j| j["state"] == state).count();
    // 줄에 단 댓글은 따로 물어야 해서, 보고 온 때마다 세지 않고 읽을 때(comments) 함께 센다
    let talk = ["comments", "reviews"].iter().flat_map(|k| v[*k].as_array().into_iter().flatten()).filter(|c| !st(&c["body"]).trim().is_empty()).count();
    let count = json!({"pass": of("pass"), "fail": of("fail"), "running": of("running"), "talk": talk.max(int(&s.pr_last["count"]["talk"]) as usize)});
    Ok(json!({
        "title": st(&v["title"]), "body": st(&v["body"]), "base": st(&v["baseRefName"]), "branch": s.branch, "jobs": jobs, "count": count,
        "number": number, "url": if st(&v["url"]).is_empty() { json!(s.pr) } else { v["url"].clone() }, "state": state,
        "checks": checks(&v["statusCheckRollup"]), "review": review, "mergeable": mergeable, "reviews": reviews,
        "head": st(&v["headRefOid"]), "site": s.name, "repo": repo,
    }))
}

/// 보고 온 것을 자리에 적어 둔다. 목록과 단추는 이것을 본다.
pub fn keep(app: &A, job: i64, s: &Site, v: &Value) {
    let mut last = json!({"number": v["number"], "state": v["state"], "checks": v["checks"], "review": v["review"], "reviews": v["reviews"], "head": v["head"], "count": v["count"]});
    super::write(app, job, s, |s| {
        super::fix::since(&s.pr_last, &mut last);
        s.pr_last = last;
    });
}

pub fn show(app: &A, rq: &Rq) -> Res {
    let job = rq.n(0);
    let mut prs = vec![];
    for s in sites(app, job)? {
        let mut v = view(app, &s).map_err(|e| Bad::new(502, format!("PR 을 보지 못했어요: {}", head(&e, 160))))?;
        keep(app, job, &s, &v);
        v["say"] = json!(told(&v));
        v["behind"] = json!(tip(&s) != s.pr_tip);
        v["auto"] = auto::state(&s);
        v["back"] = s.pr_own["back"].clone();
        prs.push(v);
    }
    app.store.changed();
    let mut out = prs[0].clone();
    out["prs"] = json!(prs);
    out["mail"] = json!(super::act::MAIL);
    Ok(out.into())
}

pub fn comments(app: &A, rq: &Rq) -> Res {
    let (mut all, taken) = (vec![], own::taken(app, super::owner(app, rq.n(0))));
    for s in sites(app, rq.n(0))? {
        let got = said(app, &s).map_err(|e| Bad::new(502, format!("PR 을 보지 못했어요: {}", head(&e, 160))))?;
        let n = got.iter().filter(|c| !st(&c["body"]).trim().is_empty()).count();
        if s.pr_last.is_object() && s.pr_last["count"]["talk"] != n {
            super::write(app, rq.n(0), &s, |s| s.pr_last["count"]["talk"] = json!(n));
        }
        all.extend(got);
    }
    for c in &mut all {
        c["taken"] = taken[st(&c["id"])].clone();
    }
    all.sort_by(|a: &Value, b: &Value| st(&a["at"]).cmp(st(&b["at"])));
    Ok(json!({"comments": all}).into())
}

/// 달린 말 모두: 댓글(comment), 검토(review), 줄에 단 것(line).
pub fn said(app: &A, s: &Site) -> Result<Vec<Value>, String> {
    let (number, repo) = (s.pr_number.unwrap_or(0).to_string(), s.pr_repo.as_deref().unwrap_or(""));
    let v = gh::ask(app, &["pr", "view", &number, "--repo", repo, "--json", "comments,reviews"])?;
    let lines = gh::ask(app, &["api", &format!("repos/{repo}/pulls/{number}/comments")]).unwrap_or_default();
    let of = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut out: Vec<Value> = of(&v["comments"])
        .iter()
        .map(|c| json!({"kind": "comment", "id": st(&c["id"]), "url": c["url"], "who": st(&c["author"]["login"]), "body": st(&c["body"]), "at": st(&c["createdAt"]), "site": s.name}))
        .collect();
    out.extend(of(&v["reviews"]).iter().map(|c| {
        let state = st(&c["state"]).to_lowercase();
        json!({"kind": "review", "id": st(&c["id"]), "who": st(&c["author"]["login"]), "body": st(&c["body"]), "at": st(&c["submittedAt"]), "state": state, "site": s.name})
    }));
    out.extend(of(&lines).iter().map(|c| {
        let line = if c["line"].is_null() { &c["original_line"] } else { &c["line"] };
        json!({"kind": "line", "id": format!("line:{}", int(&c["id"])), "reply_to": c["in_reply_to_id"], "url": c["html_url"], "hunk": st(&c["diff_hunk"]), "who": st(&c["user"]["login"]), "body": st(&c["body"]), "at": st(&c["created_at"]), "path": st(&c["path"]), "line": line, "site": s.name})
    }));
    Ok(out)
}

/// 실패한 실행의 번호. 없으면 None.
pub fn failed_run(app: &A, s: &Site) -> Option<i64> {
    let repo = s.pr_repo.as_deref()?;
    let runs = gh::ask(app, &["run", "list", "--repo", repo, "--branch", &s.branch, "--limit", "5", "--json", "databaseId,conclusion"]).ok()?;
    let bad = |r: &&Value| ["failure", "timed_out", "startup_failure"].contains(&st(&r["conclusion"]).to_lowercase().as_str());
    runs.as_array()?.iter().find(bad)?["databaseId"].as_i64()
}

/// 실패한 실행의 기록 끝 몇 줄. 못 받으면 빈 글.
pub fn failed_log(app: &A, s: &Site) -> String {
    let Some(run) = failed_run(app, s) else { return String::new() };
    let o = gh::run(app, &["run", "view", &run.to_string(), "--repo", s.pr_repo.as_deref().unwrap_or(""), "--log-failed"], None);
    let lines: Vec<&str> = o.out.trim().lines().collect();
    let end = lines[lines.len().saturating_sub(LOG_LINES)..].join("\n");
    end.chars().skip(end.chars().count().saturating_sub(LOG_MOST)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_checks_become_one_word() {
        assert_eq!(checks(&json!([])), "none");
        assert_eq!(checks(&json!([{"conclusion": "SUCCESS", "status": "COMPLETED"}, {"state": "SUCCESS"}])), "pass");
        assert_eq!(checks(&json!([{"conclusion": "SUCCESS"}, {"status": "IN_PROGRESS", "conclusion": ""}])), "running");
        assert_eq!(checks(&json!([{"status": "IN_PROGRESS"}, {"conclusion": "FAILURE"}])), "fail");
    }
}

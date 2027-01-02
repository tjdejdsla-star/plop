//! 만든 PR 에 하는 것: 합치기, 닫기, 다시 열기, 고치기, 댓글, 검사 다시 돌리기(server/gitpr.py 의 r_pr_act).
use super::{gh, look, refuse, sites, write};
use crate::prelude::*;
use crate::site::rec::Site;

/// 하는 것마다 한 번 묻고 해야 하는지와, 하고 나서 적을 말.
const ACTS: [(&str, &str, &str); 7] = [
    ("merge", "PR 합치기", "합쳤어요"),
    ("close", "PR 닫기", "닫았어요"),
    ("reopen", "PR 다시 열기", "다시 열었어요"),
    ("comment", "댓글 달기", "에 댓글을 달았어요"),
    ("ready", "", "검토 받을 준비로 바꿨어요"),
    ("edit", "", "고쳤어요"),
    ("rerun", "", "실패한 검사를 다시 실행해요"),
];
/// 합치기 앞에 사람이 알아야 하는 것. GitHub 에서 합치면 커밋에 그 계정의 메일이 남는다.
pub const MAIL: &str = pc!(pc!(
    "합친 커밋에는 GitHub 이 주는 가린 메일(users.noreply.github.com)을 적어요. 그래도 가지의 커밋에는 이 PC 의 git 에 정해 둔 이름과 메일이 그대로 남아요."
));
const MAIL_ASK: &str = "가린 메일로는 합치지 못했어요. 그대로 합치면 합친 커밋에 GitHub 계정의 메일이 적혀 누구나 볼 수 있어요. 그래도 합칠까요?";
const LONGEST: usize = 20_000;

pub fn act(app: &A, rq: &Rq) -> Res {
    let (job, d) = (rq.n(0), rq.json()?);
    match rq.s(1) {
        "fix" => return super::fix::start(app, job),
        "take" => return super::own::take(app, job, &d),
        "auto" => return super::auto::set(app, job, &d),
        "revert" => return super::back::start(app, job, &d),
        _ => {}
    }
    let Some((act, asks, did)) = ACTS.iter().find(|a| a.0 == rq.s(1)) else { return bad(404, "그런 동작은 없어요.") };
    if !asks.is_empty() {
        super::confirmed(&d, asks)?;
    }
    let (mut out, all) = (vec![], sites(app, job)?);
    if *act == "merge" {
        super::still(&d, &all)?;
    }
    for s in all {
        let number = s.pr_number.unwrap_or(0);
        let done = match *act {
            "merge" => merge(app, job, &s, &d)?,
            "rerun" => rerun(app, &s),
            _ => call(app, &args(app, &s, act, &d)?),
        };
        if done.is_ok() && *act == "rerun" {
            write(app, job, &s, |s| s.pr_last["checks"] = json!("running"));
        }
        if done.is_ok() {
            app.store.note_quiet(job, &format!("PR #{number} {did}"));
        }
        out.push(json!({"site": s.name, "number": number, "ok": done.is_ok(), "error": done.err()}));
    }
    app.store.changed();
    match out.iter().find(|r| r["ok"] != true) {
        // 메일을 보이고도 합칠지는 사람이 정한다. mail: true 를 붙여 다시 부르면 그대로 합친다
        Some(r) if r["error"] == MAIL_ASK && d["asks"] == true => Ok(json!({"ok": true, "ask": MAIL_ASK, "mail": true}).into()),
        Some(r) if r["error"] == MAIL_ASK => refuse(json!({"error": MAIL_ASK, "ask": MAIL_ASK, "mail": true, "results": out})),
        Some(r) => refuse(json!({"error": r["error"], "results": out})),
        None => Ok(json!({"ok": true, "say": format!("PR #{} {did}.", out[0]["number"]), "results": out}).into()),
    }
}

fn call(app: &A, args: &[String]) -> Result<(), String> {
    let o = gh::run(app, &args.iter().map(String::as_str).collect::<Vec<_>>(), None);
    if o.ok() {
        Ok(())
    } else {
        Err(gh::why(&o))
    }
}

fn args(app: &A, s: &Site, act: &str, d: &Value) -> Result<Vec<String>, Bad> {
    let (number, repo) = (s.pr_number.unwrap_or(0).to_string(), s.pr_repo.clone().unwrap_or_default());
    let mut a: Vec<String> = ["pr", act, &number, "--repo", &repo].map(String::from).to_vec();
    let given = |k: &str| Some(st(&d[k]).trim()).filter(|s| !s.is_empty());
    match act {
        "edit" => {
            a.extend(given("title").into_iter().flat_map(|t| ["--title".into(), head(t, 200)]));
            a.extend(d["body"].as_str().into_iter().flat_map(|b| ["--body".into(), head(b, LONGEST)]));
            for (k, flag) in [("reviewers", "--add-reviewer"), ("labels", "--add-label")] {
                let names: Vec<&str> = d[k].as_array().into_iter().flatten().map(st).filter(|s| !s.trim().is_empty()).collect();
                if !names.is_empty() {
                    a.extend([flag.to_string(), names.join(",")]);
                }
            }
            if a.len() == 5 {
                return Err(Bad::new(400, "바꿀 것(title·body·reviewers·labels)을 주세요."));
            }
        }
        "comment" => {
            let Some(text) = given("body").map(|t| head(t, LONGEST)) else { return Err(Bad::new(400, "댓글(body)이 비어 있어요.")) };
            if let Some(to) = d["reply"].as_i64() {
                return Ok(["api".into(), format!("repos/{repo}/pulls/{number}/comments/{to}/replies"), "-f".into(), format!("body={text}")].to_vec());
            }
            match (given("path"), d["line"].as_i64()) {
                (Some(path), Some(line)) => {
                    let tip = look::view(app, s).map_err(|e| Bad::new(502, format!("PR 을 보지 못했어요: {}", head(&e, 160))))?;
                    a = vec!["api".into(), format!("repos/{repo}/pulls/{number}/comments")];
                    let on = [("-f", format!("body={text}")), ("-f", format!("path={path}")), ("-F", format!("line={line}")), ("-f", "side=RIGHT".into())];
                    a.extend(on.into_iter().chain([("-f", format!("commit_id={}", st(&tip["head"])))]).flat_map(|(flag, v)| [flag.to_string(), v]));
                }
                _ => a.extend(["--body".into(), text]),
            }
        }
        _ => {}
    }
    Ok(a)
}

/// 합친 커밋에 계정의 메일이 적히지 않게 GitHub 이 주는 가린 메일로 합친다. 그것으로 안 되면 그대로 하지 않고 다시 묻는다.
pub fn merge(app: &A, job: i64, s: &Site, d: &Value) -> Result<Result<(), String>, Bad> {
    let done = send(app, s.pr_number.unwrap_or(0), s.pr_repo.as_deref().unwrap_or(""), d)?;
    if done.is_ok() {
        write(app, job, s, |s| s.pr_last["state"] = json!("merged"));
        crate::site::merged_outside(app, job, &s.origin);
    }
    Ok(done)
}

/// 그 번호의 PR 을 합친다.
pub fn send(app: &A, number: i64, repo: &str, d: &Value) -> Result<Result<(), String>, Bad> {
    let kept = conf::get();
    let way = [st(&d["method"]), st(&kept["gitpr"]["merge_method"])].into_iter().find(|m| ["squash", "merge", "rebase"].contains(m)).unwrap_or("squash");
    let mut a: Vec<String> = ["pr", "merge", &number.to_string(), "--repo", repo, &format!("--{way}")].map(String::from).to_vec();
    // rebase 는 가지의 커밋을 그대로 옮겨 새로 적을 메일이 없다
    let hide = way != "rebase" && d["mail"] != true;
    if hide {
        let me = gh::ask(app, &["api", "user"]).map_err(|e| Bad::new(502, format!("GitHub 계정을 보지 못했어요: {}", head(&e, 160))))?;
        a.extend(["--author-email".into(), format!("{}+{}@users.noreply.github.com", int(&me["id"]), st(&me["login"]))]);
    }
    let done = call(app, &a);
    if hide && done.as_ref().is_err_and(|e| e.to_lowercase().contains("email")) {
        return Ok(Err(MAIL_ASK.into()));
    }
    Ok(done)
}

fn rerun(app: &A, s: &Site) -> Result<(), String> {
    let run = look::failed_run(app, s).ok_or("다시 실행할 실패한 검사가 없어요.")?;
    call(app, &["run", "rerun", &run.to_string(), "--repo", s.pr_repo.as_deref().unwrap_or(""), "--failed"].map(String::from))
}

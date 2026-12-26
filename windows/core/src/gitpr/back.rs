//! GitHub 에서 합친 PR 을 되돌린다: 되돌리는 PR 을 만들고 그것을 합친다. 검사가 필요해 바로 합칠 수 없으면 만든 것까지만 하고 그렇게 말한다.
use super::{act, auto, gh, refuse, sites};
use crate::prelude::*;
use crate::site::rec::Site;

const MAKE: &str = "query=mutation($id:ID!){revertPullRequest(input:{pullRequestId:$id}){revertPullRequest{number url}}}";

/// POST /site/N/pr/revert {confirm, number?}
pub fn start(app: &A, job: i64, d: &Value) -> Res {
    super::confirmed(d, "PR 되돌리기")?;
    let all = sites(app, job)?;
    super::still(d, &all)?;
    let Some(s) = all.into_iter().rev().find(|s| s.pr_last["state"] == "merged" && s.pr_own["back"]["merged"] != true) else {
        return bad(409, "되돌릴 PR 이 없어요.");
    };
    let new = match s.pr_own["back"]["number"].as_i64() {
        Some(n) => json!({"number": n, "url": s.pr_own["back"]["url"]}),
        None => match make(app, &s) {
            Ok(v) => v,
            Err(why) => return refuse(json!({"error": format!("되돌리지 못했어요: {}", head(&why, 160))})),
        },
    };
    let n = int(&new["number"]);
    let merged = act::send(app, n, s.pr_repo.as_deref().unwrap_or(""), d)?.is_ok();
    auto::note(app, job, &s, "back", json!({"number": n, "url": new["url"], "merged": merged, "at": now()}));
    let say = if merged {
        format!("GitHub 에서 되돌렸어요. PR #{n} 이에요.")
    } else {
        format!("되돌리는 PR #{n} 을 만들었어요. 검사가 끝나면 다시 눌러 합쳐 주세요.")
    };
    app.store.note_quiet(job, &say);
    app.store.changed();
    Ok(json!({"ok": true, "merged": merged, "number": n, "url": new["url"], "say": say}).into())
}

fn make(app: &A, s: &Site) -> Result<Value, String> {
    let (number, repo) = (s.pr_number.unwrap_or(0).to_string(), s.pr_repo.as_deref().unwrap_or(""));
    let id = gh::ask(app, &["pr", "view", &number, "--repo", repo, "--json", "id"])?;
    let got = gh::ask(app, &["api", "graphql", "-f", MAKE, "-f", &format!("id={}", st(&id["id"]))])?;
    let new = got["data"]["revertPullRequest"]["revertPullRequest"].clone();
    if new["number"].is_i64() {
        Ok(new)
    } else {
        Err("GitHub 이 되돌리는 PR 을 만들어 주지 않았어요".into())
    }
}

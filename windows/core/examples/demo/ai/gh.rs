//! 가짜 GitHub 프로그램(gh). 지어낸 PR 둘을 보여 주고, 누른 것(합치기, 닫기)은 파일 하나에 적어 다음에 그대로 보인다.
use super::{line, Tool};
use plop_core::prelude::*;
use std::path::PathBuf;

fn kept(t: &Tool) -> PathBuf {
    t.root.join("home").join("gh.json")
}

pub fn main(t: &Tool) -> i32 {
    let a: Vec<&str> = t.args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["auth", "status", ..] => eprintln!("Logged in to github.com account demo-baker"),
        ["api", "user", "--jq", ..] => println!("demo-baker"),
        ["api", "user"] => line(&json!({"login": "demo-baker", "id": 1})),
        ["api", "rate_limit"] => line(&json!({"resources": {"core": {"limit": 5000, "remaining": 4980, "reset": (now() + 3000.0) as i64}}})),
        ["api", path] if path.ends_with("/comments") => {
            line(&json!([{"user": {"login": "demo-reviewer"}, "path": "index.html", "line": 24, "created_at": "2026-10-02T10:20:00Z",
            "body": t.t("단추 이름을 읽어 주는 말도 넣어 주면 좋겠어요.", "Could the button get a spoken label too?")}]))
        }
        ["repo", "view", ..] => line(&json!({"isFork": false, "parent": null})),
        ["pr", "view", n, ..] if t.args.last().is_some_and(|f| f == "comments,reviews") => line(&said(t, n)),
        ["pr", "view", n, ..] => line(&view(t, n)),
        ["pr", "create", ..] => println!("https://github.com/demo-bakery/reading-letter/pull/31"),
        ["pr", act @ ("merge" | "close" | "reopen" | "ready"), n, ..] => {
            let mut all = parse(&std::fs::read_to_string(kept(t)).unwrap_or_default());
            all[*n] = json!(act);
            return i32::from(std::fs::write(kept(t), all.to_string()).is_err());
        }
        ["run", "list", ..] => line(&json!([{"databaseId": 501, "conclusion": "failure"}])),
        _ => {}
    }
    0
}

/// 12 는 다 통과한 것, 그 밖은 검사 하나가 실패한 것.
fn view(t: &Tool, n: &str) -> Value {
    let done = parse(&std::fs::read_to_string(kept(t)).unwrap_or_default());
    let (state, draft) = match st(&done[n]) {
        "merge" => ("MERGED", false),
        "close" => ("CLOSED", false),
        "ready" => ("OPEN", false),
        _ => ("OPEN", n == "14"),
    };
    let good = n == "12";
    json!({
        "number": n.parse::<i64>().unwrap_or(0), "url": format!("https://github.com/demo-bakery/reading-letter/pull/{n}"), "state": state, "isDraft": draft,
        "mergeable": "MERGEABLE", "reviewDecision": if good { "APPROVED" } else { "" }, "headRefOid": "",
        "statusCheckRollup": [{"name": "build", "conclusion": "SUCCESS"}, {"name": "check", "conclusion": if good { "SUCCESS" } else { "FAILURE" }}],
        "latestReviews": if good { json!([{"state": "APPROVED", "author": {"login": "demo-reviewer"}}]) } else { json!([]) },
    })
}

fn said(t: &Tool, n: &str) -> Value {
    if n != "12" {
        return json!({"comments": [], "reviews": []});
    }
    json!({
        "comments": [{"author": {"login": "demo-reviewer"}, "createdAt": "2026-10-02T10:05:00Z", "body": t.t("큰 글씨에서도 잘 보여요. 고마워요.", "Looks good even with large text. Thank you.")}],
        "reviews": [{"author": {"login": "demo-reviewer"}, "submittedAt": "2026-10-02T11:00:00Z", "state": "APPROVED", "body": t.t("좋아요", "Looks good")}],
    })
}

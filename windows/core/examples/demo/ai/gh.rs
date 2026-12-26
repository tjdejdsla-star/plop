//! 가짜 GitHub 프로그램(gh). 지어낸 PR 셋(12 통과, 14 초안, 15 실패)을 보여 주고, 누른 것(합치기, 닫기, 댓글, 로그아웃)은 파일 하나에 적어 다음에 그대로 보인다.
use super::{line, Tool};
use plop_core::prelude::*;
use std::path::PathBuf;

const HOME: &str = "https://github.com/demo-bakery/reading-letter";

fn kept(t: &Tool) -> PathBuf {
    t.root.join("home").join("gh.json")
}

fn load(t: &Tool) -> Value {
    match parse(&std::fs::read_to_string(kept(t)).unwrap_or_default()) {
        v if v.is_object() => v,
        _ => json!({}),
    }
}

/// 누른 것을 적는다.
fn mark(t: &Tool, key: &str, v: Value) -> i32 {
    let mut all = load(t);
    all[key] = v;
    i32::from(std::fs::write(kept(t), all.to_string()).is_err())
}

/// 그 PR 에 새로 단 말 하나를 더한다.
fn add(t: &Tool, n: &str, v: Value) -> i32 {
    let key = format!("said:{n}");
    let mut all = load(t)[&key].as_array().cloned().unwrap_or_default();
    all.push(v);
    mark(t, &key, json!(all))
}

/// `-f body=글` 처럼 준 값.
fn given<'a>(a: &[&'a str], key: &str) -> &'a str {
    let head = format!("{key}=");
    a.iter().find_map(|s| s.strip_prefix(head.as_str())).unwrap_or("")
}

pub fn main(t: &Tool) -> i32 {
    let a: Vec<&str> = t.args.iter().map(String::as_str).collect();
    let out = load(t)["out"] == true;
    match a.as_slice() {
        ["auth", "status", ..] if out => return 1,
        ["auth", "status", ..] => eprintln!("Logged in to github.com account demo-baker"),
        ["auth", "logout", ..] => return mark(t, "out", json!(true)),
        ["auth", "login", ..] => {
            eprintln!("! First copy your one-time code: DEMO-1234");
            std::thread::sleep(std::time::Duration::from_secs(12)); // 사람이 코드를 넣는 동안
            return mark(t, "out", json!(false));
        }
        ["api", "user", "--jq", ..] => println!("demo-baker"),
        ["api", "user"] => line(&json!({"login": "demo-baker", "id": 1})),
        ["api", "rate_limit"] => line(&json!({"resources": {"core": {"limit": 5000, "remaining": 4980, "reset": (now() + 3000.0) as i64}}})),
        ["api", "graphql", ..] if t.args.iter().any(|s| s.contains("revertPullRequest")) => {
            line(&json!({"data": {"revertPullRequest": {"revertPullRequest": {"number": 32, "url": format!("{HOME}/pull/32")}}}}));
        }
        ["api", path, ..] if path.starts_with("search/issues") => line(&json!({"items": listed(t, path)})),
        ["api", path, rest @ ..] if path.ends_with("/replies") || (path.ends_with("/comments") && !rest.is_empty()) => {
            let parts: Vec<&str> = path.split('/').collect();
            let to = parts.iter().rev().nth(1).and_then(|n| n.parse::<i64>().ok());
            return add(
                t,
                parts[4],
                json!({"in_reply_to_id": to, "path": given(rest, "path"), "line": given(rest, "line").parse::<i64>().ok(), "body": given(rest, "body")}),
            );
        }
        ["api", path] if path.ends_with("/comments") => line(&lines(t, path.split('/').nth(4).unwrap_or(""))),
        // DEMO_FORK 를 주면 옮겨 온 저장소인 척한다. 원본에 낼지 내 것에 낼지 고르는 화면을 볼 때 쓴다
        ["repo", "view", path, ..] => {
            let fork = std::env::var_os("DEMO_FORK").is_some();
            let parent = fork.then(|| json!({"name": path.rsplit('/').next(), "owner": {"login": "demo-original"}}));
            line(&json!({"isFork": fork, "parent": parent}));
        }
        ["pr", "view", n, ..] => line(&view(t, n)),
        ["pr", "create", rest @ ..] => {
            let after = |key: &str| rest.iter().position(|a| *a == key).and_then(|i| rest.get(i + 1)).copied().unwrap_or("");
            let home = format!("https://github.com/{}", after("--repo"));
            let body = std::io::read_to_string(std::io::stdin()).unwrap_or_default();
            println!("{home}/pull/31");
            return mark(t, "made", json!({"home": home, "title": after("--title"), "body": body, "draft": rest.contains(&"--draft")}));
        }
        ["pr", "comment", n, .., "--body", text] => return add(t, n, json!({"body": text})),
        ["pr", act @ ("merge" | "close" | "reopen" | "ready"), n, ..] => return mark(t, n, json!(act)),
        ["run", "list", ..] => line(&json!([{"databaseId": 501, "conclusion": "failure"}])),
        ["run", "rerun", ..] => return mark(t, "rerun", json!(now())),
        ["run", "view", ..] => println!("test\tRun node --test\texpected 14 letters, got 13\ntest\tRun node --test\tError: letters.test.js failed at line 8"),
        _ => {}
    }
    0
}

/// 12 는 다 통과한 것, 15 는 검사 하나가 실패한 것, 그 밖은 막 올려 도는 중인 것.
fn view(t: &Tool, n: &str) -> Value {
    let all = load(t);
    let (state, draft) = match st(&all[n]) {
        "merge" => ("MERGED", false),
        "close" => ("CLOSED", false),
        "ready" => ("OPEN", false),
        _ => ("OPEN", n == "14" || (n == "31" && all["made"]["draft"] == true)),
    };
    let last = match n {
        "12" => ("COMPLETED", "SUCCESS"),
        "15" if now() - all["rerun"].as_f64().unwrap_or(0.0) > 60.0 => ("COMPLETED", "FAILURE"),
        _ => ("IN_PROGRESS", ""),
    };
    let check =
        |name: &str, (status, end): (&str, &str)| json!({"name": name, "status": status, "conclusion": end, "detailsUrl": format!("{HOME}/actions/runs/501")});
    let good = n == "12";
    let who = json!({"login": "demo-reviewer"});
    let (mut comments, mut reviews) = (vec![], vec![]);
    if good {
        comments.push(json!({"id": "IC_1", "author": who, "createdAt": "2026-10-02T10:05:00Z", "url": format!("{HOME}/pull/12#1"), "body": t.t("큰 글씨에서도 잘 보여요. 고마워요.", "Looks good even with large text. Thank you.")}));
        reviews.push(json!({"id": "PRR_1", "author": who, "submittedAt": "2026-10-02T11:00:00Z", "state": "APPROVED", "body": t.t("좋아요", "Looks good")}));
    }
    let said = all[format!("said:{n}")].as_array().cloned().unwrap_or_default();
    comments.extend(
        said.iter()
            .enumerate()
            .filter(|(_, c)| st(&c["path"]).is_empty() && c["in_reply_to_id"].is_null())
            .map(|(i, c)| json!({"id": format!("IC_9{i}"), "author": {"login": "demo-baker"}, "createdAt": "2026-10-15T05:20:00Z", "body": c["body"]})),
    );
    let made = Some(&all["made"]).filter(|m| n == "31" && m.is_object());
    let home = made.map_or(HOME, |m| st(&m["home"]));
    let written = |key: &str, else_: &str| made.map_or(else_.to_string(), |m| st(&m[key]).to_string());
    json!({
        "id": format!("PR_{n}"), "number": n.parse::<i64>().unwrap_or(0), "url": format!("{home}/pull/{n}"), "state": state, "isDraft": draft, "baseRefName": "main",
        "title": written("title", &if good { t.t("큰 글씨에서도 안 잘리게", "No clipped text at large sizes") } else { t.t("지난 편지 모아 보기", "All past letters on one page") }),
        "body": written("body", &if good { t.t("단추의 크기를 글씨에 맞췄어요.", "Buttons now follow the text size.") } else { t.t("지난 편지를 달마다 묶어 보여요.", "Past letters grouped by month.") }),
        "mergeable": "MERGEABLE", "reviewDecision": if good { "APPROVED" } else { "" }, "headRefOid": format!("demo{n}"),
        "statusCheckRollup": [check("build", ("COMPLETED", "SUCCESS")), check("test", last), check("format", ("COMPLETED", "SUCCESS"))],
        "latestReviews": reviews, "comments": comments, "reviews": reviews,
    })
}

/// 줄에 단 댓글.
fn lines(t: &Tool, n: &str) -> Value {
    let who = json!({"login": "demo-reviewer"});
    let mut out = match n {
        "12" => vec![
            json!({"id": 9001, "user": who, "path": "style.css", "line": 24, "created_at": "2026-10-02T10:20:00Z", "html_url": format!("{HOME}/pull/12#9001"),
            "diff_hunk": "@@ -20,6 +20,8 @@ button {\n-  min-height: 44px;\n+  min-height: 2.75em;",
            "body": t.t("가장 작은 글씨에서도 손가락으로 누르기에 넉넉할까요?", "Is it still big enough to tap at the smallest text size?")}),
        ],
        "15" => vec![
            json!({"id": 9002, "user": who, "path": "index.html", "line": 12, "created_at": "2026-10-14T02:10:00Z", "html_url": format!("{HOME}/pull/15#9002"),
            "diff_hunk": "@@ -10,3 +10,5 @@\n+    <h2>지난 편지</h2>", "body": t.t("달 이름 옆에 편지 수도 보이면 좋겠어요.", "It would help to show how many letters are in each month.")}),
        ],
        _ => vec![],
    };
    let said = load(t)[format!("said:{n}")].as_array().cloned().unwrap_or_default();
    out.extend(said.iter().enumerate().filter(|(_, c)| !st(&c["path"]).is_empty() || c["in_reply_to_id"].is_i64()).map(|(i, c)| {
        json!({"id": 9100 + i, "in_reply_to_id": c["in_reply_to_id"], "user": {"login": "demo-baker"}, "path": c["path"], "line": c["line"], "created_at": "2026-10-15T05:21:00Z", "body": c["body"]})
    }));
    json!(out)
}

/// 고를 이슈와 PR.
fn listed(t: &Tool, path: &str) -> Vec<Value> {
    let row = |kind: &str, n: i64, title: &str| json!({"html_url": format!("{HOME}/{kind}/{n}"), "title": title});
    match (path.contains("is:pr"), path.contains("author:")) {
        (true, true) => vec![
            row("pull", 12, &t.t("큰 글씨에서도 안 잘리게", "No clipped text at large sizes")),
            row("pull", 15, &t.t("지난 편지 모아 보기", "All past letters on one page")),
        ],
        (true, false) => vec![row("pull", 18, &t.t("편지 받는 날 고르기", "Choose the day letters arrive"))],
        (false, true) => vec![row("issues", 21, &t.t("편지가 두 번 와요", "Letters arrive twice"))],
        (false, false) => vec![
            row("issues", 19, &t.t("어두운 화면에서 제목이 안 보여요", "Titles are hard to see in dark mode")),
            row("issues", 21, &t.t("편지가 두 번 와요", "Letters arrive twice")),
        ],
    }
}

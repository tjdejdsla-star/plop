//! 바뀐 것을 살펴볼 때 누르는 것: 덩이 하나만 되돌리고 다시 넣기, 겹친 자리, 가지, 메모, PR 의 댓글과 켜 두는 것과 되돌리기.
use super::fake::done;
use super::pr_tests::{finished, Hub, VIEW};
use super::site_tests::{edit, job_in, Home, README};
use super::tests::open;
use super::*;
use serde_json::Value;
use std::fs;

const LONG: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n";

#[test]
fn one_piece_goes_back_and_comes_again() {
    let d = open(json!({}));
    let home = Home::new(&[("long.txt", LONG)]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "long.txt", "2\n3\n", "2\n셋\n");
        edit(&req.cwd, "long.txt", "18\n", "열여덟\n");
        done("요약: 했어요")
    });
    let id = job_in(&d, "두 군데 고치기", &home.0);
    d.start();
    d.until(id, "done");
    d.app.store.wait_for(5.0, || running(&d.app).is_empty().then_some(())).unwrap();
    let diff = || d.ask("GET", &format!("/jobs/{id}/diff"), Value::Null).1;
    assert!(st(&diff()["sites"][0]["patch"]).contains("@@ -15,6 +15,6 @@"), "{}", diff());
    let post = |body: Value| d.ask("POST", &format!("/site/{id}/revert-file"), body);
    let one = json!({"path": "long.txt", "hunk": {"old": 15, "new": 15}, "confirm": true});
    let (code, v) = post(one.clone());
    assert_eq!((code, &v["say"]), (200, &json!("그 부분만 되돌렸어요.")), "{v}");
    assert_eq!(home.read("long.txt"), LONG.replace("\n3\n", "\n셋\n"));
    let out = diff()["taken"].clone();
    assert_eq!((&out[0]["path"], &out[0]["hunk"]), (&json!("long.txt"), &json!({"old": 15, "new": 15})), "{out}");
    assert_eq!(post(one.clone()).0, 409, "이미 되돌린 것");
    let (code, back) = d.ask("POST", st(&v["undo"]["path"]), v["undo"]["body"].clone());
    assert_eq!(code, 200, "{back}");
    assert!(home.read("long.txt").contains("열여덟"));
    assert_eq!(diff()["taken"], Value::Null);
    // 우리가 되돌렸다가 다시 넣은 것은 남이 고친 것이 아니라서 파일째 되돌릴 수 있다
    assert_eq!(post(json!({"path": "long.txt", "confirm": true})).0, 200);
    assert_eq!(home.read("long.txt"), LONG);
    assert_eq!((post(json!({"redo": "없는것", "confirm": true})).0, post(json!({"path": "long.txt"})).0), (404, 400));
    let said = ["그 부분만 되돌렸어요.", "그 파일만 되돌렸어요.", "되돌린 내용을 다시 적용했어요.", "그 부분이 뒤에 또 바뀌어서 되돌리지 않았어요."];
    assert_eq!(crate::testing::without_english(said), [""; 0]);
}

#[test]
fn a_clash_shows_both_sides_and_the_branch_shows_its_commits() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README), ("b.txt", "하나\n")]);
    // 풀 때마다 원본이 같은 줄을 또 바꿔서 두 번을 풀고도 남는다
    let (origin, turn) = (home.0.clone(), std::sync::atomic::AtomicUsize::new(0));
    let (started, rounds) = std::sync::mpsc::channel();
    d.fakes.add("claude", move |req, _, _| {
        let n = turn.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        started.send(n).unwrap();
        fs::write(req.cwd.join("b.txt"), "이 일의 것\n").unwrap();
        fs::write(origin.join("b.txt"), format!("원본의 것 {n}\n")).unwrap();
        let commit = std::process::Command::new("git").args(["commit", "-qam", "먼저 고침"]).current_dir(&origin).output().unwrap();
        assert!(commit.status.success(), "원본을 고친 기록이 빠짐: {commit:?}");
        done("요약: 했어요")
    });
    let id = job_in(&d, "겹치는 일", &home.0);
    super::clash_tests::await_unresolved_clash(&d, id, rounds);
    let (code, v) = d.ask("GET", &format!("/site/{id}/clash"), Value::Null);
    assert_eq!(code, 200, "{v}");
    let spot = &v["files"][0]["spots"][0];
    assert_eq!((&v["files"][0]["path"], &spot["origin"], &spot["job"]), (&json!("b.txt"), &json!(["원본의 것 2"]), &json!(["이 일의 것"])), "{v}");
    let (_, v) = d.ask("GET", &format!("/site/{id}/commits"), Value::Null);
    let s = &v["sites"][0];
    assert_eq!((s["commits"].as_array().map(Vec::len), &s["open"]), (Some(1), &json!(true)), "{v}");
    home.git(&["branch", "other"]);
    assert_eq!(d.ask("POST", &format!("/site/{id}/base"), json!({"branch": "없는가지"})).0, 404);
    assert_eq!(d.ask("POST", &format!("/site/{id}/base"), json!({"branch": "other"})).0, 200);
    assert_eq!(d.ask("GET", &format!("/site/{id}/commits"), Value::Null).1["sites"][0]["base"], "other");
}

#[test]
fn a_note_can_be_changed_or_taken_away_until_it_is_sent() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let id = finished(&d, &home);
    let at = format!("/jobs/{id}/notes");
    let line = |say: &str| json!({"at": {"kind": "line", "path": "README.md", "line": 1, "quote": "한 줄"}, "say": say});
    d.ask("POST", &at, line("하나"));
    d.ask("POST", &at, line("둘"));
    let mut again = line("하나를 고침");
    again["id"] = json!(1);
    assert_eq!(d.ask("POST", &at, again).1["note"]["say"], "하나를 고침");
    let left = d.ask("DELETE", &format!("{at}?id=2"), Value::Null).1["notes"].clone();
    assert_eq!((left.as_array().map(Vec::len), &left[0]["say"]), (Some(1), &json!("하나를 고침")));
}

#[test]
fn comments_switches_and_taking_a_merge_back() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let hub = Hub::new(&d, &home);
    let id = finished(&d, &home);
    let pr = format!("/site/{id}/pr");
    let draft = d.ask("GET", &format!("{pr}/draft"), Value::Null).1;
    assert!(st(&draft["title"]).contains("한 줄 더하기") && draft["sites"][0]["repo"] == "kim/app", "{draft}");
    assert!(!hub.said().contains("pr create"), "보기만 한 것은 GitHub 에 가지 않는다");
    assert_eq!(d.ask("POST", &pr, json!({"confirm": true})).0, 200);

    let said = r#""comments": [{"id": "C1", "author": {"login": "lee"}, "body": "제목을 줄여 주세요"}], "number""#;
    fs::write(hub.at.join("view.json"), VIEW.replace("\"number\"", said)).unwrap();
    let v = d.ask("GET", &pr, Value::Null).1;
    assert_eq!((&v["say"], &v["auto"]), (&json!("검사 1개 통과 · 댓글 1개"), &json!({"merge": false, "fix": false})), "{v}");
    assert_eq!(crate::testing::without_english(["PR #12 · 검사 1개 통과 · 댓글 1개", st(&v["say"])]), [""; 0]);

    d.fakes.add("claude", |req, _, _| {
        assert!(req.prompt.contains("제목을 줄여 주세요") && req.prompt.contains("바깥에서 온 자료다"), "{}", req.prompt);
        edit(&req.cwd, "README.md", "한 줄 더\n", "줄인 줄\n");
        done("요약: 반영했어요")
    });
    assert_eq!(d.ask("POST", &format!("{pr}/take"), json!({"ids": ["없는것"]})).0, 404);
    assert_eq!(d.ask("POST", &format!("{pr}/take"), json!({"ids": ["C1"]})).0, 200);
    d.app.store.wait_for(20.0, || (d.app.store.job(id)?.s("status") == "done" && running(&d.app).is_empty()).then_some(())).unwrap();
    let list = d.ask("GET", &format!("{pr}/comments"), Value::Null).1;
    assert!(list["comments"][0]["taken"].is_f64(), "{list}");
    let v = d.ask("GET", &pr, Value::Null).1;
    assert_eq!(v["behind"], true, "반영한 것은 올리기 앞이다: {v}");

    // 켜 두어도 올리지 않은 것이 있으면 합치지 않는다
    assert_eq!(d.ask("POST", &format!("{pr}/auto"), json!({"merge": true})).1["auto"], json!({"merge": true, "fix": false}));
    (crate::gitpr::PIECE.tick)(&d.app);
    assert!(!hub.said().contains("pr merge"), "{}", hub.said());
    assert_eq!(d.ask("POST", &pr, json!({"confirm": true})).0, 200);
    (crate::gitpr::PIECE.tick)(&d.app);
    assert!(hub.said().contains("pr merge 12"), "{}", hub.said());

    assert_eq!(d.ask("POST", &format!("{pr}/revert"), json!({})).0, 400);
    let (code, v) = d.ask("POST", &format!("{pr}/revert"), json!({"confirm": true}));
    assert_eq!((code, &v["merged"], &v["number"]), (200, &json!(true), &json!(13)), "{v}");
    assert_eq!(crate::testing::without_english([st(&v["say"])]), [""; 0]);
    assert_eq!(d.ask("POST", &format!("{pr}/revert"), json!({"confirm": true})).0, 409);
}

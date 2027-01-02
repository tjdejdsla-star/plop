//! 원본에 들어갔는지를 카드에서 보고 푸는 길: 못 합친 까닭, 둘 다 살려 합치기, 되돌리고 다시 넣기, 버리고 되살리기, 저절로 합치기.
use super::fake::done;
use super::site_tests::{edit, job_in, Home, README};
use super::tests::{open, Desk};
use crate::os::proc;
use crate::{site as place, threads};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) -> bool {
    proc::output(Command::new("git").arg("-C").arg(dir).args(args), None, Duration::from_secs(20)).unwrap().ok()
}

/// 사용자가 같은 줄을 고치고 저장소에 담지 않은 동안 끝난 일. 이어서 시키면 AI 가 둘을 합친다.
fn beside_my_edit(d: &Desk, home: &Home) -> (i64, i64) {
    beside(d, home, || {})
}

/// meanwhile 은 AI 가 둘을 합치는 사이에 일어나는 일.
fn beside(d: &Desk, home: &Home, meanwhile: impl Fn() + Send + Sync + 'static) -> (i64, i64) {
    home.write("README.md", &README.replace("첫 줄", "내가 고치던 줄"));
    let runs = AtomicUsize::new(0);
    d.fakes.add("claude", move |req, _, _| {
        if runs.fetch_add(1, Ordering::SeqCst) == 0 {
            edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
            return done("요약: 고쳤어요");
        }
        let from = req.prompt.split("`git merge ").nth(1).and_then(|t| t.split('`').next()).expect("받아 합칠 것을 알려 준다");
        assert!(!git(&req.cwd, &["merge", from]), "겹친다");
        fs::write(req.cwd.join("README.md"), README.replace("첫 줄", "둘 다 살린 줄")).unwrap();
        assert!(git(&req.cwd, &["add", "-A"]));
        meanwhile();
        done("요약: 둘 다 살렸어요")
    });
    let id = job_in(d, "첫 줄 고치기", &home.0);
    let t = threads::open(&d.app.store, None, "첫 줄 고치기");
    threads::attach(&d.app.store, "job", id, t);
    d.start();
    d.until(id, "done");
    idle(d);
    (id, t)
}

fn idle(d: &Desk) {
    d.app.store.wait_for(10.0, || crate::work::running(&d.app).is_empty().then_some(())).unwrap();
}

fn need(d: &Desk, t: i64) -> Value {
    d.ask("GET", &format!("/threads/{t}"), Value::Null).1["need"].clone()
}

fn press(d: &Desk, call: &Value) -> (u16, Value) {
    d.ask("POST", call["path"].as_str().unwrap(), call["body"].clone())
}

#[test]
fn both_edits_can_be_kept_even_if_mine_was_not_committed() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README), ("note.txt", "메모\n")]);
    home.write("note.txt", "딴 데서 고치던 메모\n");
    let (id, t) = beside_my_edit(&d, &home);
    let n = need(&d, t);
    assert_eq!((&n["kind"], &n["text"], &n["ref"]), (&json!("merge"), &json!("원본에 아직 못 합쳤어요"), &json!(format!("site:{id}"))), "{n}");
    assert_eq!((&n["line"], &n["step"]), (&json!("원본의 README.md에 저장하지 않은 변경 내용이 있어요."), &json!("둘 다 남겨서 합치기")));
    assert_eq!(n["acts"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect::<Vec<_>>(), ["both", "drop"]);
    let (_, inbox) = d.ask("GET", "/inbox", Value::Null);
    assert_eq!((&inbox["count"], &inbox["me_more"]), (&json!(1), &json!([])), "옛 화면의 질문과 겹쳐 세지 않는다: {inbox}");

    let (code, v) = press(&d, &n["acts"][0]["call"]);
    assert_eq!((code, v), (200, json!({"ok": true, "say": "둘 다 남겨서 합치고 있어요"})));
    d.app.store.wait_for(10.0, || home.read("README.md").contains("둘 다 살린 줄").then_some(())).expect("풀고 나면 저절로 합친다");
    idle(&d);
    assert_eq!(home.read("note.txt"), "딴 데서 고치던 메모\n", "걸리지 않은 것은 고치던 그대로다");
    assert_eq!(home.git(&["status", "--porcelain"]), " M note.txt", "걸린 파일은 합친 것에 들어갔다");
    assert_eq!(need(&d, t), Value::Null);
}

#[test]
fn an_edit_made_while_the_ai_was_joining_is_not_taken_away() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let later = README.replace("첫 줄", "그사이 또 고친 줄");
    let (kept, text) = (home.0.join("README.md"), later.clone());
    let (id, t) = beside(&d, &home, move || fs::write(&kept, &text).unwrap());
    assert_eq!(d.ask("POST", &format!("/site/{id}/both"), json!({})).0, 200);
    d.app.store.wait_for(10.0, || (need(&d, t)["kind"] == "merge").then_some(())).expect("다시 묻는다");
    idle(&d);
    assert_eq!(home.read("README.md"), later);
}

#[test]
fn what_went_in_comes_out_and_goes_in_again() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
        done("요약: 고쳤어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    d.start();
    d.until(id, "done");
    idle(&d);
    let seen = || place::landed::row(id, &d.app.store.get(&format!("landed:{id}")), false).unwrap();
    assert_eq!((&seen()["state"], &seen()["text"], &seen()["acts"][0]["id"]), (&json!("in"), &json!("원본에 합쳤어요"), &json!("undo")));
    let (_, v) = press(&d, &seen()["acts"][0]["call"]);
    assert_eq!((&v["ok"], &v["say"], &v["undo"]["path"]), (&json!(true), &json!("원본에서 되돌렸어요"), &json!(format!("/site/{id}/redo"))));
    assert_eq!((home.read("README.md"), &seen()["state"], &seen()["acts"][0]["id"]), (README.into(), &json!("off"), &json!("redo")));
    let (_, v) = press(&d, &v["undo"]);
    assert_eq!((&v["ok"], &v["say"], &v["undo"]["path"]), (&json!(true), &json!("원본에 다시 합쳤어요"), &json!(format!("/site/{id}/undo"))), "{v}");
    assert!(home.read("README.md").contains("AI 가 고친 줄"));
    let (_, v) = press(&d, &v["undo"]);
    assert_eq!((&v["ok"], home.read("README.md")), (&json!(true), README.into()), "몇 번이고 오간다: {v}");
}

#[test]
fn what_was_thrown_away_can_be_brought_back() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let (id, t) = beside_my_edit(&d, &home);
    let (_, v) = d.ask("POST", &format!("/site/{id}/drop"), json!({}));
    assert_eq!((&v["ok"], &v["undo"]), (&json!(true), &json!({"path": format!("/site/{id}/drop"), "body": {"undo": true}})));
    assert_eq!(need(&d, t), Value::Null);
    assert_eq!(press(&d, &v["undo"]).1["ok"], true);
    assert_eq!(need(&d, t)["kind"], "merge");
    // 자리가 치워졌어도 가지에서 다시 펴서 합친다
    home.git(&["checkout", "-q", "--", "README.md"]);
    let (_, v) = d.ask("POST", &format!("/site/{id}/both"), json!({}));
    assert_eq!((&v["say"], &v["undo"]["path"]), (&json!("원본에 합쳤어요"), &json!(format!("/site/{id}/undo"))), "{v}");
    assert!(home.read("README.md").contains("AI 가 고친 줄"));
    assert_eq!(d.ask("POST", &format!("/site/{id}/drop"), json!({"undo": true})).0, 409);
}

#[test]
fn it_goes_in_by_itself_once_nothing_is_in_the_way() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let (id, t) = beside_my_edit(&d, &home);
    place::settle_held(&d.app);
    assert_eq!(need(&d, t)["kind"], "merge", "그대로면 그대로다");
    home.git(&["checkout", "-q", "--", "README.md"]);
    place::settle_held(&d.app);
    assert!(home.read("README.md").contains("AI 가 고친 줄"));
    assert_eq!(need(&d, t), Value::Null);
    assert!(d.app.store.one("SELECT id FROM asks WHERE job_id=? AND status='pending'", [id]).is_none());
}

#[test]
fn a_closed_card_stays_closed() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let (_, t) = beside_my_edit(&d, &home);
    let close = need(&d, t)["close"].clone();
    assert_eq!(press(&d, &close).0, 200);
    assert_eq!((need(&d, t), d.ask("GET", "/inbox", Value::Null).1["count"].clone()), (Value::Null, json!(0)));
    assert_eq!(press(&d, &close["undo"]).0, 200);
    assert_eq!(need(&d, t)["kind"], "merge");
}

#[test]
fn a_change_sent_to_github_waits_there() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let (id, t) = beside_my_edit(&d, &home);
    let pull = |state: &str, checks: &str| {
        place::amend(&d.app, id, &home.0, |s| {
            (s.pr_number, s.pr_repo, s.pr_last) = (Some(7), Some("demo/page".into()), json!({"state": state, "checks": checks}))
        });
    };
    pull("open", "fail");
    assert_eq!(need(&d, t), Value::Null, "합치는 것은 GitHub 에서 정한다. 언제 실패했는지 모르는 옛 기록은 다시 볼 때까지 기다린다");
    let v = d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1;
    let lines = v["items"].as_array().unwrap().last().unwrap()["lines"].clone();
    assert_eq!((lines.as_array().map(Vec::len), &lines[0]["id"], &lines[0]["text"]), (Some(1), &json!("pr"), &json!("PR의 검사가 실패했어요")), "{v}");
    pull("closed", "fail");
    assert_eq!(need(&d, t)["kind"], "merge", "PR 을 닫았으면 다시 여기서 정한다");
}

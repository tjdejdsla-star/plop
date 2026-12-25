//! 끝난 일을 직접 돌려 보는 검토: 통과, 고쳐서 통과, 끝내 안 됨, 하지 않는 일.
use super::fake::{done, hold};
use super::missions;
use super::site_tests::{edit, job_in, Home, README};
use super::tests::{open, Desk};
use super::trial;
use crate::conf;
use crate::engines::{Fail, Outcome, Req, Tools};
use crate::testing::without_english;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

const MADE: &str = "단추를 만들었어요.\n\n요약: 단추를 만들었어요\n바뀐 것: 첫 화면에 단추를 넣음\n근거: 시험 3개 통과";
const POINTS: [&str; 2] = ["단추가 보인다", "두 번 눌러도 하나만 생긴다"];

fn judges(req: &Req) -> bool {
    req.only.is_some()
}

fn code_job(d: &Desk, checks: &[&str]) -> i64 {
    let id = d.add("첫 화면에 단추를 넣어 줘");
    d.app.store.update_job(id, json!({"need": "code"}));
    trial::plan(&d.app.store, id, &json!({"checks": checks}));
    id
}

fn verdict(second: &str, last: &str) -> Outcome {
    done(&format!("확인: 통과 | {} | 화면을 찍어 봤어요\n확인: {second}\n{last}\n요약: 돌려 봤어요", POINTS[0]))
}

fn passes() -> Outcome {
    verdict("통과 | 두 번 눌러도 하나만 생긴다 | 눌러 보니 하나였어요", "판정: 통과\n고칠 것: 없음")
}

fn fails() -> Outcome {
    verdict("안 됨 | 두 번 눌러도 하나만 생긴다 | 눌러 보니 둘이었어요", "판정: 고칠 것 있음\n고칠 것:\n1. 두 번 누르면 둘이 생겨요")
}

#[test]
fn finished_code_work_is_tried_out_by_another_and_the_verdict_stays_with_the_result() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        if !judges(req) {
            assert!(req.prompt.contains("[통과 기준]") && req.prompt.contains("1. 단추가 보인다"), "{}", req.prompt);
            return done(MADE);
        }
        let seat = &req.only.as_ref().unwrap()[0];
        assert!(req.cwd == *seat && seat.is_dir() && req.tools == Tools::All && req.resume.is_none());
        assert!(req.system.contains(&seat.display().to_string()) && !req.system.contains("{box}"));
        assert!(req.prompt.contains("[시작 전 통과 기준]") && req.prompt.contains(MADE) && req.prompt.contains("[일한 폴더]"), "{}", req.prompt);
        passes()
    });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    let text = j.s("result_text");
    assert!(text.contains("검토: Claude 직접 돌려 봄 · 통과 (기준 2개 중 통과 2)"), "{text}");
    assert!(text.contains("검토 확인: 통과 · 두 번 눌러도 하나만 생긴다 (눌러 보니 하나였어요)"), "{text}");
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 직접 돌려 본 검토 통과");
    assert!(d.notes(id).contains("직접 돌려 본 검토(Claude): 통과"));
    assert!(!trial::failed(&d.app.store, id) && j.json("report")["early"].is_null());
    let kinds: Vec<String> = d.app.store.q("SELECT kind FROM runs WHERE job_id=? ORDER BY id", [id]).iter().map(|r| r.s("kind").to_string()).collect();
    assert_eq!(kinds, ["work", "verify"]);
    assert!(j.s("session_id").len() > 3 && !super::trial::place(id).exists());
}

#[test]
fn a_job_paused_while_being_tried_goes_on_from_the_trial() {
    let d = open(json!({}));
    let tried = AtomicUsize::new(0);
    d.fakes.add("claude", move |req, _, stop| match judges(req) {
        false => done(MADE),
        true if tried.fetch_add(1, Ordering::SeqCst) == 0 => hold(stop, 10.0, "요약: 보다 말았어요"),
        true => passes(),
    });
    let id = code_job(&d, &POINTS);
    d.start();
    d.app.store.wait_for(5.0, || (d.fakes.calls().len() == 2).then_some(()));
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/pause"), json!({})).0, 200);
    let j = d.until(id, "queued");
    assert!(j.json("report")["early"] == "again" && j.s("result_text") == MADE, "{}", j.s("report"));
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/resume"), json!({})).0, 200);
    let j = d.until(id, "done");
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 직접 돌려 본 검토 통과");
    assert!(d.notes(id).contains("마지막 확인부터 이어서") && j.json("report")["early"].is_null());
    let kinds: Vec<String> = d.app.store.q("SELECT kind FROM runs WHERE job_id=? ORDER BY id", [id]).iter().map(|r| r.s("kind").to_string()).collect();
    assert_eq!(kinds, ["work", "verify", "verify"]);
}

#[test]
fn what_the_trial_says_is_also_said_in_english() {
    let said = [
        "Claude Opus 5.6 가 결과를 직접 돌려 보며 검토해요(시험·빌드·화면).",
        "직접 돌려 본 검토(Claude)에서 고칠 것을 찾아 고치는 중이에요.",
        "직접 돌려 본 검토(Claude)에서 고칠 것을 찾아 고치는 중이에요 (2번째).",
        "고치던 AI 가 끝까지 가지 못해 고치기 전 결과로 마무리해요.",
        "직접 돌려 보는 검토가 끝까지 가지 못해 건너뛰었어요.",
        "직접 돌려 본 검토(Claude): 통과",
        "직접 돌려 본 검토(Claude): 통과 (기준 2개 중 통과 2)",
        "직접 돌려 본 검토(Claude): 고칠 것이 남았어요 (기준 2개 중 통과 1, 안 됨 1)",
        "직접 돌려 본 검토(Claude): 모두 확인하지는 못했어요 (기준 2개 중 통과 1, 확인 못 함 1)",
        "직접 돌려 본 검토(Claude): 고칠 것이 남았어요 (기준 3개 중 통과 1, 안 됨 1, 확인 못 함 1)",
        "Added a button · 직접 돌려 본 검토 통과",
        "Added a button · 직접 돌려 본 검토를 반영했어요",
        "검토가 기준 밖에서 짚은 것이 있어요 - The colour is pale",
        "확인해 보니 아직 맞지 않는 곳이 있어요.",
        "확인해 보니 아직 맞지 않는 곳이 있어요. 고쳐 봤지만 다 바로잡지 못했어요.",
        "직접 돌려 본 검토에서 안 된 것이 남았어요",
        "검토 중에는 하지 않음",
        "검토 중에는 하지 않음: git push origin main",
    ];
    assert_eq!(without_english(said), Vec::<String>::new());
}

#[test]
fn what_does_not_work_goes_back_once_and_is_tried_again() {
    let d = open(json!({}));
    let tries = AtomicUsize::new(0);
    d.fakes.add("claude", move |req, _, _| {
        if judges(req) {
            return if tries.fetch_add(1, Ordering::SeqCst) == 0 { fails() } else { passes() };
        }
        if req.prompt.contains("[직접 돌려 본 검토에서 나온 것]") {
            assert!(req.resume.is_some() && req.prompt.contains("두 번 누르면 둘이 생겨요"));
            return done("요약: 두 번 눌러도 하나만 생기게 고쳤어요\n바뀐 것: 누르기를 한 번만 받음");
        }
        done(MADE)
    });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(j.s("summary"), "두 번 눌러도 하나만 생기게 고쳤어요 · 직접 돌려 본 검토를 반영했어요");
    assert!(j.s("result_text").contains("고친 뒤 다시 돌려 봄") && !j.s("result_text").contains("못 한 것:"), "{}", j.s("result_text"));
    assert_eq!(d.fakes.calls().len(), 4);
}

#[test]
fn new_faults_are_sent_back_again_up_to_three_times() {
    let d = open(json!({}));
    let tries = AtomicUsize::new(0);
    let faults = ["두 번 누르면 둘이 생겨요", "글자가 겹쳐 읽히지 않아요", "창을 줄이면 사라져요", "소리가 나지 않아요"];
    d.fakes.add("claude", move |req, _, _| match judges(req) {
        true => {
            verdict("안 됨 | 두 번 눌러도 하나만 생긴다 | 안 돼요", &format!("판정: 고칠 것 있음\n고칠 것: {}", faults[tries.fetch_add(1, Ordering::SeqCst)]))
        }
        false => done(MADE),
    });
    let id = code_job(&d, &POINTS);
    d.start();
    d.until(id, "done");
    assert_eq!(d.fakes.calls().len(), 8);
    assert!(d.notes(id).contains("고치는 중이에요 (3번째)."));
}

#[test]
fn what_never_works_is_said_plainly() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| if judges(req) { fails() } else { done(MADE) });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    assert!(trial::failed(&d.app.store, id));
    assert_eq!(j.s("summary"), "단추를 만들었어요");
    assert_eq!(d.fakes.calls().len(), 4, "같은 것을 또 짚으면 더 고치게 하지 않는다");
    let rep = j.json("report");
    assert_eq!(rep["missed"], "확인해 보니 아직 맞지 않는 곳이 있어요. 고쳐 봤지만 다 바로잡지 못했어요.");
    assert_eq!(rep["next"][0]["label"], "마저 고치기");
    // 다시 시키면 앞 판정은 지운다
    conf::save(json!({"verify": {"off": true}})).unwrap();
    d.ask("POST", &format!("/jobs/{id}/followup"), json!({"text": "다시 고쳐 줘"}));
    d.app.store.wait_for(10.0, || (!trial::failed(&d.app.store, id)).then_some(())).unwrap();
}

#[test]
fn a_trial_that_breaks_off_changes_nothing() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| if judges(req) { Outcome::failed(Fail::Other, "") } else { done(MADE) });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    assert_eq!((j.s("summary"), j.s("result_text")), ("단추를 만들었어요", MADE));
    assert!(d.notes(id).contains("검토가 끝까지 가지 못해 건너뛰었어요"));
}

#[test]
fn work_with_nothing_to_try_is_left_alone() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        assert!(!judges(req), "{}", req.prompt);
        done(if req.prompt.contains("살펴봐") { "요약: 살펴봤어요\n바뀐 것: 없음" } else { MADE })
    });
    let looked = d.add("코드를 살펴봐 줘");
    d.app.store.update_job(looked, json!({"need": "code"}));
    let easy = d.add("글자 하나 고쳐 줘");
    d.app.store.update_job(easy, json!({"need": "code", "lvl": "easy"}));
    d.start();
    d.until(looked, "done");
    d.until(easy, "done");
}

#[test]
fn what_did_not_pass_waits_outside_the_original_until_the_user_says_so() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    d.fakes.add("claude", |req, _, _| {
        if judges(req) {
            return fails();
        }
        if req.resume.is_none() {
            edit(&req.cwd, "README.md", "첫 줄", "단추");
        }
        done(MADE)
    });
    let id = job_in(&d, "첫 화면에 단추 넣기", &home.0);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 원본에 합치지 않고 자리에 둠");
    assert_eq!(home.read("README.md"), README);
    assert!(d.notes(id).contains("직접 돌려 본 검토에서 안 된 것이 남았어요"), "{}", d.notes(id));
    assert_eq!(d.ask("POST", &format!("/site/{id}/merge"), json!({})).0, 200);
    d.app.store.wait_for(5.0, || home.read("README.md").contains("단추").then_some(())).unwrap();
}

#[test]
fn a_big_job_is_tried_out_once_by_its_reviewer() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        assert!(!judges(req), "만든 AI 가 아니라 검토하는 AI 가 돌려 본다");
        done(MADE)
    });
    d.fakes.add("codex", |req, _, _| {
        assert!(judges(req) && req.tools == Tools::All && req.cwd.is_dir(), "{}", req.prompt);
        assert!(req.system.starts_with("[plop 직접 돌려 보는 검토]") && req.prompt.contains("2. 두 번 눌러도 하나만 생긴다"));
        passes()
    });
    let id = code_job(&d, &POINTS);
    missions::split(&d.app, id, &[], true);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(j.json("council")["review"]["ok"], true, "{}", j.v("council"));
    assert_eq!(d.fakes.calls().len(), 2);
    let review = d.app.store.children(id).into_iter().find(|k| k.s("kind") == "review").unwrap();
    assert!(!super::trial::place(review.i("id")).exists());
}

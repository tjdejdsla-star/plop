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

#[test]
fn codex_history_keeps_old_jobs_including_reviews_started_after_the_update() {
    use super::turn::history;
    use crate::engines::ThreadHistory::{Default, Named, TemporaryReview};
    let d = open(json!({}));
    let s = &d.app.store;
    let first = d.add("이전 일");
    s.set("codex_history_after", json!(first));
    let old = s.job(first).unwrap();
    assert_eq!(history(&d.app, &old, false), Default);
    assert_eq!(history(&d.app, &old, true), Default);
    let mut j = s.job(d.add(" 진동 확인\n  새 화면 ")).unwrap();
    assert_eq!(history(&d.app, &j, false), Named("플롭 · 진동 확인 새 화면".into()));
    assert_eq!(history(&d.app, &j, true), TemporaryReview);
    j.set("title", "");
    assert_eq!(history(&d.app, &j, false), Default);
    j.set("parent", first);
    assert_eq!(history(&d.app, &j, true), Default);
}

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
            assert_eq!(req.history, crate::engines::ThreadHistory::Named("플롭 · 첫 화면에 단추를 넣어 줘".into()));
            assert!(req.prompt.contains("[통과 기준]") && req.prompt.contains("1. 단추가 보인다"), "{}", req.prompt);
            return done(MADE);
        }
        let seat = &req.only.as_ref().unwrap()[0];
        assert_eq!(req.history, crate::engines::ThreadHistory::TemporaryReview);
        assert!(req.cwd == *seat && seat.is_dir() && req.tools == Tools::All && req.resume.is_none());
        assert!(req.system.contains(&seat.display().to_string()) && !req.system.contains("{box}"));
        assert!(req.prompt.contains("[시작 전 통과 기준]") && req.prompt.contains(MADE) && req.prompt.contains("[일한 폴더]"), "{}", req.prompt);
        passes()
    });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    let text = j.s("result_text");
    assert!(text.contains("검토: Claude 실행 검토 · 통과 (기준 2개 중 통과 2)"), "{text}");
    assert!(text.contains("검토 확인: 통과 · 두 번 눌러도 하나만 생긴다 (눌러 보니 하나였어요)"), "{text}");
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 실행 검토 통과");
    assert!(d.notes(id).contains("실행 검토(Claude): 통과"));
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
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 실행 검토 통과");
    assert!(d.notes(id).contains("마지막 확인부터 이어서") && j.json("report")["early"].is_null());
    let kinds: Vec<String> = d.app.store.q("SELECT kind FROM runs WHERE job_id=? ORDER BY id", [id]).iter().map(|r| r.s("kind").to_string()).collect();
    assert_eq!(kinds, ["work", "verify", "verify"]);
}

#[test]
fn what_the_trial_says_is_also_said_in_english() {
    let said = [
        "Claude Opus 5.6 가 결과를 실행해 보며 검토해요(테스트·빌드·화면).",
        "직접 돌려 본 검토(Claude)에서 고칠 것을 찾아 고치는 중이에요.",
        "실행 검토(Claude)에서 고칠 점을 찾아 수정하고 있어요 (2번째).",
        "고치던 AI 가 끝까지 가지 못해 고치기 전 결과로 마무리해요.",
        "실행 검토를 끝내지 못해 건너뛰었어요.",
        "실행 검토(Claude): 통과",
        "실행 검토(Claude): 통과 (기준 2개 중 통과 2)",
        "실행 검토(Claude): 고칠 것이 남았어요 (기준 2개 중 통과 1, 안 됨 1)",
        "실행 검토(Claude): 모두 확인하지는 못했어요 (기준 2개 중 통과 1, 확인 못 함 1)",
        "실행 검토(Claude): 고칠 것이 남았어요 (기준 3개 중 통과 1, 안 됨 1, 확인 못 함 1)",
        "Added a button · 실행 검토 통과",
        "Added a button · 실행 검토 결과를 반영했어요",
        "검토에서 기준에 없는 문제도 찾았어요 - The colour is pale",
        "확인해 보니 아직 맞지 않는 곳이 있어요.",
        "확인해 보니 아직 맞지 않는 곳이 있어요. 고쳐 봤지만 다 바로잡지 못했어요.",
        "실행 검토를 통과하지 못한 항목이 있어요",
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
    assert_eq!(j.s("summary"), "두 번 눌러도 하나만 생기게 고쳤어요 · 실행 검토 결과를 반영했어요");
    assert!(j.s("result_text").contains("수정 후 다시 확인") && !j.s("result_text").contains("못 한 것:"), "{}", j.s("result_text"));
    assert_eq!(d.fakes.calls().len(), 4);
}

#[test]
fn the_second_look_is_told_what_the_first_one_saw_and_the_rest_is_left_to_the_user() {
    let d = open(json!({}));
    let tries = AtomicUsize::new(0);
    d.fakes.add("claude", move |req, _, _| {
        if !judges(req) {
            return done(MADE);
        }
        let first = tries.fetch_add(1, Ordering::SeqCst) == 0;
        assert!(req.prompt.contains("[시간] 지금은 ") && req.prompt.contains("[고친 뒤 다시 확인]") != first, "{}", req.prompt);
        if first {
            return fails();
        }
        assert!(req.prompt.contains("검토 확인: 통과 · 단추가 보인다 (화면을 찍어 봤어요)"), "{}", req.prompt);
        assert!(req.prompt.contains("검토 확인: 안 됨 · 두 번 눌러도 하나만 생긴다"), "{}", req.prompt);
        verdict("안 됨 | 두 번 눌러도 하나만 생긴다 | 글자가 겹쳐요", "판정: 고칠 것 있음\n고칠 것: 글자가 겹쳐 읽히지 않아요")
    });
    let id = code_job(&d, &POINTS);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(d.fakes.calls().len(), 4, "새로 짚은 것이 있어도 한 번만 고치게 한다");
    assert!(trial::failed(&d.app.store, id) && j.json("report")["next"][0]["label"] == "마저 고치기");
}

#[test]
fn new_faults_are_sent_back_again_up_to_three_times() {
    let d = open(json!({"verify": {"rounds": 3}}));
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
    assert!(d.notes(id).contains("수정하고 있어요 (3번째)."));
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
    assert!(d.notes(id).contains("검토를 끝내지 못해 건너뛰었어요"));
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
    assert_eq!(j.s("summary"), "단추를 만들었어요 · 원본에 합치지 않고 보관함");
    assert_eq!(home.read("README.md"), README);
    assert!(d.notes(id).contains("실행 검토를 통과하지 못한 항목이 있어요"), "{}", d.notes(id));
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

#[test]
fn a_device_that_is_not_connected_is_not_a_repair_loop() {
    let d = open(json!({}));
    const TASK: &str = "아이폰에서 직접 눌러 소리와 진동을 확인할 수 있어요";
    d.fakes.add("claude", |req,_,_| {
        if judges(req) {
            return done(&format!("확인: 안 됨 | {TASK} | 실제 아이폰에 설치하지 못했어요\n판정: 고칠 것 있음\n고칠 것: 아이폰에서 한 번 더 설치한 뒤 확인해 주세요"));
        }
        done("요약: 앱을 만들었어요.\n바뀐 것: 재생 동작을 고쳤어요.\n못 한 것: 아이폰이 연결되지 않아 설치하지 못했어요.\n다음: 아이폰에 설치하기 | 연결된 아이폰에 설치해 주세요.")
    });
    let id = code_job(&d, &[TASK]);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(d.fakes.calls().len(), 2, "한 번 검토한 후 연결을 기다림");
    let text = j.s("result_text");
    assert!(trial::failed(&d.app.store, id), "확인 못 한 기기를 통과시키지 않음");
    assert!(text.contains("아이폰에 설치하기") && text.contains("연결되지 않아"));
    assert_eq!(text.matches("못 한 것:").count(), 1);
    assert!(!text.contains("마저 고치기") && !text.contains("검토 통과"));
}

#[test]
fn an_unregistered_app_and_a_real_fault_are_separated() {
    let d = open(json!({}));
    let tries = AtomicUsize::new(0);
    d.fakes.add("claude", move |req,_,_| {
        if judges(req) {
            let fault=if tries.fetch_add(1,Ordering::SeqCst)==0 { "안 됨 | 단추 동작 | 눌러도 소리가 나지 않아요" } else { "통과 | 단추 동작 | 소리가 났어요" };
            return done(&format!("확인: 안 됨 | TestFlight 설치 | App record with bundle identifier 'com.example.app' not found on App Store Connect.\n확인: {fault}\n판정: 고칠 것 있음\n고칠 것: 앱 업로드를 다시 시도해 주세요."));
        }
        if req.resume.is_some() {
            assert!(req.prompt.contains("소리가 나지 않아요") && !req.prompt.contains("업로드를 다시 시도해 주세요"));
        }
        done("요약: 앱을 만들었어요.\n바뀐 것: 단추를 넣었어요.\n못 한 것: App Store Connect에 앱 등록이 필요해요.")
    });
    let id = code_job(&d, &["TestFlight 설치", "단추 동작"]);
    d.start();
    let j = d.until(id, "done");
    assert!(trial::failed(&d.app.store, id));
    assert_eq!(d.fakes.calls().len(), 4);
    assert!(!j.s("result_text").contains("마저 고치기"));
}

#[test]
fn alternating_faults_stop_when_a_previous_fix_did_not_work() {
    let d = open(json!({"verify": {"rounds": 3}}));
    let tries = AtomicUsize::new(0);
    d.fakes.add("claude", move |req, _, _| {
        if judges(req) {
            if tries.fetch_add(1, Ordering::SeqCst) % 2 == 0 {
                fails()
            } else {
                verdict("안 됨 | 두 번 눌러도 하나만 생긴다 | 글자 오류", "판정: 고칠 것 있음\n고칠 것: 제목 길이가 지나쳐요")
            }
        } else {
            done(MADE)
        }
    });
    let id = code_job(&d, &POINTS);
    d.start();
    d.until(id, "done");
    assert!(trial::failed(&d.app.store, id));
    assert_eq!(d.fakes.calls().len(), 6);
}

#[test]
fn restart_checks_a_blocked_followup_instead_of_reissuing_the_request() {
    const TASK: &str = "아이폰에서 시안을 직접 눌러 소리와 진동을 확인할 수 있어요";
    const WAIT: &str =
        "별도 앱을 만들었어요.\n요약: 별도 앱을 만들었어요\n바뀐 것: 앱 완성\n못 한 것: 아이폰이 연결되지 않아 설치와 실제 진동 확인을 마치지 못했어요.";
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        if judges(req) {
            return done(&format!("확인: 안 됨 | {TASK} | 기기 연결 대기\n판정: 고칠 것 있음\n고칠 것: 기기 설치를 다시 시도해요"));
        }
        done(WAIT)
    });
    let id = code_job(&d, &[TASK]);
    let s = &d.app.store;
    s.update_job(
        id,
        json!({"status":"running", "step":3, "session_id":"s-1","engine":"claude",
        "followup":"별도 앱을 만들어 줘","report":{"early":"fix"},"result_text":WAIT}),
    );
    s.recover();
    let mut old = s.job(id).unwrap();
    assert_eq!(old.s("followup"), "별도 앱을 만들어 줘");
    old.set("followup", "이제 연결했어요. 다시 확인해 줘");
    assert!(super::early::kept(&old).is_none(), "새 지시를 건너뛰면 안 된다");
    d.start();
    let j = d.until(id, "done");
    assert!(j.s("result_text").contains("아이폰이 연결되지 않아"));
    assert!(!j.s("result_text").contains("마저 고치기"));
    let calls = d.fakes.calls();
    assert_eq!(calls.len(), 1, "재시작으로 작업을 다시 맡기지 않는다");
    assert!(d.notes(id).contains("마지막 확인부터 이어서"));
}

#[test]
fn restart_during_an_actual_fix_still_resumes_the_work() {
    let d = open(json!({}));
    let id = code_job(&d, &["아이폰 앱"]);
    let s = &d.app.store;
    s.update_job(
        id,
        json!({"status":"running","step":3,"session_id":"s-1","engine":"claude",
        "followup":"단추를 만들어 줘","report":{"early":"fix"},"result_text":"요약: 앱을 만들었어요.\n못 한 것: 단추가 겹쳐요."}),
    );
    s.recover();
    assert!(super::early::kept(&s.job(id).unwrap()).is_none());
}

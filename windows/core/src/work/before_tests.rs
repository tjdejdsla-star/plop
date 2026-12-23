//! 시작 전 물음을 세우고, 답이 없을 때 정리하는 것을 본다.
use super::before::{self, ask};
use super::fake::done;
use super::missions;
use super::tests::{open, Desk};
use crate::permissions::START;
use crate::store::{NewJob, Row};
use crate::testing::without_english;
use crate::util::*;
use serde_json::{json, Value};

const TEXT: &str = "모임 사진을 모아 보는 앱 만들어 줘";

/// 받은 글에서 나온 일 하나(나누기가 끝나기 앞).
fn planning(d: &Desk, text: &str, src: &str) -> i64 {
    let s = &d.app.store;
    let entry = s.add_entry(text, src, None);
    let id = s.add_job(NewJob { entry: Some(entry), raw: text.into(), title: "사진 앱 만들기".into(), status: "planning".into(), ..NewJob::default() });
    s.update_job_quiet(id, json!({"size": "heavy", "need": "code"}));
    id
}

fn plan(side: Value) -> Value {
    json!({
        "make": true, "side": side, "side_why": "켜 둔 프로젝트 어디에도 닿지 않아요", "checks": ["사진을 누르면 크게 보인다"],
        "brief": {"goal": "모임 사진을 날짜별로 보는 앱이 생겨요", "better": "", "scope": "새 폴더 하나만 생겨요", "undo": "폴더를 지우면 돼요"},
    })
}

fn card(d: &Desk, job: i64) -> Option<Row> {
    d.app.store.one("SELECT * FROM asks WHERE job_id=? AND kind=?", (job, START))
}

fn shown(d: &Desk, job: i64) -> Value {
    crate::turn::card::of(&d.app.store, &card(d, job).unwrap())
}

#[test]
fn something_big_and_new_is_shown_in_a_few_lines_before_it_starts() {
    let d = open(json!({}));
    let job = planning(&d, TEXT, "hub");
    ask(&d.app, job, &plan(json!(false)), &[], false);
    let c = shown(&d, job);
    assert_eq!((&c["text"], &c["line"]), (&json!("이대로 시작할까요?"), &json!("모임 사진을 날짜별로 보는 앱이 생겨요")));
    let detail = st(&c["detail"]);
    assert_eq!(
        detail.lines().collect::<Vec<_>>(),
        [
            "바뀌는 곳: 새 폴더 하나만 생겨요",
            "끝의 기준: 사진을 누르면 크게 보인다",
            "걸릴 시간: 7~25분",
            "되돌리기: 폴더를 지우면 돼요",
            "답이 없으면: 그대로 시작해요."
        ]
    );
    assert_eq!((&c["acts"][0]["label"], &c["acts"][1]["label"]), (&json!("시작"), &json!("담아 두기")));
    assert!(num(&c["until"]) > now() + 3000.0, "한 시간 기다린다: {c}");
    ask(&d.app, job, &plan(json!(false)), &[], false);
    assert_eq!(d.app.store.n("SELECT COUNT(*) FROM asks", []), 1, "한 일에 한 번만 묻는다");
    let says = ["이대로 시작할까요?", "만들 것", "더 나은 길", "바뀌는 곳", "끝의 기준", "나눔", "걸릴 시간", "되돌리기", "답이 없으면", "시작", "담아 두기"];
    let after = ["그대로 시작해요.", "시작하지 않고 메모에 담아 둬요.", "답이 없어 시작하지 않았어요. 메모에 담았어요. 표", "걸릴 시간: 7~25분"];
    assert_eq!(without_english(says.into_iter().chain(after)), [""; 0]);
}

#[test]
fn what_is_split_says_who_does_what_and_waits_as_one() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    crate::memo::tables(&d.app.store);
    let job = planning(&d, TEXT, "phone");
    let list = missions::read(&json!([
        {"title": "자료 모으기", "body": "모은다", "need": "research"}, {"title": "만들기", "body": "만든다", "need": "code", "after": [1]}]));
    ask(&d.app, job, &plan(json!(false)), &list, false);
    missions::split(&d.app, job, &list, false);
    d.app.store.update_job(job, json!({"status": "running", "step": 2}));
    assert!(st(&shown(&d, job)["detail"]).contains("나눔: 자료 모으기 → 만들기"));
    d.start();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(d.fakes.calls().is_empty(), "답하기 앞에는 미션도 나서지 않는다");
    let id = card(&d, job).unwrap().i("id");
    assert_eq!(d.ask("POST", &format!("/ask/{id}"), json!({"allow": false})).0, 200);
    let left: Vec<String> = d.app.store.children(job).iter().map(|k| k.s("status").to_string()).collect();
    assert_eq!((d.status(job).as_str(), left), ("canceled", vec!["canceled".to_string(); 2]));
    assert_eq!(d.app.store.n("SELECT COUNT(*) FROM memos", []), 1);
}

#[test]
fn small_or_chosen_or_unattended_jobs_just_start() {
    let d = open(json!({}));
    let s = &d.app.store;
    let asked = |id: i64, it: &Value| {
        ask(&d.app, id, it, &[], false);
        card(&d, id).is_some()
    };
    let near = plan(json!(false));
    assert!(!asked(planning(&d, TEXT, "schedule"), &near), "예약으로 도는 일은 멈춰 서지 않는다");
    assert!(!asked(planning(&d, "사진 앱 바로 만들어 줘", "hub"), &near));
    let small = planning(&d, TEXT, "hub");
    s.update_job_quiet(small, json!({"size": "light"}));
    assert!(!asked(small, &near));
    let picked = planning(&d, TEXT, "hub");
    before::chosen(s, picked);
    assert!(!asked(picked, &near), "메모와 제안에서 지금 하기로 고른 일");
    assert!(!asked(planning(&d, TEXT, "hub"), &json!({"make": false})));
    crate::conf::save(json!({"brief": {"on": false}})).unwrap();
    assert!(!asked(planning(&d, TEXT, "hub"), &near));
}

#[test]
fn without_an_answer_work_goes_on_and_a_side_idea_goes_to_a_memo() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 만들었어요"));
    let s = &d.app.store;
    crate::memo::tables(s);
    let (near, far) = (planning(&d, TEXT, "hub"), planning(&d, "우주선 게임도 만들어 줘", "hub"));
    ask(&d.app, near, &plan(Value::Null), &[], false);
    ask(&d.app, far, &plan(json!(true)), &[], false);
    assert_eq!(shown(&d, far)["acts"][0]["label"], "담아 두기", "곁가지면 담아 두기가 으뜸이다");
    s.x("UPDATE jobs SET status='queued'", []);
    s.x("UPDATE asks SET expires=?", [now() - 1.0]);
    d.start();
    d.until(near, "done");
    d.until(far, "canceled");
    assert_eq!(s.n("SELECT COUNT(*) FROM memos", []), 1);
    let told = s.one("SELECT text FROM talk ORDER BY id DESC LIMIT 1", []).unwrap();
    assert_eq!(told.s("text"), "답이 없어 시작하지 않았어요. 메모에 담았어요. 우주선 게임도 만들어 줘");
    // 담아 둔 뒤에 다시 하기를 누르면 이번에는 돈다
    assert_eq!(d.ask("POST", &format!("/jobs/{far}/retry"), Value::Null).0, 200);
    d.until(far, "done");
}

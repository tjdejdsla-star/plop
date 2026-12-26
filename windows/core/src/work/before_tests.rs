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

fn plan() -> Value {
    json!({
        "make": true, "checks": ["사진을 누르면 크게 보인다"],
        "brief": {"goal": "모임 사진을 날짜별로 보는 앱이 생겨요", "better": "", "scope": "첫 화면과 사진 크게 보기"},
    })
}

fn card(d: &Desk, job: i64) -> Option<Row> {
    d.app.store.one("SELECT * FROM asks WHERE job_id=? AND kind=?", (job, START))
}

fn shown(d: &Desk, job: i64) -> Value {
    crate::turn::card::of(&d.app.store, &card(d, job).unwrap())
}

#[test]
fn something_big_and_new_is_asked_in_one_question_before_it_starts() {
    let d = open(json!({}));
    let job = planning(&d, TEXT, "hub");
    ask(&d.app, job, &plan(), &[], false);
    let c = shown(&d, job);
    assert_eq!((&c["text"], &c["line"]), (&json!("사진 앱을 만들까요?"), &json!("모임 사진을 날짜별로 보는 앱이 생겨요. 7~25분 걸려요.")));
    assert_eq!((&c["detail"], &c["detail_label"]), (&json!("만들 것: 첫 화면과 사진 크게 보기"), &json!("자세히")));
    assert_eq!((&c["acts"][0]["label"], &c["acts"][1]["label"], &c["acts"][2]), (&json!("만들기"), &json!("나중에"), &Value::Null));
    assert!(c["write"].is_null(), "바꿀 점은 스레드의 쓰는 칸에 적는다: {c}");
    assert!(num(&c["until"]) > now() + 3000.0, "한 시간 기다린다: {c}");
    ask(&d.app, job, &plan(), &[], false);
    assert_eq!(d.app.store.n("SELECT COUNT(*) FROM asks", []), 1, "한 일에 한 번만 묻는다");
    let says = ["photos를 만들까요?", "끝나면 생기는 것", "더 좋은 방법", "만들 것", "걸리는 시간", "만들기", "나중에", "자세히", "7~25분 걸려요."];
    assert_eq!(without_english(says.into_iter().chain(["나중에 하기로 하고 메모에 담아 뒀어요."])), [""; 0]);
}

#[test]
fn the_question_names_the_work_in_everyday_words() {
    let said = |t: &str| before::asking(t);
    assert_eq!(said("출석 앱 만들기"), ("출석 앱을 만들까요?".into(), "만들기".into()));
    assert_eq!(said("출석 앱 만들어 줘."), ("출석 앱을 만들까요?".into(), "만들기".into()));
    assert_eq!(said("첫 화면에 시계 넣기"), ("첫 화면에 시계를 넣을까요?".into(), "넣기".into()));
    assert_eq!(said("사진을 표로 바꾸기"), ("사진을 표로 바꿀까요?".into(), "바꾸기".into()));
    assert_eq!(said("모임 사진 앱"), ("모임 사진 앱, 시작할까요?".into(), "시작하기".into()));
    let (line, more) = before::words(&json!({"brief": [{"k": "끝나면 생기는 것", "v": "앱이 생겨요."}, {"k": "더 좋은 방법", "v": "달력에 넣어도 돼요."}]}));
    assert_eq!((line.as_str(), more.as_str()), ("앱이 생겨요.\n더 좋은 방법: 달력에 넣어도 돼요.", ""));
}

#[test]
fn words_said_while_it_asks_start_it_with_the_change() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 만들었어요"));
    let s = &d.app.store;
    let job = planning(&d, TEXT, "hub");
    crate::threads::attach(s, "job", job, crate::threads::open(s, None, "사진 앱"));
    ask(&d.app, job, &plan(), &[], false);
    s.x("UPDATE asks SET created=created-60", []);
    super::amend(&d.app, job, "제목은 앨범으로 해 줘", &super::Once::default()).unwrap();
    let a = card(&d, job).unwrap();
    assert_eq!((a.s("status"), a.s("note")), ("allowed", before::TOLD));
    assert!(s.job(job).unwrap().s("body").contains("제목은 앨범으로"));
    let (_, page) = d.ask("GET", &format!("/threads/{}", crate::threads::of(s, "job", job).unwrap()), Value::Null);
    assert!(page["items"].as_array().unwrap().iter().all(|it| it["kind"] != "answer"), "누르지 않은 단추는 대화에 남지 않는다: {page}");
}

#[test]
fn what_is_split_says_who_does_what_and_waits_as_one() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    crate::memo::tables(&d.app.store);
    let job = planning(&d, TEXT, "phone");
    let list = missions::read(&json!([
        {"title": "자료 모으기", "body": "모은다", "need": "research"}, {"title": "만들기", "body": "만든다", "need": "code", "after": [1]}]));
    ask(&d.app, job, &plan(), &list, false);
    missions::split(&d.app, job, &list, false);
    d.app.store.update_job(job, json!({"status": "running", "step": 2}));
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
    let new = plan();
    assert!(!asked(planning(&d, TEXT, "schedule"), &new), "예약으로 도는 일은 멈춰 서지 않는다");
    assert!(!asked(planning(&d, "사진 앱 바로 만들어 줘", "hub"), &new));
    let small = planning(&d, TEXT, "hub");
    s.update_job_quiet(small, json!({"size": "light"}));
    assert!(!asked(small, &new));
    crate::conf::save(json!({"brief": {"short_min": 5}})).unwrap();
    let picture = |better: &str| {
        let id = planning(&d, "모임 포스터 그려 줘", "hub");
        s.update_job_quiet(id, json!({"size": "normal", "need": "write"}));
        let mut it = plan();
        it["brief"]["better"] = json!(better);
        asked(id, &it)
    };
    assert!(!picture("따로 보이지 않아요."), "그림 한 장, 글 한 편은 바로 시작한다");
    assert!(picture("지난달 포스터에서 날짜만 바꾸면 돼요."), "더 좋은 방법이 있으면 묻는다");
    let picked = planning(&d, TEXT, "hub");
    before::chosen(s, picked);
    assert!(!asked(picked, &new), "메모와 제안에서 지금 하기로 고른 일");
    assert!(!asked(planning(&d, TEXT, "hub"), &json!({"make": false})));
    crate::conf::save(json!({"brief": {"on": false}})).unwrap();
    assert!(!asked(planning(&d, TEXT, "hub"), &new));
}

#[test]
fn without_an_answer_it_starts_and_put_aside_it_goes_to_a_memo() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 만들었어요"));
    let s = &d.app.store;
    crate::memo::tables(s);
    let (left, aside) = (planning(&d, TEXT, "hub"), planning(&d, "우주선 게임도 만들어 줘", "hub"));
    ask(&d.app, left, &plan(), &[], false);
    ask(&d.app, aside, &plan(), &[], false);
    s.x("UPDATE jobs SET status='queued'", []);
    s.x("UPDATE asks SET expires=? WHERE job_id=?", (now() - 1.0, left));
    let id = card(&d, aside).unwrap().i("id");
    assert_eq!(d.ask("POST", &format!("/ask/{id}"), json!({"allow": false})).0, 200);
    d.start();
    d.until(left, "done");
    d.until(aside, "canceled");
    assert_eq!(s.n("SELECT COUNT(*) FROM memos", []), 1);
    assert!(d.notes(aside).contains("나중에 하기로 하고"), "{:?}", d.notes(aside));
    // 담아 둔 뒤에 다시 하기를 누르면 이번에는 돈다
    assert_eq!(d.ask("POST", &format!("/jobs/{aside}/retry"), Value::Null).0, 200);
    d.until(aside, "done");
}

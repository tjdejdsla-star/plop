//! 대화 속의 결과 카드(cards=3)와 결과 화면의 카드: 내 말 하나에 카드 하나, 확인 중, 실패, 건너뛴 일, 옛 모양.
use super::fake::done;
use super::missions;
use super::tests::{open, Desk};
use crate::app::A;
use crate::engines::{Fail, Outcome};
use crate::http::{self, Peer, Reply, Rq};
use crate::permissions::{judge, Call, Verdict};
use crate::testing::without_english;
use crate::threads;
use crate::util::now;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// 스레드에 든 일 하나.
fn asked(d: &Desk, text: &str) -> (i64, i64) {
    let id = d.add(text);
    let t = threads::open(&d.app.store, None, text);
    threads::attach(&d.app.store, "job", id, t);
    (id, t)
}

fn thread(d: &Desk, t: i64) -> Value {
    d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1
}

fn items(d: &Desk, t: i64) -> Vec<Value> {
    thread(d, t)["items"].as_array().cloned().unwrap()
}

fn kinds(items: &[Value]) -> Vec<&str> {
    items.iter().map(|i| i["kind"].as_str().unwrap()).collect()
}

fn card(d: &Desk, id: i64, how: &str) -> Value {
    d.ask("GET", &format!("/jobs/{id}{how}"), Value::Null).1["job"]["card"].clone()
}

fn idle(d: &Desk) {
    d.app.store.wait_for(10.0, || crate::work::running(&d.app).is_empty().then_some(())).unwrap();
}

fn page(app: &A, path: &str) -> (u16, String) {
    match http::handle(app, Rq::new("GET", path, Default::default(), Default::default(), Peer::Phone("시험".into()))) {
        Reply::Bytes(b) => (200, String::from_utf8_lossy(&b.body).into_owned()),
        Reply::Code(code, v) => (code, v.to_string()),
        _ => panic!("한 장이어야 한다"),
    }
}

#[test]
fn each_thing_i_said_ends_in_one_card() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        let name = if req.prompt.contains("글씨를 키워") { "크게.md" } else { "여행.md" };
        std::fs::write(req.cwd.join(name), "# 여행 일정\n\n첫날은 시장과 바다를 봐요.\n\n둘째 날은 섬에 가요.\n").unwrap();
        done(&format!("일정을 정리했어요.\n\n요약: 이틀 일정을 짰어요 · 원본에 합침\n핵심: 어디에 | 첫날은 시장, 둘째 날은 섬이에요.\n핵심: 어디에 | 밥은 숙소 가까이에서 먹어요.\n파일: {}", req.cwd.join(name).display()))
    });
    let (id, t) = asked(&d, "여행 일정 짜 줘");
    d.start();
    d.until(id, "done");
    let one = items(&d, t);
    assert_eq!(kinds(&one), ["talk", "result"], "{one:?}");
    assert_eq!((&one[0]["text"], &one[0]["from_job"]), (&json!("여행 일정 짜 줘"), &json!(id)));
    let r = &one[1];
    assert_eq!((&r["head"], &r["latest"], &r["round"]), (&json!("이틀 일정을 짰어요"), &json!(true), &json!(1)));
    assert!(r["foot"].as_str().unwrap().ends_with("Claude"), "{r}");
    assert_eq!(r["files"][0]["name"], "여행.md");
    let told = json!([{"name": "어디에", "text": "첫날은 시장, 둘째 날은 섬이에요."}, {"name": "", "text": "밥은 숙소 가까이에서 먹어요."}]);
    assert_eq!(r["points"], told, "같은 이름은 첫 줄에만");
    assert!(r["next"].as_array().is_none_or(|n| n.len() <= 3 && n.iter().all(|b| b["do"] != "open" && b["do"] != "write")), "{r}");

    assert_eq!(d.ask("POST", &format!("/jobs/{id}/followup"), json!({"text": "글씨를 키워 줘"})).0, 200);
    d.app.store.wait_for(10.0, || (d.fakes.calls().len() == 2).then_some(())).unwrap();
    d.until(id, "done");
    let two = items(&d, t);
    assert_eq!(kinds(&two), ["talk", "result", "talk", "result"], "{two:?}");
    assert_eq!((&two[2]["text"], &two[1]["latest"], &two[3]["latest"]), (&json!("글씨를 키워 줘"), &json!(false), &json!(true)));
    assert_eq!(two[1]["points"], told);
    assert!(two[1]["next"].is_null() && two[1]["more"].is_null() && two[1]["process"].is_null(), "지난 결과에는 단추가 없다");

    let old = d.ask("GET", &format!("/threads/{t}?steps=3&cards=2"), Value::Null).1;
    assert!(old["cards"].is_null() && kinds(old["items"].as_array().unwrap()).contains(&"job"), "옛 앱이 읽는 모양은 그대로다");
    let screen = card(&d, id, "?cards=3");
    assert_eq!((&screen["head"], &screen["foot"], &screen["next"]), (&two[3]["head"], &two[3]["foot"], &two[3]["next"]));
    let (code, body) = page(&d.app, &format!("/done/{id}/log"));
    assert!(code == 200 && body.contains("일정을 정리했어요"), "{body}");
}

#[test]
fn the_result_is_shown_while_another_ai_checks_it() {
    let d = open(json!({}));
    let go = Arc::new(AtomicBool::new(false));
    let wait = go.clone();
    d.fakes.add("claude", |_, _, _| done("요약: 날짜를 표로 모았어요"));
    d.fakes.add("codex", move |_, _, _| {
        for _ in 0..500 {
            if wait.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        done("판정: 통과\n요약: 맞아요")
    });
    let (id, t) = asked(&d, "날짜 모으기");
    missions::split(&d.app, id, &[], true);
    d.start();
    d.app.store.wait_for(10.0, || (d.fakes.calls().len() == 2).then_some(())).unwrap();
    let v = d.app.store.wait_for(5.0, || Some(thread(&d, t)).filter(|v| v["early"].is_object())).expect("먼저 나온 결과");
    assert_eq!((&v["phase"], &v["early"]["state"], &v["early"]["result"]), (&json!("run"), &json!("check"), &json!("날짜를 표로 모았어요")));
    assert_eq!(v["sub"], "다 했어요. 마지막으로 확인하고 있어요.");
    let list = v["items"].as_array().unwrap();
    assert_eq!(kinds(list), ["talk", "result"], "{list:?}");
    let r = &list[1];
    assert_eq!((&r["checking"], &r["head"], &r["foot"]), (&json!("마지막 확인 중이에요"), &json!("날짜를 표로 모았어요"), &json!("Claude")));
    assert!(r["lines"].is_null() && r["next"].is_null(), "아직 누를 것이 없다");
    assert_eq!(card(&d, id, "?cards=3")["checking"], "마지막 확인 중이에요");

    go.store(true, Ordering::SeqCst);
    d.until(id, "done");
    idle(&d);
    let list = items(&d, t);
    assert_eq!(kinds(&list), ["talk", "result"]);
    assert!(list[1]["checking"].is_null() && d.app.store.job(id).unwrap().json("report")["early"].is_null());
    assert_eq!(list[1]["head"], "날짜를 표로 모았어요");
}

#[test]
fn a_job_that_stopped_says_why_once() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| Outcome { text: "파일이 없어요".into(), ..Outcome::failed(Fail::Other, "exit 1") });
    let (id, t) = asked(&d, "보고서");
    d.start();
    d.until(id, "failed");
    let v = thread(&d, t);
    assert_eq!(v["need"]["ref"], format!("job:{id}"));
    assert_eq!(kinds(v["items"].as_array().unwrap()), ["talk"], "까닭과 단추는 내 차례 카드에 있다");
    assert_eq!(d.ask("POST", &format!("/threads/{t}/need/close"), json!({"ref": format!("job:{id}")})).0, 200);
    let list = items(&d, t);
    assert_eq!((kinds(&list), &list[1]["failed"]), (vec!["talk", "result"], &json!(true)), "{list:?}");
    assert!(list[1]["head"].as_str().is_some_and(|h| h.contains("파일이 없어요")), "{list:?}");
    assert_eq!(list[1]["next"][0]["do"], "retry", "{list:?}");
    let screen = card(&d, id, "?cards=3");
    assert_eq!((&screen["failed"], &screen["head"]), (&json!(true), &list[1]["head"]));
}

#[test]
fn what_was_skipped_is_a_line_under_the_result() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 다 썼어요"));
    let (id, t) = asked(&d, "새판 올리기");
    d.start();
    d.until(id, "done");
    let s = &d.app.store;
    let input = json!({"command": "gh pr create --title 새판"});
    let Verdict::Ask(a) = judge(&d.app, &Call { job: Some(id), tool: "Bash", input: &input, id: "" }) else { panic!("물어야 한다") };
    s.x("UPDATE asks SET status='expired', expires=?, decided=? WHERE id=?", (now() - 5.0, now() - 4.0, a));
    let v = thread(&d, t);
    assert_eq!(v["need"]["ref"], format!("ask:{a}"));
    let r = |v: &Value| v["items"].as_array().unwrap().last().cloned().unwrap();
    assert!(r(&v)["lines"].is_null(), "같은 것을 내 차례 카드가 말한다: {v}");
    assert_eq!(d.ask("POST", &format!("/threads/{t}/need/close"), json!({"ref": format!("ask:{a}")})).0, 200);
    let line = r(&thread(&d, t))["lines"][0].clone();
    assert_eq!((&line["id"], &line["acts"][0]["call"]["path"]), (&json!("skipped"), &json!(format!("/ask/{a}/again"))), "{line}");
    assert_eq!(card(&d, id, "")["lines"][0], line, "옛 앱의 결과 화면에도 있다");
}

#[test]
fn a_job_stopped_without_a_result_leaves_the_thread() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("가게 이름 셋을 골랐어요.\n\n요약: 이름 셋을 골랐어요"));
    let (id, t) = asked(&d, "가게 이름 지어 줘");
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/cancel"), json!({})).0, 200);
    assert!(items(&d, t).is_empty());
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/retry"), json!({})).0, 200);
    d.start();
    d.until(id, "done");
    assert_eq!(kinds(&items(&d, t)), ["talk", "result"]);
}

#[test]
fn a_thread_i_gave_up_says_so_and_can_start_again() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 표를 만들었어요\n파일: 없음"));
    let (id, t) = asked(&d, "표 만들어 줘");
    threads::attach(&d.app.store, "talk", d.app.store.add_talk("me", "표 만들어 줘", true, json!({})), t);
    assert!(crate::work::cancel(&d.app, id));
    let seen = items(&d, t);
    assert_eq!(kinds(&seen), ["talk", "result"], "{seen:?}");
    assert_eq!((&seen[1]["head"], &seen[1]["next"][0]["do"], &seen[1]["failed"]), (&json!("그만뒀어요."), &json!("retry"), &json!(true)));
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/retry"), json!({})).0, 200);
    d.start();
    d.until(id, "done");
    assert_eq!(items(&d, t).last().unwrap()["head"], "표를 만들었어요");
}

#[test]
fn every_word_of_the_cards_has_english() {
    let own = [
        "마지막 확인 중이에요",
        "확인하다 찾은 것을 고치고 있어요",
        "끝내지 못했어요.",
        "답을 기다리고 있어요",
        "이어서 하고 있어요",
        "다 했어요. 마지막으로 확인하고 있어요.",
        "다 했어요. 확인하다 찾은 것을 고치고 있어요.",
        "남은 기록이 없어요.",
    ];
    let pr = [
        "GitHub에서 PR을 합쳤어요",
        "PR을 닫았어요",
        "PR의 검사가 실패했어요",
        "PR 검사가 진행 중이에요",
        "GitHub에 PR을 올렸어요",
        "변경 내용 올리기",
        "#12. 그 뒤에 더 고친 것은 아직 안 올렸어요.",
    ];
    let left = without_english(own.into_iter().chain(pr));
    assert!(left.is_empty(), "{left:#?}");
}

#[test]
fn checking_a_followup_does_not_put_the_same_answer_on_an_earlier_request() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 시안 작업을 일시 중지했어요.\n핵심: 원본은 그대로 두었어요."));
    let (id, t) = asked(&d, "일단 대기");
    d.start();
    d.until(id, "done");
    idle(&d);
    let store = &d.app.store;
    let previous = items(&d, t);
    let head = previous[1]["head"].clone();
    assert!(head.as_str().unwrap().contains("일시 중지"));
    let orig = store.job(id).unwrap();
    threads::again(store, &orig, "별도 앱에서 직접 눌러 볼 수 있게 해 줘", true);
    store.update_job_quiet(id, json!({"status":"running","step":3,"finished":null,"started":now()}));
    for phase in [super::early::CHECK, super::early::FIX] {
        super::early::now(store, id, "요약: 소리와 진동 세 가지를 비교할 수 있어요.\n핵심: 안에서 재생해요.", phase);
        let view = items(&d, t);
        let cards: Vec<_> = view.iter().filter(|i| i["kind"] == "result").collect();
        assert_eq!(cards.len(), 2, "두 차례의 기록을 유지한다");
        assert_eq!(cards[0]["head"], head);
        assert!(cards[0]["checking"].is_null() && cards[0]["latest"] == false);
        assert!(cards[1]["head"].as_str().unwrap().contains("소리와 진동") && cards[1]["latest"] == true && cards[1]["checking"].is_string());
        assert_eq!(view.iter().filter(|i| i["checking"].is_string()).count(), 1);
    }
}

//! 사람이 맡긴 일을 손보는 주소(control, remarks)를 가짜 AI 와 함께 본다.
use super::before;
use super::fake::{done, hold};
use super::tests::open;
use crate::permissions::START;
use crate::store::{NewAsk, NewJob};
use crate::testing::without_english;
use serde_json::{json, Value};

#[test]
fn a_waiting_job_can_be_rewritten_before_it_starts() {
    let d = open(json!({}));
    let s = &d.app.store;
    let entry = s.add_entry("표를 만들고 숙소도 찾아 줘\n\n[첨부]\n- 문서: a.pdf", "app", None);
    let add = |raw: &str| {
        s.add_job(NewJob {
            entry: Some(entry),
            raw: raw.into(),
            title: raw.into(),
            status: "queued".into(),
            body: Some("옛 지시".into()),
            ..Default::default()
        })
    };
    let (a, b) = (add("표를 만들고"), add("숙소도 찾아 줘"));
    let (code, out) = d.ask("POST", &format!("/jobs/{a}/edit"), json!({"text": "그래프를 그려 줘\n색은 셋"}));
    assert_eq!((code, &out["title"]), (200, &json!("그래프를 그려 줘")));
    let j = s.job(a).unwrap();
    assert_eq!((j.s("raw"), j.s("body")), ("그래프를 그려 줘\n색은 셋", "그래프를 그려 줘\n색은 셋"));
    assert_eq!(s.entry(entry).unwrap().s("text"), "그래프를 그려 줘\n색은 셋 숙소도 찾아 줘\n\n[첨부]\n- 문서: a.pdf");
    assert_eq!(d.ask("POST", &format!("/jobs/{b}/now"), Value::Null).0, 200);
    assert_eq!(s.queued_ids(), [b, a]);
    s.update_job(a, json!({"status": "running", "started": 1.0}));
    assert_eq!(d.ask("POST", &format!("/jobs/{a}/edit"), json!({"text": "늦음"})).0, 400);
    assert_eq!(d.ask("POST", &format!("/jobs/{a}/now"), Value::Null).0, 400);
    assert_eq!(d.ask("POST", "/jobs/999/edit", json!({"text": "없음"})).0, 404);
}

#[test]
fn a_running_job_turns_to_the_new_words() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, stop| if req.prompt.contains("세 줄로") { done("요약: 세 줄로 줄였어요") } else { hold(stop, 10.0, "요약: 처음 것") });
    let id = d.add("글 쓰기");
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/change"), json!({"text": " "})).0, 400);
    d.start();
    d.until(id, "running");
    let first = d.app.store.wait_for(5.0, || (d.fakes.calls().len() == 1).then_some(()));
    assert!(first.is_some());
    let (code, out) = d.ask("POST", &format!("/jobs/{id}/change"), json!({"text": "세 줄로 줄여 줘"}));
    assert_eq!((code, &out["how"]), (200, &json!("running")));
    assert_eq!(d.until(id, "done").s("summary"), "세 줄로 줄였어요");
    assert!(d.notes(id).contains("바꿔 달라는 말: 세 줄로 줄여 줘"));
}

#[test]
fn everything_can_be_stopped_at_once() {
    let d = open(json!({"parallel": 1}));
    d.fakes.add("claude", |_, _, stop| hold(stop, 10.0, "요약: 했어요"));
    assert_eq!(d.ask("GET", "/worker/stopall", Value::Null).1["say"], "하는 일이 없어요. 바로 꺼도 돼요.");
    let ids = [d.add("하나"), d.add("둘")];
    d.start();
    d.until(ids[0], "running");
    let info = d.ask("GET", "/worker/stopall", Value::Null).1;
    assert_eq!((&info["running"], &info["say"]), (&json!(1), &json!("하는 중 1개 · 기다리는 1개를 그만두고 plop 을 꺼요.")));
    let out = d.ask("POST", "/worker", json!({"action": "stop_all"})).1;
    assert_eq!((&out["stopped"], &out["paused"]), (&json!(2), &json!(true)));
    for id in ids {
        d.until(id, "canceled");
    }
}

#[test]
fn notes_on_a_result_go_back_to_the_same_job() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    let id = d.add("글 쓰기");
    let at = format!("/jobs/{id}/notes");
    assert_eq!(d.ask("POST", &format!("{at}/send"), Value::Null).0, 409);
    assert_eq!(d.ask("POST", &at, json!({"at": {"kind": "점"}, "say": "더 크게"})).0, 400);
    d.ask("POST", &at, json!({"at": {"kind": "line", "path": "a.md", "line": 3, "odd": [1]}, "say": "제목을 바꿔 줘"}));
    let out = d.ask("POST", &at, json!({"at": {"kind": "text"}, "say": "더 짧게"})).1;
    assert_eq!((&out["note"]["id"], &out["notes"][0]["at"]), (&json!(2), &json!({"kind": "line", "path": "a.md", "line": 3})));
    assert_eq!(d.ask("POST", &format!("{at}/send"), Value::Null).0, 409, "하는 중에는 보내지 않는다");
    d.start();
    d.until(id, "done");
    let out = d.ask("POST", &format!("{at}/send"), Value::Null).1;
    assert_eq!((&out["job"], &out["notes"][1]["state"]), (&json!(id), &json!("sent")));
    let said = d.app.store.wait_for(5.0, || d.fakes.calls().get(1).map(|c| c.prompt.clone())).unwrap();
    assert!(said.contains("결과에 남긴 메모 2개예요. 하나씩 반영해 고쳐 주세요.\n1. [a.md 3줄] 제목을 바꿔 줘\n2. 더 짧게"), "{said}");
    assert_eq!(d.ask("DELETE", &at, Value::Null).1["notes"], json!([]));
}

#[test]
fn a_job_without_a_session_cannot_be_opened_in_the_terminal() {
    let d = open(json!({}));
    let id = d.add("글 쓰기");
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/terminal"), Value::Null).0, 400);
    d.app.store.update_job(id, json!({"session_id": "0a1b2c3d-1111", "engine": "gemini"}));
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/terminal"), Value::Null).0, 400);
}

#[test]
fn what_people_see_has_english() {
    let texts = [
        "시작한 일은 고칠 수 없어요. 이어서 말하기로 알려 주세요.",
        "글이 비어 있어요.",
        "기다리는 일만 앞으로 옮길 수 있어요.",
        "바꿀 말(text)이 비어 있어요.",
        "시작 전이라 지시에 바로 넣었어요.",
        "하던 것을 멈추고, 멈춘 자리에서 바뀐 말대로 이어 해요.",
        "끝난 일이라 바뀐 말로 이어서 다시 해요.",
        "지금 막 끝나고 있어요. 끝난 뒤 이어 하기로 바꿔 주세요.",
        "멈춘 일은 다시 하기로 시작해 주세요.",
        "이 일에는 이어 열 세션이 없어요.",
        "이 AI 는 터미널에서 이어 열 수 없어요.",
        "하는 중 1개 · 기다리는 1개를 그만두고 plop 을 꺼요.",
        "하는 일이 없어요. 바로 꺼도 돼요.",
        "2개를 그만두고 일꾼을 멈췄어요.",
        "일꾼을 멈췄어요.",
        "action 은 pause, resume, restart, stop_all 가운데 하나여야 해요.",
        "at.kind 는 line, text, shot 가운데 하나예요.",
        "say 가 비어 있어요.",
        "보낼 메모가 없어요.",
        "그 일이 아직 하는 중이라 맡기지 못했어요. 끝난 뒤 다시 보내 주세요.",
    ];
    assert_eq!(without_english(texts), [""; 0]);
}

#[test]
fn a_job_waits_until_i_say_start_and_goes_to_a_memo_if_i_say_later() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 만들었어요"));
    let (a, b) = (d.add("사진첩 만들어 줘"), d.add("엽서도 만들어 줘"));
    let s = &d.app.store;
    crate::memo::tables(s);
    let card =
        |job: i64| s.add_ask(NewAsk { kind: START.into(), title: "이대로 시작할까요?".into(), job: Some(job), timeout: None, ..NewAsk::default() });
    let (first, second) = (card(a), card(b));
    d.start();
    let why = s.wait_for(5.0, || Some(d.ask("GET", &format!("/jobs/{a}"), Value::Null).1["job"]["wait_why"].clone()).filter(|w| w.is_string()));
    assert_eq!((why, d.status(a).as_str()), (Some(json!(before::WAIT)), "queued"));
    assert!(without_english([before::WAIT]).is_empty());

    let (code, said) = d.ask("POST", &format!("/ask/{second}"), json!({"allow": false}));
    assert_eq!((code, &said["say"]), (200, &json!("메모에 담았어요. 엽서도 만들어 줘")), "{said}");
    assert_eq!(d.ask("POST", &format!("/ask/{first}"), json!({"allow": true, "fix": "24쪽으로"})).0, 200);
    d.until(a, "done");
    let calls = d.fakes.calls();
    assert!(calls.len() == 1 && calls[0].prompt.contains("24쪽으로"), "담아 둔 일은 시작하지 않는다");
    assert_eq!((d.status(b).as_str(), s.n("SELECT COUNT(*) FROM memos", [])), ("canceled", 1));
}

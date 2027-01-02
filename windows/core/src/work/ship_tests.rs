//! 올리기까지: 올리지 않은 것이 남으면 묻고, 허락하면 이어서 올리고, 미루면 단추로만 둔다.
use super::fake::done;
use super::tests::{open, Desk};
use super::*;
use crate::ship;
use serde_json::Value;
use std::sync::Arc;

const LEFT: &str = "로그인을 고쳤어요.\n요약: 로그인을 고쳤어요.\n올리기: 새 판을 운영 서버에 | git push 로 올리고 첫 화면을 봐요\n파일: 없음";

/// 끝난 일과 카드의 답이 조각에 닿게 잇는다. 조각을 모두 켜면 인터넷에 닿는 것도 있다.
fn listen(d: &Desk) {
    let (a, b) = (Arc::downgrade(&d.app), Arc::downgrade(&d.app));
    d.app.store.notify_fns.write().push(Arc::new(move |kind: &str, title: &str, text: &str, extra: &Value| {
        if let Some(a) = a.upgrade() {
            (ship::PIECE.notify)(&a, kind, title, text, extra);
        }
    }));
    d.app.store.finish_post.write().push(Arc::new(move |s: &crate::store::Store, id, fin: &crate::store::Finish| {
        if let (Some(b), Some(j)) = (b.upgrade(), s.job(id)) {
            (ship::PIECE.finished)(&b, &j, fin);
        }
    }));
}

fn card(d: &Desk, id: i64) -> Option<Row> {
    d.app.store.one("SELECT * FROM asks WHERE job_id=? AND kind='올리기' AND status='pending'", [id])
}

fn button(d: &Desk, id: i64) -> Option<String> {
    let v = d.ask("GET", &format!("/jobs/{id}"), Value::Null).1;
    v["job"]["next"].as_array()?.iter().find(|n| n["id"] == "ship").map(|n| st(&n["label"]).to_string())
}

#[test]
fn what_is_left_to_ship_is_asked_and_done_after_a_yes() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |req, _, _| {
        if req.prompt.contains("[올리기 허락]") {
            return done("운영 서버에 올리고 첫 화면을 확인했어요.\n요약: 올렸어요.\n못 한 것: 없음\n파일: 없음");
        }
        assert!(req.system.contains("[올리기까지]"));
        done(LEFT)
    });
    let id = d.add("로그인 고치기");
    d.start();
    d.until(id, "done");
    let a = d.app.store.wait_for(5.0, || card(&d, id)).expect("올릴까요 카드");
    assert_eq!(a.s("title"), "'로그인 고치기' 올릴까요");
    assert_eq!(a.json("more")["does"], json!(["새 판을 운영 서버에"]));
    assert_eq!(button(&d, id).as_deref(), Some("서버에 반영"));

    assert_eq!(d.ask("POST", &format!("/ask/{}", a.i("id")), json!({"allow": true})).0, 200);
    d.app.store.wait_for(10.0, || (d.app.store.get(&format!("ship_done:{id}"))["outcome"] == "done").then_some(())).expect("이어서 올린다");
    assert_eq!(d.until(id, "done").s("summary"), "올렸어요.");
    assert!(card(&d, id).is_none(), "올린 뒤에는 다시 묻지 않는다");
    assert_eq!(button(&d, id), None);
}

#[test]
fn putting_it_off_leaves_a_button_and_does_not_ask_again_while_fixing() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |_, _, _| done(LEFT));
    let id = d.add("로그인 고치기");
    d.start();
    d.until(id, "done");
    let a = d.app.store.wait_for(5.0, || card(&d, id)).unwrap();
    assert_eq!(d.ask("POST", &format!("/ask/{}", a.i("id")), json!({"allow": false})).0, 200);
    d.app.store.wait_for(5.0, || (d.app.store.get(&format!("ship:{id}"))["phase"] == "quiet").then_some(())).expect("미뤄 둔다");
    assert_eq!(button(&d, id).as_deref(), Some("서버에 반영"));

    say(&d.app, id, "글씨도 키워 줘").unwrap();
    d.app.store.wait_for(10.0, || (d.app.store.n("SELECT COUNT(*) FROM runs WHERE job_id=?", [id]) >= 2).then_some(())).unwrap();
    d.until(id, "done");
    assert!(card(&d, id).is_none(), "이어서 고치는 동안에는 카드를 띄우지 않는다");
    assert_eq!(button(&d, id).as_deref(), Some("서버에 반영"));
}

#[test]
fn ending_without_shipping_leaves_no_button() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |_, _, _| done(LEFT));
    let id = d.add("로그인 고치기");
    d.start();
    d.until(id, "done");
    let a = d.app.store.wait_for(5.0, || card(&d, id)).unwrap();
    let skip = || d.ask("POST", "/guard/skip", json!({"ref": format!("ask:{}", a.i("id"))})).0;
    assert_eq!(skip(), 200);
    assert!(card(&d, id).is_none() && button(&d, id).is_none());
    assert_eq!((skip(), d.ask("POST", "/guard/skip", json!({"ref": "mine:m1"})).0), (409, 404));
}

#[test]
fn work_that_was_changed_but_not_shipped_gets_a_button_without_a_question() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |_, _, _| done("글씨를 키웠어요. 설치는 아직 안 했어요.\n요약: 글씨를 키웠어요.\n바뀐 것: 13 → 15\n파일: 없음"));
    let id = d.add("아이폰 앱 글씨 크기 바꾸기");
    d.start();
    d.until(id, "done");
    d.app.store.wait_for(5.0, || (d.app.store.get(&format!("ship:{id}"))["phase"] == "quiet").then_some(())).expect("단추로 둔다");
    assert!(card(&d, id).is_none(), "올려 달라고 하지 않았으니 묻지 않는다");
    assert_eq!(button(&d, id).as_deref(), Some("아이폰에 설치하기"));
    let thread = crate::threads::open(&d.app.store, None, "글씨 크기");
    crate::threads::attach(&d.app.store, "job", id, thread);
    let seen = d.ask("GET", &format!("/threads/{thread}?steps=3&cards=3"), Value::Null).1;
    let card = seen["items"].as_array().unwrap().iter().find(|x| x["kind"] == "result").expect("결과 카드");
    assert_eq!((st(&card["next"][0]["id"]), &card["next"][0]["primary"]), ("ship", &json!(true)), "스레드의 결과 카드에도 있다");
}

#[test]
fn a_button_that_already_ships_is_not_doubled() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |_, _, _| done("글씨를 키웠어요. 설치는 아직 안 했어요.\n요약: 글씨를 키웠어요.\n바뀐 것: 13 → 15\n다음: 테스트플라이트에 올리기 | 고친 앱을 테스트플라이트에 올려 줘\n파일: 없음"));
    let id = d.add("아이폰 앱 글씨 크기 바꾸기");
    d.start();
    d.until(id, "done");
    d.app.store.wait_for(5.0, || (d.app.store.get(&format!("ship:{id}"))["phase"] == "quiet").then_some(())).expect("올릴 것이 남았다");
    let next = d.ask("GET", &format!("/jobs/{id}"), Value::Null).1["job"]["next"].clone();
    assert!(button(&d, id).is_none() && next.as_array().unwrap().iter().any(|n| st(&n["label"]).contains("올리기")), "{next}");
}

#[test]
fn app_ship_card_guides_result_review_before_approval() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |req, _, _| {
        assert!(req.system.contains("결과물(화면 사진·요약)을 먼저 확인하고 승인한 뒤에만"));
        done("고쳤어요.\n요약: 고쳤어요.\n올리기: 새 판을 아이폰 TestFlight에\n파일: 없음")
    });
    let id = d.add("아이폰 앱 화면 고치기");
    d.start();
    d.until(id, "done");
    let a = d.app.store.wait_for(5.0, || card(&d, id)).expect("올릴까요 카드");
    assert!(a.s("why").contains("결과물과 화면을 먼저 확인"), "why: {}", a.s("why"));
    assert!(!st(&a.json("more")["say"]).contains("결과물"), "say should not repeat preview guide: {}", a.json("more")["say"]);
    let need = crate::turn::card::of(&d.app.store, &a);
    assert_eq!(need["text"], "TestFlight에 올릴까요?");
    assert_eq!(need["release_review"], true);
    assert!(!need["acts"].as_array().unwrap().iter().any(|x| x["id"] == "ship"));
    let route = format!("/ask/{}", a.i("id"));
    for body in [json!({"allow":true,"seen":true}), json!({"allow":true,"seen":true,"after":5})] {
        assert_eq!(d.ask("POST", &route, body).0, 409);
    }
    assert!(card(&d, id).is_some());
}

#[test]
fn a_missing_app_record_does_not_prompt_for_another_upload() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude",|_,_,_| done("요약: 앱을 만들었어요.\n바뀐 것: 앱을 만듦\n못 한 것: App Store Connect에 앱이 등록되지 않아 올리지 못했어요.\n올리기: 아이폰 TestFlight에 올리기 | 아이폰에서 시험하기"));
    let id = d.add("앱을 만들어 TestFlight로 올려 줘");
    d.start();
    let j = d.until(id, "done");
    assert!(j.s("result_text").contains("등록되지 않아"));
    assert!(card(&d, id).is_none());
    assert_eq!(button(&d, id), None);
}

#[test]
fn the_deployment_fallback_respects_the_missing_destination() {
    let d = open(json!({}));
    listen(&d);
    d.fakes.add("claude", |_, _, _| done("요약: 앱을 만들었어요.\n바뀐 것: 앱을 만듦\n못 한 것: App Store Connect에 앱 등록이 필요해 아직 올리지 않았어요."));
    let id = d.add("아이폰 앱을 TestFlight에 올려 줘");
    d.start();
    let j = d.until(id, "done");
    assert!(crate::ship::told(&j).is_none());
    assert!(card(&d, id).is_none());
}

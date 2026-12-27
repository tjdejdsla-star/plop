//! plop 을 고쳐 달라는 말: 원본을 알려 두었으면 바로 고치는 일로, 아니면 피드백으로.
use super::super::marks::{self, Cut};
use super::super::{plan, split};
use super::*;
use crate::engines::own_app;
use crate::own;

const SAID: &str = "글씨가 너무 작아 키워 줘";

fn quiet(source: bool) -> A {
    let app = own_app();
    held::tables(&app.store);
    app.store.set("paused", true);
    if source {
        app.store.set("own:src", json!({"dir": temp::folder("own-source")}));
    }
    app
}

/// 이 말을 듣고 대화 AI 가 plop 의견으로 넘겼다.
fn passed(app: &A, here: Value) -> Turn {
    let s = &app.store;
    let me = s.add_talk("me", SAID, true, json!({}));
    let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
    let t = Turn { me, reply, text: SAID.into(), src: "hub".into(), here, ..Default::default() };
    split::run(app, &t, "", vec![Cut { mark: marks::FEEDBACK, body: "대화 글씨를 키운다".into() }], false, Map::new());
    // 나누는 줄이 따로 돌아 일을 줄에 세울 때까지
    s.wait_for(10.0, || (s.n("SELECT COUNT(*) FROM jobs WHERE status='planning'", ()) == 0).then_some(())).expect("줄에 서지 않는다");
    t
}

fn last(app: &A) -> Row {
    app.store.one("SELECT * FROM jobs ORDER BY id DESC LIMIT 1", []).unwrap_or_default()
}

#[test]
fn without_the_source_a_wish_about_plop_is_only_written_down() {
    let app = &quiet(false);
    passed(app, json!({}));
    assert_eq!((last(app).i("id"), app.store.feedback_list(None, 1.0, 9).len()), (0, 1));
}

#[test]
fn with_the_source_a_wish_about_plop_becomes_a_fix() {
    let app = &quiet(true);
    let s = &app.store;
    passed(app, json!({}));
    let j = last(app);
    assert_eq!((j.s("raw"), j.s("body")), ("대화 글씨를 키운다", "[플롭 고치기] 대화 글씨를 키운다"));
    assert!(!s.entry(j.i("entry_id")).unwrap().v("sense").to_string().contains("[플롭 고치기]"));
    let items = json!([{"raw": SAID, "title": "글씨 키우기", "body": "대화 글씨를 한 단계 키운다", "size": "heavy", "need": "code", "feedback": true,
        "missions": [{"title": "하나"}, {"title": "둘"}]}]);
    s.update_job_quiet(j.i("id"), json!({"status": "planning"}));
    let planner = ai("planner", move |_, _, _| Outcome { data: Some(json!({"items": items})), ..Default::default() });
    plan::run(app, j.i("entry_id"), vec![(planner, String::new())]);
    plan::line_up(app, j.i("entry_id"), &json!({}));
    let j = last(app);
    assert_eq!((j.s("title"), j.s("body")), ("글씨 키우기", "[플롭 고치기] 대화 글씨를 한 단계 키운다"), "다듬은 뒤에도 표시가 남고 나누지 않는다");
    assert!(own::home(s, &j).is_some() && j.s("kind").is_empty());
    assert!(s.feedback_list(None, 1.0, 9).is_empty());
    threads::project(s, "내 plop", true);
    s.update_job_quiet(j.i("id"), json!({"topic": "내 plop"}));
    passed(app, json!({}));
    assert_eq!(last(app).s("topic"), "내 plop", "앞서 고치던 프로젝트에 모인다");
}

#[test]
fn a_memo_button_about_plop_is_work_even_without_the_source() {
    let app = &quiet(false);
    let s = &app.store;
    let text = "플롭에 적용: 허락 카드를 새 모양으로 그려 보기\n[참고 메모 #3 · 카드 모음]\n링크: https://cards.example/a";
    let id = crate::talk::hand_in(app, text, "hub", json!({}))[0];
    s.wait_for(10.0, || (s.n("SELECT COUNT(*) FROM jobs WHERE status='planning'", ()) == 0).then_some(())).expect("줄에 서지 않는다");
    s.update_job_quiet(id, json!({"status": "planning"}));
    let items = json!([{"raw": text, "title": "허락 카드 그려 보기", "body": "허락 카드를 새 모양으로 그린다", "size": "light", "feedback": true}]);
    let planner = ai("planner", move |_, _, _| Outcome { data: Some(json!({"items": items})), ..Default::default() });
    plan::run(app, s.job(id).unwrap().i("entry_id"), vec![(planner, String::new())]);
    let j = s.job(id).unwrap();
    assert!(j.s("status") != "canceled" && j.s("title") == "허락 카드 그려 보기", "{} {}", j.s("status"), j.s("error"));
    assert!(s.feedback_list(None, 1.0, 9).is_empty());
}

#[test]
fn a_wish_about_plop_does_not_change_what_was_being_made() {
    let app = &quiet(true);
    let s = &app.store;
    let done = |body: &str| {
        let id = s.add_job(crate::store::NewJob { title: "표지".into(), raw: "표지 만들어 줘".into(), status: "done".into(), ..Default::default() });
        s.update_job_quiet(id, json!({"summary": "만들었어요", "body": body}));
        let thread = threads::open(s, None, "표지");
        threads::attach(s, "job", id, thread);
        (id, json!({"thread": thread}))
    };
    let (other, there) = done("표지를 만든다");
    passed(app, there);
    assert_eq!((s.job(other).unwrap().s("status"), last(app).s("raw")), ("done", "대화 글씨를 키운다"));
    let (fix, there) = done("[플롭 고치기] 표지를 만든다");
    passed(app, there);
    let j = s.job(fix).unwrap();
    assert!(j.s("status") == "queued" && j.s("followup").contains("대화 글씨를 키운다"), "앞의 고치기에는 잇는다: {}", j.s("followup"));
}

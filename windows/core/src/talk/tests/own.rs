//! plop 을 고쳐 달라는 말: 원본을 알려 두었으면 바로 고치는 일로, 아니면 피드백으로.
use super::super::marks::{self, Cut};
use super::super::{plan, split};
use super::*;
use crate::engines::own_app;
use crate::own;

const SAID: &str = "글씨가 너무 작아 키워 줘";

pub(super) fn quiet(source: bool) -> A {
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
    sent(app, here, SAID, Cut { mark: marks::FEEDBACK, body: "대화 글씨를 키운다".into() })
}

/// 대화 AI 가 이 말을 이렇게 넘겼다.
pub(super) fn sent(app: &A, here: Value, said: &str, cut: Cut) -> Turn {
    let s = &app.store;
    let me = s.add_talk("me", said, true, json!({}));
    let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
    let t = Turn { me, reply, text: said.into(), src: "hub".into(), here, ..Default::default() };
    split::run(app, &t, "", vec![cut], false, Map::new());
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

/// 다른 것을 만들던 프로젝트의 스레드. 하는 중인 일이 하나 들어 있다.
fn busy(s: &Store, project: &str) -> i64 {
    threads::project(s, project, true);
    let thread = threads::open(s, Some(project), "시안 만들기");
    let id = s.add_job(crate::store::NewJob { title: "시안".into(), raw: "시안 만들어 줘".into(), status: "running".into(), ..Default::default() });
    s.update_job_quiet(id, json!({"topic": project}));
    threads::attach(s, "job", id, thread);
    thread
}

fn seat_of(s: &Store, j: &Row) -> (i64, String) {
    let t = threads::of(s, "job", j.i("id")).unwrap_or_default();
    (t, s.one("SELECT COALESCE(project,cand) AS home FROM threads WHERE id=?", [t]).unwrap_or_default().s("home").into())
}

#[test]
fn a_wish_about_plop_leaves_the_thread_it_was_said_in() {
    let app = &quiet(true);
    let s = &app.store;
    threads::project(s, "플롭", true);
    let there = busy(s, "여행 책자");
    for here in [json!({"thread": there}), json!({"room": "여행 책자"}), json!({"project": "여행 책자"})] {
        passed(app, here.clone());
        let (t, home) = seat_of(s, &last(app));
        assert!(t != there && home == "플롭" && last(app).s("topic") == "플롭", "{here}: {t} {home}");
    }
    let ours = busy(s, "플롭");
    passed(app, json!({"thread": ours}));
    assert_eq!(seat_of(s, &last(app)), (ours, "플롭".into()), "plop 을 고치던 스레드에서는 거기서 잇는다");
}

#[test]
fn a_fix_to_what_the_thread_makes_stays_in_the_thread() {
    let app = &quiet(true);
    let s = &app.store;
    threads::project(s, "플롭", true);
    let there = busy(s, "여행 책자");
    sent(app, json!({"thread": there}), "시안이 늦게 떠 고쳐 줘", Cut { mark: marks::TASK, body: "시안 파일을 가볍게 한다".into() });
    assert_eq!((last(app).s("body"), seat_of(s, &last(app))), ("시안 파일을 가볍게 한다", (there, "여행 책자".into())));
}

#[test]
fn a_wish_about_plop_found_while_planning_moves_out_too() {
    let app = &quiet(true);
    let s = &app.store;
    threads::project(s, "플롭", true);
    let there = busy(s, "여행 책자");
    let here = json!({"thread": there, "project": "여행 책자"});
    for topic in ["", "여행 책자"] {
        let entry = s.add_entry("이 스레드가 늦게 열려", "hub", None);
        let id = s.add_job(crate::store::NewJob {
            entry: Some(entry), title: "늦게 열림".into(), raw: "이 스레드가 늦게 열려".into(), ..Default::default()
        });
        s.update_job_quiet(id, json!({"status": "planning", "topic": "여행 책자"}));
        threads::attach(s, "job", id, there);
        let items = json!([{"raw": "이 스레드가 늦게 열려", "title": "스레드 빨리 열기", "body": "스레드를 빨리 연다", "topic": topic, "line": there, "feedback": true}]);
        let planner = ai("planner", move |_, _, _| Outcome { data: Some(json!({"items": items})), ..Default::default() });
        plan::run(app, entry, vec![(planner, String::new())]);
        plan::line_up(app, entry, &here);
        let (t, home) = seat_of(s, &s.job(id).unwrap());
        assert!(t != there && home == "플롭", "{topic}: {t} {home}");
    }
    assert_eq!(s.n("SELECT COUNT(*) FROM talk WHERE text LIKE '%플롭%스레드로 옮겼어요.'", []), 2, "떠난 스레드에 간 곳을 남긴다");
}

#[test]
fn a_wish_about_plop_leaves_even_when_the_rest_stays() {
    let app = &quiet(true);
    let s = &app.store;
    threads::project(s, "플롭", true);
    let (there, shop) = (busy(s, "여행 책자"), busy(s, "가게 누리집"));
    let one = last(app).i("id");
    let entry = s.add_entry("가게 누리집 되면 안내 쓰고, 노래 뽑고, 글씨도 키워 줘", "hub", None);
    let items = json!([{"title": "안내 쓰기", "after": one}, {"title": "노래 뽑기"}, {"title": "글씨 키우기", "feedback": true}]);
    let ids = [(); 3].map(|_| {
        s.add_job(crate::store::NewJob {
            entry: Some(entry),
            title: "나누기 전".into(),
            raw: "나누기 전".into(),
            status: "planning".into(),
            ..Default::default()
        })
    });
    let planner = ai("planner", move |_, _, _| Outcome { data: Some(json!({"items": items})), ..Default::default() });
    plan::run(app, entry, vec![(planner, String::new())]);
    plan::line_up(app, entry, &json!({"asked_in": there}));
    let [wait, song, fix] = ids.map(|id| seat_of(s, &s.job(id).unwrap()));
    assert_eq!((wait.0, song.0), (shop, there));
    assert!(![shop, there].contains(&fix.0) && fix.1 == "플롭", "{fix:?}");
}

#[test]
fn one_misplaced_fix_does_not_pull_the_next_ones() {
    let app = &quiet(true);
    let s = &app.store;
    threads::project(s, "플롭", true);
    for topic in ["플롭", "플롭", "여행 책자"] {
        let id = s.add_job(crate::store::NewJob { title: "고치기".into(), raw: "고쳐 줘".into(), status: "done".into(), ..Default::default() });
        s.update_job_quiet(id, json!({"body": "[플롭 고치기] 고친다", "topic": topic}));
    }
    passed(app, json!({}));
    assert_eq!(last(app).s("topic"), "플롭");
}

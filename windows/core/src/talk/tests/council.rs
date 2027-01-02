//! 큰 일의 계획을 시작하기 전에 다른 AI 와 함께 보는 것.
use super::super::council::{self, Talk};
use super::super::plan;
use super::*;
use crate::engines::own_app;
use crate::store::NewJob;
use crate::work::fake::{done, Fakes};
use std::sync::mpsc;

fn first() -> Value {
    json!({
        "title": "가게 누리집", "body": "빵집 누리집을 만든다", "raw": "빵집 누리집 만들어 줘", "size": "heavy", "need": "code", "level": "hard", "cat": "웹",
        "checks": ["첫 화면이 열린다"],
        "missions": [{"title": "화면 만들기", "need": "code"}, {"title": "글 다듬기", "need": "write"}],
    })
}

/// 계획만 세운 일 하나와, 그 일이 든 스레드.
fn planned(app: &A, it: &Value) -> (i64, i64) {
    let s = &app.store;
    let id = s.add_job(NewJob { title: "빵집".into(), raw: "빵집".into(), status: "planning".into(), ..Default::default() });
    s.update_job(id, plan::fields(app, "CLAUDE", it));
    let thread = threads::open(s, None, "빵집");
    threads::attach(s, "job", id, thread);
    (id, thread)
}

fn alone(text: &str) -> council::Share {
    council::Share { text: text.into(), own: text.into(), others: vec![] }
}

fn look(app: &A, it: Value) -> i64 {
    let (id, _) = planned(app, &it);
    council::put(
        app,
        id,
        Talk { it, share: alone("빵집 누리집 만들어 줘"), split: true, planner: (ai("claude", |_, _, _| Outcome::default()), "opus".into()) },
    );
    assert!(council::begin(app, id));
    id
}

fn settled(app: &A, id: i64) -> Row {
    app.store.wait_for(5.0, || app.store.job(id).filter(|j| j.s("status") != "planning" && council::threads(app).is_empty())).expect("줄에 서지 않았다")
}

fn quiet_app() -> A {
    let app = own_app();
    held::tables(&app.store);
    app.store.set("paused", true);
    app
}

#[test]
fn another_ai_mends_the_plan_before_the_work_begins() {
    let app = &quiet_app();
    app.of::<Fakes>().add("gemini", |req, _, _| {
        assert!(req.prompt.contains("빵집 누리집을 만든다") && req.prompt.contains("빵집 누리집 만들어 줘"), "{}", req.prompt);
        let missions = json!([{"title": "메뉴 정하기", "need": "think"}, {"title": "화면 만들기", "need": "code"}, {"title": "글 다듬기", "need": "write"}]);
        let item = json!({"title": "빵집 누리집", "body": "메뉴부터 정하고 만든다", "checks": [], "missions": missions, "raw": "딴말", "cat": "딴 종류"});
        Outcome { data: Some(json!({"item": item, "changes": "메뉴를 먼저 정하게 했어요"})), ..done("") }
    });
    let id = look(app, first());
    let j = settled(app, id);
    assert_eq!((j.s("title"), j.s("body"), j.s("raw")), ("빵집 누리집", "메뉴부터 정하고 만든다", "빵집 누리집 만들어 줘"));
    assert_eq!(j.json("council")["plan"], json!({"by": "Gemini", "changes": "메뉴를 먼저 정하게 했어요"}));
    let kids = app.store.q("SELECT title FROM jobs WHERE parent=? ORDER BY id", [id]);
    assert!(kids.len() >= 3 && kids[0].s("title").contains("메뉴 정하기"), "{:?}", kids.iter().map(|k| k.s("title")).collect::<Vec<_>>());
}

#[test]
fn work_handed_over_separately_is_named_so_it_is_not_added() {
    assert_eq!(alone("표지 그려 줘").show(), "표지 그려 줘");
    let text = "표지 다 되면 목차 쓰고, 여행 짐도 적어 줘";
    let seen = council::Share { text: text.into(), own: "표지가 끝나면 목차 쓰기".into(), others: vec!["여행 짐 적기".into()] }.show();
    assert!(seen.starts_with(text) && seen.contains("[이 계획이 맡은 몫]\n표지가 끝나면 목차 쓰기\n"), "{seen}");
    assert!(seen.contains("넣지 않는다]\n- 여행 짐 적기\n"), "{seen}");
}

#[test]
fn a_plan_nobody_could_look_at_goes_on_as_it_was() {
    for (answers, council) in [(true, Value::Null), (false, json!({"plan": {"skipped": "함께 볼 다른 큰 AI 가 없어서 계획은 혼자 세웠어요."}}))]
    {
        let app = &quiet_app();
        if answers {
            app.of::<Fakes>().add("gemini", |_, _, _| Outcome::failed(Fail::Down, "고장"));
        }
        let id = look(app, first());
        let j = settled(app, id);
        assert_eq!((j.s("title"), j.s("body")), ("가게 누리집", "빵집 누리집을 만든다"));
        assert_eq!(if answers { j.json("council")["plan"].clone() } else { j.json("council") }, council);
        assert!(app.store.n("SELECT COUNT(*) FROM jobs WHERE parent=?", [id]) >= 3, "처음 나눈 걸음대로");
    }
}

#[test]
fn what_i_said_meanwhile_wins() {
    let app = &quiet_app();
    let (go, wait) = mpsc::channel::<()>();
    let wait = parking_lot::Mutex::new(wait);
    app.of::<Fakes>().add("gemini", move |_, _, _| {
        wait.lock().recv_timeout(Duration::from_secs(5)).ok();
        Outcome { data: Some(json!({"item": {"title": "바뀐 제목", "body": "바뀐 글"}, "changes": ""})), ..done("") }
    });
    let ids = [look(app, first()), look(app, first()), look(app, first())];
    app.store.update_job(ids[0], json!({"body": "빵집 누리집을 만든다\n\n[덧붙임] 파란색으로"}));
    app.store.update_job(ids[1], json!({"body": "내가 새로 쓴 글"}));
    app.store.update_job(ids[2], json!({"status": "canceled"}));
    (0..3).for_each(|_| go.send(()).unwrap());
    let j = ids.map(|id| settled(app, id));
    assert_eq!((j[0].s("title"), j[0].s("body")), ("바뀐 제목", "바뀐 글\n\n[덧붙임] 파란색으로"));
    assert_eq!((j[1].s("title"), j[1].s("body")), ("가게 누리집", "내가 새로 쓴 글"), "사람이 고친 글은 그대로");
    assert_eq!((j[2].s("status"), j[2].s("title")), ("canceled", "가게 누리집"));
}

#[test]
fn a_later_job_of_the_thread_waits_for_the_plan() {
    let app = &quiet_app();
    let (go, wait) = mpsc::channel::<()>();
    let wait = parking_lot::Mutex::new(wait);
    app.of::<Fakes>().add("gemini", move |_, _, _| {
        wait.lock().recv_timeout(Duration::from_secs(5)).ok();
        Outcome::failed(Fail::Down, "")
    });
    let id = look(app, first());
    let thread = threads::of(&app.store, "job", id).unwrap();
    assert_eq!(council::threads(app), [(thread, app.store.job(id).unwrap().f("pos"))].into());
    go.send(()).unwrap();
    settled(app, id);
    assert!(council::threads(app).is_empty());
}

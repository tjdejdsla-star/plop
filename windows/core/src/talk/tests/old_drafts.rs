//! 앞서 낸 시안을 두고 한 말이 새 일로 들어와도, 앞 시안은 내 차례에 남지 않는다.
use super::super::marks::{self, Cut};
use super::super::{about, plan};
use super::own::{quiet, sent};
use super::*;
use crate::store::NewJob;
use crate::{drafts, turn, work};

const HOUR: f64 = 3600.0;

/// 시안 둘을 내고 고르기를 기다리는 일. ago 는 끝난 지 지난 때.
fn drafted(s: &Store, ago: f64) -> i64 {
    let at = now() - ago;
    let id = s.add_job(NewJob { title: "포스터 시안".into(), raw: "포스터 시안 만들어 줘".into(), status: "done".into(), ..Default::default() });
    s.update_job_quiet(id, json!({"summary": "시안 둘을 만들었어요", "finished": at}));
    threads::attach(s, "job", id, threads::open(s, None, "포스터"));
    let mine = s.add_mine(drafts::PICK_TITLE, Some("포스터 시안"), Some(id), None);
    let items = ["A", "B"].map(|k| json!({"key": k, "name": format!("{k}안"), "path": format!("작업실/drafts/{k}.html")}));
    s.set(&format!("drafts:{id}"), json!({"round": 1, "items": items, "state": "open", "at": at, "mine": mine}));
    id
}

/// 내 차례에 뜬 시안의 글자.
fn waiting(s: &Store) -> Vec<String> {
    let keys = |m: &Value| m["need"]["picks"].as_array().into_iter().flatten().map(|p| st(&p["id"]).to_string()).collect::<Vec<_>>();
    threads::inbox::brief(s).me.iter().flat_map(keys).collect()
}

/// 첫 화면에서 한 말이 새 일이 되고, 나누는 AI 가 이렇게 적었다 → (새 일, 나누는 AI 가 읽은 글).
fn said(app: &A, text: &'static str, mut item: Value) -> (Row, String) {
    let s = &app.store;
    let entry = s.add_entry(text, "hub", None);
    let id = s.add_job(NewJob { entry: Some(entry), title: "새 일".into(), raw: text.into(), ..Default::default() });
    for (k, v) in [("raw", text), ("title", "새 일"), ("body", text)] {
        item[k] = json!(v);
    }
    let read = Arc::new(Mutex::new(String::new()));
    let seen = read.clone();
    let planner = ai("planner", move |req, _, _| {
        *seen.lock() = req.prompt.clone();
        Outcome { data: Some(json!({"items": [item]})), ..Default::default() }
    });
    plan::run(app, entry, vec![(planner, String::new())]);
    plan::line_up(app, entry, &json!({}));
    let read = read.lock().clone();
    (s.job(id).unwrap(), read)
}

#[test]
fn words_about_drafts_that_waited_for_days_go_to_the_job_that_made_them() {
    let app = &quiet(false);
    let s = &app.store;
    let old = drafted(s, 48.0 * HOUR);
    assert_eq!(waiting(s), ["A", "B"]);
    let (new, _) = said(app, "포스터 시안 제목을 더 크게 고쳐 줘", json!({"amends": old}));
    let j = s.job(old).unwrap();
    assert!(j.s("status") == "queued" && j.s("followup").contains("제목을 더 크게"), "{} {}", j.s("status"), j.s("followup"));
    assert_eq!((new.s("status"), waiting(s)), ("canceled", vec![]));
}

#[test]
fn drafts_already_picked_or_passed_over_are_an_ordinary_old_job() {
    let app = &quiet(false);
    let s = &app.store;
    let (picked, passed) = (drafted(s, 48.0 * HOUR), drafted(s, 48.0 * HOUR));
    let listed = |read: &str| [picked, passed].map(|id| read.contains(&format!("#{id} [끝남")));
    assert_eq!(listed(&said(app, "표지 만들어 줘", json!({})).1), [true, true]);
    assert!(drafts::heard(app, picked, "A안으로 해 줘").is_some());
    s.update_job_quiet(picked, json!({"status": "done", "finished": now() - 48.0 * HOUR}));
    turn::close::set(s, &format!("job:{passed}"), true);
    drafts::closed(s, passed, true);
    assert_eq!(listed(&said(app, "표지 만들어 줘", json!({})).1), [false, false]);
}

#[test]
fn a_job_that_takes_over_a_misread_one_takes_its_drafts_down() {
    let app = &quiet(false);
    let s = &app.store;
    // 고르기를 기다리던 시안, 고치던 시안, 고른 안으로 마무리하던 시안
    for before in ["", "제목을 더 크게 고쳐 줘", "A안으로 해 줘"] {
        let old = drafted(s, HOUR);
        assert_eq!(waiting(s), ["A", "B"]);
        if !before.is_empty() {
            assert!(drafts::heard(app, old, before).is_some() || work::follow(app, &s.job(old).unwrap(), before, &work::Once::default()));
        }
        let (new, _) = said(app, "그게 아니라 여행 책자에 넣을 포스터야", json!({"amends": old, "correct": true, "topic": "여행 책자"}));
        assert_eq!((new.s("status"), s.job(old).unwrap().s("status"), waiting(s)), ("queued", "done", vec![]), "{before}");
    }
}

/// 시안을 낸 스레드에서 그 뒤에 끝난 다른 일 → (스레드, 일).
fn later(s: &Store, old: i64) -> (i64, i64) {
    let thread = threads::of(s, "job", old).unwrap();
    let id = s.add_job(NewJob { title: "안내문".into(), raw: "안내문 써 줘".into(), status: "done".into(), ..Default::default() });
    s.update_job_quiet(id, json!({"summary": "썼어요", "finished": now()}));
    threads::attach(s, "job", id, thread);
    (thread, id)
}

#[test]
fn words_about_waiting_drafts_go_past_a_result_that_came_after_them() {
    let _dir = temp::data("drafts-in-thread");
    let p = crate::testing::Plop::new();
    let s = p.store();
    for with_about in [false, true] {
        let old = drafted(s, HOUR);
        let (thread, after) = later(s, old);
        let mut said = json!({"text": "시안 글씨를 더 크게 고쳐 줘", "thread": thread, "mode": "task"});
        if with_about {
            said["about"] = json!(after); // 폰 화면과 앱은 그 스레드의 마지막 결과를 함께 보낸다
        }
        p.call("POST", "/capture", said).unwrap();
        assert!(s.job(old).unwrap().s("followup").contains("글씨를 더 크게"), "{with_about}");
        assert_eq!((s.job(after).unwrap().s("status"), waiting(s)), ("done", vec![]), "{with_about}");
    }
}

#[test]
fn the_talk_ai_hands_words_about_waiting_drafts_to_their_job() {
    let app = &quiet(false);
    let s = &app.store;
    for with_about in [false, true] {
        let old = drafted(s, HOUR);
        let (thread, after) = later(s, old);
        let here = if with_about { json!({"thread": thread, "job": after, "latest": true}) } else { json!({"thread": thread}) };
        sent(app, here, "시안 글씨를 더 크게 고쳐 줘", Cut { mark: marks::TASK, body: "시안의 글씨를 더 크게 고치기".into() });
        assert!(s.job(old).unwrap().s("followup").contains("글씨를 더 크게"), "{with_about}");
        assert_eq!((s.job(after).unwrap().s("status"), waiting(s)), ("done", vec![]), "{with_about}");
    }
}

#[test]
fn numbers_and_letters_can_refer_to_drafts_without_naming_the_job() {
    let app = &quiet(false);
    let s = &app.store;
    let old = drafted(s, HOUR);
    let (thread, _) = later(s, old);
    let here = json!({"thread": thread});
    for text in [
        "1번으로 하되 더 다듬자",
        "B안 글씨를 키워 줘",
        "포스터 시안 한 개만 더",
        "시안 말고 다른 느낌으로 다시 그려 줘",
        "A안 느낌으로 새 시안 두 개 더 추가해 줘",
        "A안 느낌으로 시안 두 개 만들어 줘",
        "B안 참고해서 3개 더",
    ] {
        assert_eq!(about::meant(s, &here, text).map(|j| j.i("id")), Some(old), "{text}");
    }
    for text in [
        "안내문 1번 줄을 더 다듬자",
        "3번으로 하되 더 다듬자",
        "안내문에 시안 그림을 넣어 줘",
        "시안처럼 안내문도 고쳐 줘",
        "시안은 그대로 두고 안내문 하나 더 써 줘",
        "로고 시안도 만들어 줘",
        "시안 고르기 단추를 고쳐 줘",
        "두 시안 말고 안내문을 고쳐 줘",
        "다른 로고 시안을 만들어 줘",
        "포스터 시안 두 개 만들어 줘",
    ] {
        assert!(about::meant(s, &here, text).is_none(), "{text}");
    }
    assert_eq!(waiting(s), ["A", "B"]);
}

#[test]
fn only_the_waiting_drafts_in_this_thread_can_be_named_by_the_talk_ai() {
    let app = &quiet(false);
    let s = &app.store;
    let (old, other) = (drafted(s, HOUR), drafted(s, HOUR));
    let (thread, after) = later(s, old);
    let here = json!({"thread": thread, "job": after, "latest": true});
    let marker = format!("[시안 #{old}] 글씨를 키우기");
    let marked = about::Marked::read(&marker);
    assert!(about::context(s, &here, &[]).contains(&format!("#{old} 포스터 시안")));
    assert!(about::Marked::read(&format!("[시안 #{other}]")).drafts(s, &here).is_none());
    assert!(marked.drafts(s, &json!({"thread": thread, "capped": true})).is_none());
    assert!(marked.drafts(s, &json!({"thread": thread, "job": after})).is_none());
    sent(app, here.clone(), "글씨 좀 키워 줘", Cut { mark: marks::TASK, body: marker.clone() });
    assert_eq!((s.job(old).unwrap().s("status"), s.job(after).unwrap().s("status"), waiting(s)), ("queued", "done", vec!["A".into(), "B".into()]));
    assert!(!s.job(old).unwrap().s("followup").contains("[시안 #"));
    assert!(marked.drafts(s, &here).is_none());
    drafts::passed(s, other);
    assert!(about::Marked::read(&format!("[시안 #{other}]")).drafts(s, &json!({"thread": threads::of(s, "job", other)})).is_none());
}

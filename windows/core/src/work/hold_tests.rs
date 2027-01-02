//! 멈춰 두기와 이어서 하기: AI 를 끄고 하던 데를 적어 두며, 풀리면 저절로 잇는다.
use super::fake::{done, hold as busy};
use super::followup::{follow, Once};
use super::hold::{self, Hold, Why};
use super::tests::{open, Desk};
use super::{followup, queue};
use crate::engines;
use crate::permissions::START;
use crate::store::NewAsk;
use crate::testing::without_english;
use crate::threads;
use crate::util::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 처음 불리면 멈출 때까지 하고, 그 뒤로는 바로 끝내는 AI.
fn slow_once(d: &Desk) {
    let times = AtomicUsize::new(0);
    d.fakes.add("claude", move |_, _, stop| match times.fetch_add(1, Ordering::SeqCst) {
        0 => busy(stop, 10.0, "요약: 처음 것"),
        _ => done("요약: 했어요"),
    });
}

fn post(d: &Desk, id: i64, what: &str, body: Value) -> (u16, Value) {
    d.ask("POST", &format!("/jobs/{id}/{what}"), body)
}

fn held(d: &Desk, id: i64) -> Option<Why> {
    Hold::of(&d.app.store.job(id).unwrap()).map(|h| h.why)
}

fn paused(d: &Desk) -> Value {
    let mut out = serde_json::Map::new();
    queue::state(&d.app, &mut out);
    out["paused_jobs"].clone()
}

#[test]
fn a_paused_job_waits_in_line_and_goes_on_in_the_same_talk() {
    let d = open(json!({}));
    slow_once(&d);
    let id = d.add("보고서");
    assert_eq!(paused(&d), json!([]));
    d.start();
    assert!(d.app.store.wait_for(5.0, || d.fakes.calls().first().cloned()).is_some());
    let (code, out) = post(&d, id, "pause", json!({}));
    assert_eq!((code, &out["paused"], st(&out["say"])), (200, &json!(true), "멈춰 뒀어요. 이어서 하기를 누르면 하던 데서 이어 해요."));
    let j = d.until(id, "queued");
    assert!(j.b("session_id") && j.s("followup") == followup::AGAIN && hold::yours(&j), "{} {}", j.s("followup"), j.s("hold"));
    d.app.store.wait_for(5.0, || super::waits_for(&d.app, id).filter(|w| w.contains("이어서 하기")));
    assert_eq!((paused(&d), d.fakes.calls().len()), (json!([id]), 1));
    // 다시 켜도 멈춘 채다
    d.app.store.recover();
    assert_eq!(held(&d, id), Some(Why::User));
    assert_eq!(post(&d, id, "resume", json!({})), (200, json!({"ok": true, "paused": false})));
    assert_eq!(d.until(id, "done").s("summary"), "했어요");
    let calls = d.fakes.calls();
    assert!(calls[1].resume.as_deref() == Some(j.s("session_id")) && calls[1].prompt.contains("멈췄던 일"), "{calls:?}");
    assert_eq!(post(&d, id, "pause", json!({})).0, 400);
    assert_eq!((held(&d, id), paused(&d)), (None, json!([])));
}

#[test]
fn every_open_screen_hears_a_pause_and_a_resume() {
    let d = open(json!({}));
    let id = d.add("보고서");
    let seat = d.app.bus.join(true);
    for what in ["pause", "resume"] {
        assert_eq!(post(&d, id, what, json!({})).0, 200);
        let heard = d.app.rt.block_on(async {
            loop {
                let (name, _) = tokio::time::timeout(std::time::Duration::from_secs(3), seat.feed.next()).await.unwrap_or_default();
                if name.is_empty() || name == "workbench" {
                    return name;
                }
            }
        });
        assert_eq!(heard, "workbench", "{what}");
    }
}

#[test]
fn a_job_paused_before_it_starts_follows_new_words_at_once() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 표로 했어요"));
    let id = d.add("기다리는 일");
    let t = threads::open(&d.app.store, None, "기다리는 일");
    threads::attach(&d.app.store, "job", id, t);
    assert_eq!(post(&d, id, "pause", json!({})).0, 200);
    d.start();
    d.app.store.wait_for(5.0, || super::waits_for(&d.app, id));
    assert!(d.fakes.calls().is_empty());
    // 멈춰 둔 스레드라고 알리되, 옛 앱이 내 차례로 읽지 않게 상태 글은 하는 중 그대로다
    let (_, card) = d.ask("GET", &format!("/threads/{t}"), json!({}));
    assert_eq!((&card["phase"], &card["state"], st(&card["now"])), (&json!("paused"), &json!("하는 중"), "멈춰 뒀어요."));
    let (_, desk) = d.ask("GET", "/workbench", json!({}));
    assert_eq!((&desk["items"][0]["phase"], &desk["items"][0]["sub"]), (&json!("paused"), &json!("")));
    let (code, out) = post(&d, id, "change", json!({"text": "표로 만들어 줘"}));
    assert_eq!((code, st(&out["say"])), (200, "말씀하신 대로 이어서 할게요."));
    d.until(id, "done");
    assert!(d.fakes.calls()[0].prompt.contains("표로 만들어 줘"));
    let said = d.app.store.q("SELECT role, text FROM talk ORDER BY id", []);
    let said: Vec<(&str, &str)> = said.iter().map(|r| (r.s("role"), r.s("text"))).collect();
    assert_eq!(said, [("me", "표로 만들어 줘"), ("hub", "말씀하신 대로 이어서 할게요.")]);
}

#[test]
fn words_sent_while_a_job_stops_are_not_lost() {
    let d = open(json!({}));
    slow_once(&d);
    let id = d.add("보고서");
    d.start();
    d.app.store.wait_for(5.0, || d.fakes.calls().first().cloned());
    post(&d, id, "pause", json!({}));
    d.until(id, "queued");
    // 하던 대화가 있는 일에는 바뀐 말만 전하고, 두 번 바꾸면 둘 다 전한다
    let j = d.app.store.job(id).unwrap();
    d.app.store.update_job(id, json!({"hold": Hold { until: Some(now() + 600.0), ..Hold::new(Why::Share) }.row()}));
    let mut j2 = d.app.store.job(id).unwrap();
    assert_eq!(followup::put_words(&d.app, &j2, "짧게"), "이어 할 때 바뀐 말대로 할게요.");
    j2 = d.app.store.job(id).unwrap();
    followup::put_words(&d.app, &j2, "표도 넣어 줘");
    let text = d.app.store.job(id).unwrap().s("followup").to_string();
    assert!(text.contains("짧게\n\n표도 넣어 줘") && !text.contains(followup::AGAIN) && j.b("session_id"), "{text}");
}

#[test]
fn pausing_a_big_job_pauses_every_mission() {
    let d = open(json!({}));
    let s = &d.app.store;
    let big = d.add("큰 일");
    s.update_job(big, json!({"kind": "project", "status": "running"}));
    let kids = [d.add("하나"), d.add("둘")];
    for k in kids {
        s.update_job(k, json!({"parent": big, "kind": "mission"}));
    }
    assert_eq!(post(&d, big, "pause", json!({})).0, 200);
    assert_eq!(kids.map(|k| held(&d, k)), [Some(Why::User); 2]);
    assert_eq!(post(&d, big, "pause", json!({})).1["error"], "멈출 일이 없어요.");
    post(&d, big, "resume", json!({}));
    assert_eq!(kids.map(|k| held(&d, k)), [None; 2]);
    post(&d, kids[0], "pause", json!({}));
    super::cancel(&d.app, kids[0]);
    assert_eq!((held(&d, kids[0]), d.status(kids[0])), (None, "canceled".into()));
}

#[test]
fn a_job_that_waits_for_something_goes_on_by_itself() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    let s = &d.app.store;
    let id = d.add("보고서");
    let set = |why: Why, until: Option<f64>| {
        s.update_job(id, json!({"hold": null}));
        hold::put(&d.app, id, &Hold { until, who: "Claude".into(), engine: "claude".into(), ..Hold::new(why) });
        s.job(id).unwrap()
    };
    let j = set(Why::Limit, Some(now() + 3600.0));
    let why = hold::held(&d.app, &j).unwrap();
    assert!(why.starts_with("Claude 사용 한도가 차서 대기 중이에요.") && why.ends_with("쯤 자동으로 이어서 해요."), "{why}");
    let j = set(Why::Limit, Some(now() - 1.0));
    assert_eq!(hold::held(&d.app, &j), None);
    assert!(held(&d, id).is_none() && d.notes(id).contains("이어서 해요."));
    // 사용자가 멈춘 것은 다른 까닭이 덮지 않는다
    s.update_job(id, json!({"hold": Hold::new(Why::User).row()}));
    hold::put(&d.app, id, &Hold::new(Why::Disk));
    assert_eq!(held(&d, id), Some(Why::User));
    let j = set(Why::Disk, None);
    assert_eq!(hold::held(&d.app, &j), None, "자리가 넉넉하면 잇는다");
}

#[test]
fn an_early_result_is_checked_again_after_a_pause() {
    let d = open(json!({}));
    let id = d.add("보고서");
    let s = &d.app.store;
    s.update_job(id, json!({"status": "running", "report": {"early": "check"}, "hold": Hold::new(Why::User).row()}));
    hold::parked(&d.app, id);
    let j = s.job(id).unwrap();
    assert_eq!((j.s("status"), &j.json("report")["early"]), ("queued", &json!("again")));
    s.update_job(id, json!({"status": "running", "report": {"early": "check"}, "hold": null}));
    s.recover();
    assert_eq!(s.job(id).unwrap().json("report")["early"], "again");
    s.update_job(id, json!({"status": "done", "hold": Hold::new(Why::User).row()}));
    hold::parked(&d.app, id);
    assert_eq!((held(&d, id), d.status(id)), (None, "done".into()));
}

#[test]
fn the_thread_says_why_a_job_stands_still() {
    let d = open(json!({}));
    let s = &d.app.store;
    let (id, t) = (d.add("보고서"), threads::open(s, None, "보고서"));
    threads::attach(s, "job", id, t);
    let view = || d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1;
    let step = |v: &Value| v["items"].as_array().unwrap().iter().find(|i| i["kind"] == "step").cloned().unwrap_or_default();
    s.update_job(id, json!({"hold": Hold::new(Why::User).row()}));
    let v = view();
    let line = step(&v)["lines"][0].clone();
    assert_eq!((&v["need"], &line["id"], &line["state"], &line["text"]), (&Value::Null, &json!("hold"), &json!("off"), &json!("멈춰 뒀어요.")));
    assert_eq!(line["acts"][0], json!({"id": "resume", "label": "이어서 하기", "call": {"path": format!("/jobs/{id}/resume"), "body": {}}, "main": true}));
    assert_eq!(d.ask("GET", &format!("/jobs/{id}"), Value::Null).1["job"]["hold"]["yours"], true);
    // plop 이 스스로 풀지 못한 것은 내 차례다. 같은 말이 두 번 나오지 않는다
    s.update_job(id, json!({"hold": Hold::new(Why::Still).row()}));
    let v = view();
    assert_eq!((&v["need"]["kind"], &v["need"]["step"], &v["need"]["ref"]), (&json!("stuck"), &json!("이어서 하기"), &json!(format!("job:{id}"))));
    assert_eq!(step(&v)["lines"], Value::Null);
    // 먼저 묻는 것이 있으면 그것이 앞선다
    s.add_ask(NewAsk { kind: START.into(), title: "시작할까요?".into(), job: Some(id), ..Default::default() });
    assert_ne!(view()["need"]["kind"], "stuck");
}

#[test]
fn every_reason_reads_in_english() {
    let reasons = [Why::User, Why::Still, Why::Broken, Why::Limit, Why::Share, Why::Eyes, Why::Net, Why::Login, Why::Disk];
    for why in reasons {
        assert_eq!(Why::of(why.name()), Some(why));
    }
    let claude = engines::get("claude").unwrap();
    let said = reasons.iter().flat_map(|w| [true, false].map(|more| Hold::by(*w, claude.as_ref(), Some(now() + 3600.0)).say(more)));
    let more = ["멈출 일이 없어요.", "하고 있거나 기다리는 일만 멈출 수 있어요.", "지금 막 끝나고 있어요.", "멈춰 뒀어요.", "이어서 해요."];
    let put = ["말씀하신 대로 이어서 할게요.", "이어 할 때 바뀐 말대로 할게요.", "인터넷이 이어져서 하던 데서 이어 해요."];
    assert_eq!(without_english(said.chain(more.into_iter().chain(put).map(String::from))), Vec::<String>::new());
}

#[test]
fn an_ai_that_sums_up_its_own_talk_never_starts_over() {
    for (name, kept) in [("claude", true), ("codex", false)] {
        let d = open(json!({}));
        d.fakes.add_with(name, &["one"], |_, _, _| done("요약: 했어요"));
        let (id, s) = (d.add("보고서"), &d.app.store);
        d.start();
        d.until(id, "done");
        for n in 0..5 {
            let other = format!("{name}:two");
            let once = Once { want: (n == 4).then_some(other.as_str()), ..Default::default() };
            assert!(follow(&d.app, &s.job(id).unwrap(), "하나 더", &once));
            d.app.store.wait_for(5.0, || (d.fakes.calls().len() == n + 2).then_some(())).unwrap();
            d.until(id, "done");
        }
        let went: Vec<bool> = d.fakes.calls().iter().skip(1).map(|c| c.resume.is_some()).collect();
        assert_eq!(went, [true, true, true, kept, kept], "{name}");
    }
}

#[test]
fn starting_over_waits_for_the_running_job_and_lets_nothing_new_begin() {
    let (d, end) = (open(json!({})), Arc::new(AtomicUsize::new(0)));
    let go = end.clone();
    // 느린 기계에서도 살펴보는 동안에는 끝나지 않게, 끝내라고 할 때까지 한다
    d.fakes.add("claude", move |_, _, stop| {
        while go.load(Ordering::SeqCst) == 0 && !stop.is() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        done("요약: 했어요")
    });
    assert_eq!(d.ask("POST", "/worker", json!({"action": "restart"})).0, 400, "창을 쥔 앱이 켜고 끄는 plop 이다");
    let (rt, app) = (tokio::runtime::Runtime::new().unwrap(), d.app.clone());
    let over = rt.spawn(async move { super::again::wanted(&app).await });
    let first = d.add("보고서");
    d.start();
    assert!(d.app.store.wait_for(5.0, || d.fakes.calls().first().cloned()).is_some());
    assert_eq!(d.ask("POST", "/worker", json!({"action": "restart"})), (200, json!({"worker": "busy", "restart": "pending"})));
    let next = d.add("그다음 일");
    super::desk::desk(&d.app).ring();
    let waits = d.app.store.wait_for(5.0, || super::waits_for(&d.app, next)).unwrap();
    assert!((waits.as_str(), over.is_finished()) == ("plop 이 다시 켜지면 시작", false), "{waits}");
    end.store(1, Ordering::SeqCst);
    d.until(first, "done");
    assert!(d.app.store.wait_for(10.0, || over.is_finished().then_some(())).is_some());
    assert_eq!((d.app.store.job(next).unwrap().s("status"), d.fakes.calls().len()), ("queued", 1));
}

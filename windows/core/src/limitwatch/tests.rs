//! 부르지 않는 가짜 AI 둘(Claude 와 Codex)로 본다. 한도는 저장소에 바로 적는다.
use super::*;
use crate::http::test_call;
use crate::store::{Finish, NewJob};
use parking_lot::MutexGuard;

struct Desk {
    app: A,
    _rt: tokio::runtime::Runtime,
    _one: MutexGuard<'static, ()>,
}

fn open() -> Desk {
    let one = conf::ONE_BY_ONE.lock();
    let dir = std::env::temp_dir().join(format!("plop-limits-{}", token(8)));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = std::env::current_exe().unwrap();
    let c = json!({"lang": "ko", "work_dir": dir.join("work"), "roles": {"work": [{"engine": "claude"}, {"engine": "codex"}]}, "engines": {
        "claude": {"bin": bin, "models": ["opus", "sonnet", "haiku"]},
        "codex": {"type": "codex", "bin": bin, "models": ["gpt-6-astra"], "label": "Codex"},
    }});
    std::fs::write(dir.join("config.json"), c.to_string()).unwrap();
    conf::use_data(&dir);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::new(rt.handle().clone()).unwrap();
    engines::wake(&app, None);
    Desk { app, _rt: rt, _one: one }
}

/// 큰 코드 일 하나를 engine 이 끝낸 것으로 적는다.
fn done(app: &A, engine: &str, model: &str) -> i64 {
    let raw = "여러 파일에 걸친 결제 모듈을 처음부터 다시 짜고 시험까지 만들어 줘";
    let id = app.store.add_job(NewJob { raw: raw.into(), title: "결제 모듈".into(), status: "running".into(), ..Default::default() });
    app.store.update_job(id, json!({"engine": engine, "model": model, "size": "heavy", "lvl": "hard", "need": "code"}));
    redo::finished(app, &app.store.job(id).unwrap(), &Finish::default());
    id
}

#[test]
fn nothing_is_said_when_nobody_rests() {
    let d = open();
    assert_eq!(line(&d.app), None);
    done(&d.app, "codex", "gpt-6-astra");
    assert!(redo::listing(&d.app).is_empty());
}

#[test]
fn the_line_tells_who_rests_and_who_does_it_instead() {
    let d = open();
    let until = now() + 600.0;
    engines::rest(&d.app, "claude", until, "limit");
    let one = line(&d.app).unwrap();
    assert_eq!((st(&one["level"]), st(&one["by"])), ("warn", "codex"));
    assert_eq!(st(&one["text"]), format!("Claude 는 {}쯤까지 쉬어요 · Codex 가 대신 해요", clock(until)));
    assert_eq!(st(&one["short"]), "Claude 가 한도에 닿아 Codex 가 대신 해요");
    engines::rest(&d.app, "codex", until + 60.0, "limit");
    let all = line(&d.app).unwrap();
    assert_eq!((st(&all["level"]), int(&all["until"])), ("stop", until as i64));
}

#[test]
fn one_tired_model_is_named_with_the_next_one() {
    let d = open();
    engines::rest_model(&d.app, "claude", "opus", now() + 600.0);
    let one = line(&d.app).unwrap();
    assert_eq!((st(&one["by"]), st(&one["by_label"])), ("claude:sonnet", "Sonnet"));
    assert!(st(&one["short"]).starts_with("Claude Opus 가 한도에 닿아"), "{one}");
}

#[test]
fn a_nearly_spent_limit_is_told_only_while_work_is_left() {
    let d = open();
    let reset = now() + 3600.0;
    d.app.store.set("limit_five", json!({"pct": 91, "reset": reset, "seen": now()}));
    assert_eq!(line(&d.app), None);
    d.app.store.add_job(NewJob { title: "남은 일".into(), status: "queued".into(), ..Default::default() });
    let one = line(&d.app).unwrap();
    assert_eq!(st(&one["text"]), "Claude 5시간 한도를 91% 썼어요 · 남은 일 1개는 모자라면 다른 AI 로 넘겨요");
}

#[test]
fn a_job_done_by_a_stand_in_can_be_done_again_when_the_limit_lifts() {
    let d = open();
    engines::rest(&d.app, "claude", now() + 600.0, "limit");
    let id = done(&d.app, "codex", "gpt-6-astra");
    let one = redo::listing(&d.app);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!((int(&one[0]["id"]), st(&one[0]["did"]), one[0]["ready"].clone()), (id, "Codex", json!(false)));
    assert!(st(&one[0]["want"]).starts_with("Claude") && one[0]["when"].is_string());
    redo::tick(&d.app);
    let talk = || d.app.store.n("SELECT COUNT(*) FROM talk WHERE text LIKE '%한도가 풀렸어요%'", []);
    assert_eq!(talk(), 0);
    engines::wake(&d.app, None);
    redo::tick(&d.app);
    redo::tick(&d.app);
    assert_eq!((talk(), redo::listing(&d.app)[0]["ready"].clone()), (1, json!(true)));

    assert_eq!(test_call(&d.app, "POST", &format!("/redo/{id}"), json!({"act": "later"})).0, 400);
    assert_eq!(test_call(&d.app, "POST", "/redo/99999", json!({"act": "go"})).0, 404);
    let (code, said) = test_call(&d.app, "POST", &format!("/redo/{id}"), json!({"act": "drop"}));
    assert_eq!((code, said["redo"].clone()), (200, json!([])));
}

#[test]
fn a_finished_job_goes_back_to_the_ai_that_missed_it() {
    let d = open();
    engines::rest(&d.app, "claude", now() + 600.0, "limit");
    let id = done(&d.app, "codex", "gpt-6-astra");
    d.app.store.update_job(id, json!({"status": "done"}));
    engines::wake(&d.app, None);
    assert_eq!(test_call(&d.app, "POST", &format!("/redo/{id}"), json!({"act": "go"})).0, 200);
    let j = d.app.store.job(id).unwrap();
    assert!(j.s("want").starts_with("claude"), "{}", j.s("want"));
    assert_ne!(j.s("status"), "done");
    assert!(redo::listing(&d.app).is_empty());
}

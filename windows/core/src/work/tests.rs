//! 일 돌리기를 가짜 AI 로 끝까지 돌려 본다.
use super::fake::{done, hold, Fakes};
use super::*;
use crate::app::App;
use crate::conf;
use crate::engines::{self, Event, Fail, Outcome};
use crate::store::NewJob;
use parking_lot::{Mutex, MutexGuard};
use serde_json::Value;
use std::sync::Arc;

/// 자료 폴더는 온 프로그램에 하나라 시험을 한 줄로 세운다.
static ONE: Mutex<()> = Mutex::new(());

struct Desk {
    app: A,
    fakes: Arc<Fakes>,
    _rt: tokio::runtime::Runtime,
    _one: MutexGuard<'static, ()>,
}

fn open(cfg: Value) -> Desk {
    let one = ONE.lock();
    let dir = std::env::temp_dir().join(format!("plop-work-{}", token(8)));
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let mut c = json!({"work_dir": dir.join("work").to_string_lossy(), "ram_gate": false});
    for (k, v) in cfg.as_object().into_iter().flatten() {
        c[k] = v.clone();
    }
    std::fs::write(dir.join("config.json"), c.to_string()).unwrap();
    conf::use_data(&dir);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::new(rt.handle().clone()).unwrap();
    let fakes = app.of::<Fakes>();
    Desk { app, fakes, _rt: rt, _one: one }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.app.stop();
        kick(&self.app);
    }
}

impl Desk {
    fn add(&self, title: &str) -> i64 {
        self.app.store.add_job(NewJob {
            raw: title.into(),
            title: title.into(),
            cat: "작업실".into(),
            status: "queued".into(),
            plan: json!([{"t": "읽기", "s": "w"}, {"t": "쓰기", "s": "w"}]),
            ..Default::default()
        })
    }

    fn start(&self) {
        queue::start(&self.app);
    }

    fn status(&self, id: i64) -> String {
        self.app.store.job(id).unwrap().s("status").to_string()
    }

    /// 그 상태가 될 때까지 기다린다.
    fn until(&self, id: i64, status: &str) -> Row {
        let got = self.app.store.wait_for(10.0, || self.app.store.job(id).filter(|j| j.s("status") == status));
        got.unwrap_or_else(|| {
            let j = self.app.store.job(id).unwrap();
            panic!("일 {id} 이 {status} 가 되지 않았다: {} {} {}", j.s("status"), j.s("error"), j.v("notes"))
        })
    }

    fn notes(&self, id: i64) -> String {
        self.app.store.job(id).unwrap().v("notes").to_string()
    }
}

#[test]
fn three_jobs_run_two_at_a_time() {
    let d = open(json!({"parallel": 2}));
    let most = Arc::new(Mutex::new((0, 0)));
    let m = most.clone();
    d.fakes.add("claude", move |_, _, stop| {
        {
            let mut m = m.lock();
            m.0 += 1;
            m.1 = m.1.max(m.0);
        }
        let out = hold(stop, 0.2, "요약: 했어요");
        m.lock().0 -= 1;
        out
    });
    let ids = [d.add("하나"), d.add("둘"), d.add("셋")];
    d.start();
    for id in ids {
        assert_eq!(d.until(id, "done").s("summary"), "했어요");
    }
    assert_eq!(most.lock().1, 2);
    let order: Vec<i64> = d.fakes.calls().iter().map(|c| c.job).collect();
    assert_eq!(order[2], ids[2], "뒤에 선 일은 자리가 나야 시작한다");
}

#[test]
fn a_waiting_job_says_why() {
    let d = open(json!({"parallel": 1}));
    d.fakes.add("claude", |_, _, stop| hold(stop, 5.0, "요약: 했어요"));
    let (a, b) = (d.add("하나"), d.add("둘"));
    d.start();
    d.until(a, "running");
    let why = d.app.store.wait_for(5.0, || desk(&d.app).wait_of(b));
    assert_eq!(why.as_deref(), Some("앞의 일이 끝나면 시작"));
    assert!(cancel(&d.app, b));
    assert_eq!(d.status(b), "canceled");
}

#[test]
fn progress_marks_move_the_steps() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, on, _| {
        on(Event::Text("[단계 1]\n자료를 찾아보고 있어요.".into()));
        on(Event::Tool { id: "t1".into(), name: "Read".into(), input: json!({"file_path": "a.txt"}) });
        on(Event::ToolEnd { id: "t1".into(), ok: true, text: "내용".into() });
        on(Event::Text("[단계 2]".into()));
        done("요약: 다 썼어요")
    });
    let id = d.add("보고서");
    d.start();
    let j = d.until(id, "done");
    let plan = j.v("plan");
    assert!(plan[0]["dur_ms"].is_number() && plan[1]["finished"].is_number(), "{plan}");
    assert_eq!((&plan[0]["engine"], &plan[0]["who"]), (&json!("claude"), &json!("Claude")));
    assert_eq!(j.v("notes")[0]["t"], "자료를 찾아보고 있어요.");
    assert_eq!(d.app.store.tool_calls(id, 5)[0]["step_title"], "읽기");
    assert_eq!(d.app.store.n("SELECT COUNT(*) FROM runs WHERE job_id=? AND kind='work' AND ok=1", [id]), 1);
}

#[test]
fn a_running_job_stops_at_once() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, stop| hold(stop, 30.0, "요약: 했어요"));
    let id = d.add("긴 일");
    d.start();
    d.app.store.wait_for(5.0, || (!d.fakes.calls().is_empty()).then_some(())).unwrap();
    let t = std::time::Instant::now();
    assert!(cancel(&d.app, id));
    d.until(id, "canceled");
    assert!(t.elapsed().as_secs_f64() < 1.0);
    assert!(!cancel(&d.app, id), "이미 멈춘 일은 다시 멈추지 않는다");
}

#[test]
fn a_limit_hands_the_job_to_the_next_ai() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, on, _| {
        on(Event::Text("[단계 1]".into()));
        Outcome::failed(Fail::Limit, "You've hit your limit. Resets in 2h")
    });
    d.fakes.add("codex", |_, _, _| done("요약: 이어서 했어요"));
    let id = d.add("보고서");
    d.start();
    let j = d.until(id, "done");
    assert_eq!((j.s("engine"), j.s("summary")), ("codex", "이어서 했어요"));
    assert_eq!(j.v("pick")["why"], "Claude가 한도에 닿아 Codex가 이어받았어요.");
    assert_eq!(j.json("handoff")["to"], "Codex");
    let calls = d.fakes.calls();
    assert!(calls[1].prompt.starts_with("[넘겨받은 일]") && calls[1].prompt.contains("사용량 한도에 닿았어요"));
    assert!(engines::resting(&d.app, "claude").is_some_and(|t| t > now() + 7000.0));
}

#[test]
fn when_every_ai_is_limited_the_job_waits_and_goes_on() {
    let d = open(json!({}));
    let tries = Arc::new(Mutex::new(0));
    let t = tries.clone();
    d.fakes.add("claude", move |_, _, _| {
        *t.lock() += 1;
        if *t.lock() == 1 {
            Outcome::failed(Fail::Limit, "limit reached")
        } else {
            done("요약: 끝까지 했어요")
        }
    });
    let id = d.add("보고서");
    d.start();
    let why = d.app.store.wait_for(5.0, || desk(&d.app).wait_of(id)).unwrap();
    assert!(why.starts_with("한도가 풀리면 시작 · "), "{why}");
    assert!(d.notes(id).contains("사용 한도에 닿아 멈췄어요"));
    let calls = d.fakes.calls();
    queue::pause(&d.app, false); // 계속 누르면 쉬던 것도 바로 다시 한다
    d.until(id, "done");
    let again = &d.fakes.calls()[1];
    assert!(again.resume.is_some() && calls[0].resume.is_none(), "같은 대화를 잇는다");
    assert!(again.prompt.contains("사용 한도 때문에 멈췄던 일이다"));
}

#[test]
fn words_for_a_running_job_wait_for_its_end() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, stop| if req.resume.is_some() { done("요약: 표를 넣었어요") } else { hold(stop, 0.3, "요약: 처음 결과") });
    let id = d.add("보고서");
    d.start();
    d.app.store.wait_for(5.0, || (!d.fakes.calls().is_empty()).then_some(())).unwrap();
    say(&d.app, id, "표도 넣어 줘", "app").unwrap();
    d.app.store.wait_for(10.0, || d.app.store.job(id).filter(|j| j.s("summary") == "표를 넣었어요")).expect("이어서 하지 않았다");
    let again = &d.fakes.calls()[1];
    assert!(again.prompt.starts_with("[이어서 시키는 말]\n표도 넣어 줘") && again.prompt.contains("[앞서 끝낸 결과"));
    assert_eq!(d.app.store.job(id).unwrap().v("plan")[2]["followup"], 1);
}

#[test]
fn a_job_cut_by_a_restart_goes_on() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 마저 했어요"));
    let id = d.add("하던 일");
    d.app.store.update_job(id, json!({"status": "running", "session_id": "s-1", "engine": "claude"}));
    d.app.store.recover();
    d.start();
    d.until(id, "done");
    let c = &d.fakes.calls()[0];
    assert_eq!(c.resume.as_deref(), Some("s-1"));
    assert!(c.prompt.contains(crate::store::RECOVER_AGAIN));
}

#[test]
fn a_failed_job_can_be_tried_again() {
    let d = open(json!({}));
    let tries = Arc::new(Mutex::new(0));
    let t = tries.clone();
    d.fakes.add("claude", move |_, _, _| {
        *t.lock() += 1;
        if *t.lock() == 1 {
            Outcome { text: "파일이 없어요".into(), ..Outcome::failed(Fail::Other, "exit 1") }
        } else {
            done("요약: 됐어요")
        }
    });
    let id = d.add("보고서");
    d.start();
    let j = d.until(id, "failed");
    assert_eq!(j.s("error"), "작업이 끝까지 가지 못했어요. (파일이 없어요)");
    assert!(retry(&d.app, id).is_ok());
    d.until(id, "done");
    assert_eq!(retry(&d.app, id).unwrap_err(), "멈춘 일만 다시 할 수 있어요.");
}

#[test]
fn missions_run_in_order_and_a_review_sends_one_fix_back() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, _| {
        if req.prompt.contains("다른 AI(Codex)가 네 결과를 검토하고") {
            done("요약: 날짜를 고쳤어요")
        } else {
            done("요약: 몫을 했어요")
        }
    });
    d.fakes.add("codex", |_, _, _| done("판정: 고칠 것 있음\n고칠 것: 날짜가 틀려요\n요약: 한 곳"));
    let id = d.add("큰 일");
    let list = missions::read(&json!([{"title": "자료 모으기"}, {"title": "표 만들기", "after": [1]}, {"title": "모아 쓰기"}]));
    missions::split(&d.app, id, &list, true);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(j.s("summary"), "날짜를 고쳤어요 · Codex 검토를 반영함");
    let calls = d.fakes.calls();
    let order: Vec<(&str, i64)> = calls.iter().map(|c| (c.engine.as_str(), c.job - id)).collect();
    assert_eq!(order, [("claude", 1), ("claude", 2), ("claude", 3), ("codex", 4), ("claude", 3)]);
    assert!(calls[2].prompt.contains("너는 마지막 미션이다") && calls[2].prompt.contains("[바통]"));
    assert_eq!(j.json("council")["review"]["fix"], "d");
}

//! 일 돌리기를 가짜 AI 로 끝까지 돌려 본다.
use super::fake::{done, hold, Fakes};
use super::*;
use crate::app::App;
use crate::engines::{self, Event, Fail, Outcome};
use crate::http::{self, Peer, Reply, Rq};
use crate::permissions::levels::Level;
use crate::store::NewJob;
use crate::temp;
use axum::http::HeaderMap;
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::Arc;

pub(super) struct Desk {
    pub app: A,
    pub fakes: Arc<Fakes>,
    _rt: tokio::runtime::Runtime,
}

pub(super) fn open(cfg: Value) -> Desk {
    let dir = temp::data("work");
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let mut c = json!({"work_dir": dir.join("work").to_string_lossy(), "ram_gate": false, "lang": "ko"});
    for (k, v) in cfg.as_object().into_iter().flatten() {
        c[k] = v.clone();
    }
    std::fs::write(dir.join("config.json"), c.to_string()).unwrap();
    crate::conf::use_data(&dir); // 앞 시험이 남긴 스레드가 그사이 읽어 둔 기본값을 버린다
    on()
}

fn on() -> Desk {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::new(rt.handle().clone()).unwrap();
    let fakes = app.of::<Fakes>();
    Desk { app, fakes, _rt: rt }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.app.stop();
        kick(&self.app);
    }
}

impl Desk {
    pub fn add(&self, title: &str) -> i64 {
        self.app.store.add_job(NewJob {
            raw: title.into(),
            title: title.into(),
            cat: "작업실".into(),
            status: "queued".into(),
            plan: json!([{"t": "읽기", "s": "w"}, {"t": "쓰기", "s": "w"}]),
            ..Default::default()
        })
    }

    pub fn start(&self) {
        queue::start(&self.app);
    }

    /// 껐다가 같은 자료로 다시 켠다.
    pub fn reopen(self) -> Desk {
        self.app.stop();
        let off = self.app.store.wait_for(10.0, || running(&self.app).is_empty().then_some(()));
        assert!(off.is_some(), "꺼지지 않는다: {:?}", running(&self.app));
        drop(self);
        let d = on();
        d.app.store.recover();
        d
    }

    pub fn status(&self, id: i64) -> String {
        self.app.store.job(id).unwrap().s("status").to_string()
    }

    /// 그 상태가 될 때까지 기다린다. 끝난 일이면 자리를 비울 때까지.
    pub fn until(&self, id: i64, status: &str) -> Row {
        let left = || !["done", "failed", "canceled"].contains(&status) || !running(&self.app).contains(&id);
        let got = self.app.store.wait_for(10.0, || self.app.store.job(id).filter(|j| j.s("status") == status && left()));
        got.unwrap_or_else(|| {
            let j = self.app.store.job(id).unwrap();
            panic!("일 {id} 이 {status} 가 되지 않았다: {} {} {}", j.s("status"), j.s("error"), j.v("notes"))
        })
    }

    /// 화면이 보내는 것처럼 부른다. (상태 번호, 답)
    pub fn ask(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let from = Peer::Phone("시험".into());
        let raw = if body.is_null() { String::new() } else { body.to_string() };
        let mut heads = HeaderMap::new();
        heads.insert("host", "127.0.0.1".parse().unwrap());
        heads.insert("content-type", "application/json".parse().unwrap());
        match http::handle(&self.app, Rq::new(method, path, heads, raw.into(), from)) {
            Reply::Json(v) => (200, v),
            Reply::Code(code, v) => (code, v),
            _ => panic!("JSON 이 아닌 답"),
        }
    }

    pub fn notes(&self, id: i64) -> String {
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
    let thread = crate::threads::open(&d.app.store, None, "둘");
    crate::threads::attach(&d.app.store, "job", b, thread);
    d.start();
    d.until(a, "running");
    let why = d.app.store.wait_for(5.0, || waits::of(&d.app.store, b));
    assert_eq!(why.as_deref(), Some("앞의 일이 끝나면 시작"));
    let index = d.ask("GET", "/desktop", Value::Null).1;
    let row = index["items"].as_array().unwrap().iter().find(|r| r["job"] == b).unwrap();
    assert_eq!(row["sub"], "앞의 일이 끝나면 시작", "화면의 줄도 까닭을 말한다");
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
    assert_eq!(j.v("pick")["why"], "Claude가 한도에 도달해 Codex가 이어받았어요.");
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
    let why = d.app.store.wait_for(5.0, || waits::of(&d.app.store, id)).unwrap();
    assert!(why.starts_with("한도가 풀리면 시작 · "), "{why}");
    assert!(d.notes(id).contains("사용 한도에 도달해 멈췄어요"));
    let calls = d.fakes.calls();
    queue::pause(&d.app, false); // 계속 누르면 쉬던 것도 바로 다시 한다
    d.until(id, "done");
    let again = &d.fakes.calls()[1];
    assert!(again.resume.is_some() && calls[0].resume.is_none(), "같은 대화를 잇는다");
    assert!(again.prompt.contains("사용 한도 때문에 멈췄던 일이다"));
}

#[test]
fn a_thread_says_when_its_limited_job_goes_on() {
    let d = open(json!({}));
    let notice = "You've hit your 5-hour limit · resets soon";
    d.fakes.add("claude", move |_, _, _| Outcome { text: notice.into(), ..Outcome::failed(Fail::Limit, notice) });
    let s = &d.app.store;
    let id = d.add("보고서");
    let thread = crate::threads::open(s, None, "보고서");
    crate::threads::attach(s, "job", id, thread);
    d.start();
    let why = s.wait_for(5.0, || waits::of(s, id)).unwrap();
    assert!(why.starts_with("한도가 풀리면 시작 · "), "{why}");
    let row = d.ask("GET", "/threads", Value::Null).1["threads"][0].take();
    assert_eq!(row["sub"], why);
    let seen = d.ask("GET", &format!("/threads/{thread}"), Value::Null).1;
    let line = seen["items"].as_array().unwrap().iter().find(|i| i["kind"] == "job").unwrap();
    assert_eq!(line["now"], why);
    assert_eq!(s.job(id).unwrap().v("result_text"), &Value::Null, "한도 안내는 한 일이 아니다");
}

#[test]
fn a_limit_of_one_model_moves_on_with_another_of_the_same_ai() {
    let d = open(json!({}));
    d.fakes.add_with("claude", &["fable", "opus"], |req, _, _| match req.model.as_str() {
        "fable" => Outcome::failed(Fail::Limit, "You've hit your Fable limit"),
        _ => done("요약: 이어서 했어요"),
    });
    let id = d.add("보고서");
    d.start();
    let j = d.until(id, "done");
    assert_eq!((j.s("engine"), j.s("model")), ("claude", "opus"));
    assert_eq!(j.json("handoff")["route"], "fresh");
    assert!(d.notes(id).contains("새 대화"));
    let calls = d.fakes.calls();
    assert_eq!(calls.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["fable", "opus"]);
    assert!(calls[1].resume.is_none() && calls[1].prompt.starts_with("[넘겨받은 일]"), "다른 모델은 새 대화로 받는다");
    assert!(d.notes(id).contains("한도가 다 돼서") && engines::resting(&d.app, "claude").is_none());
}

#[test]
fn a_talk_brought_from_outside_goes_on_as_a_branch_and_a_lost_one_starts_anew() {
    let d = open(json!({}));
    let seen = Arc::new(Mutex::new(Vec::<(Option<String>, bool)>::new()));
    let log = seen.clone();
    d.fakes.add("claude", move |req, on, _| {
        log.lock().push((req.resume.clone(), req.fork));
        match req.resume.as_deref() {
            Some("gone") => return Outcome::failed(Fail::Other, "No conversation found with session ID: gone"),
            Some("outside") => on(Event::Session("branch".into())),
            _ => {}
        }
        done("요약: 이어서 했어요")
    });
    let brought = |sid: &str| {
        let id = d.add("가져온 대화");
        d.app.store.update_job(id, json!({"status": "done", "engine": "claude", "session_id": sid, "result_text": "사람: 표를 그려 줘"}));
        say(&d.app, id, "이어서 해 줘").unwrap();
        id
    };
    let (one, lost) = (brought("outside"), brought("gone"));
    d.start();
    assert_eq!(d.until(one, "done").s("session_id"), "branch");
    d.until(lost, "done");
    let calls = d.fakes.calls();
    let last = calls.iter().rfind(|c| c.job == lost).unwrap();
    assert!(last.resume.is_none() && last.prompt.contains("사람: 표를 그려 줘") && d.notes(lost).contains("다시 열지 못해"));
    say(&d.app, one, "하나 더").unwrap();
    d.app.store.wait_for(10.0, || seen.lock().contains(&(Some("branch".into()), false)).then_some(())).expect("두 번째부터는 제 대화를 그대로 잇는다");
    assert!(seen.lock().contains(&(Some("outside".into()), true)));
}

#[test]
fn words_for_a_running_job_wait_for_its_end() {
    let d = open(json!({}));
    d.fakes.add("claude", |req, _, stop| if req.resume.is_some() { done("요약: 표를 넣었어요") } else { hold(stop, 0.3, "요약: 처음 결과") });
    let id = d.add("보고서");
    d.start();
    d.app.store.wait_for(5.0, || (!d.fakes.calls().is_empty()).then_some(())).unwrap();
    say(&d.app, id, "표도 넣어 줘").unwrap();
    d.app.store.wait_for(10.0, || d.app.store.job(id).filter(|j| j.s("summary") == "표를 넣었어요")).expect("이어서 하지 않았다");
    let again = &d.fakes.calls()[1];
    assert!(again.prompt.starts_with("[이어서 시키는 말]\n표도 넣어 줘") && again.prompt.contains("[앞서 끝낸 결과"));
    assert_eq!(d.app.store.job(id).unwrap().v("plan")[2]["followup"], 1);
}

#[test]
fn a_new_line_on_finished_work_brings_its_own_ai_and_level() {
    let d = open(json!({}));
    for name in ["claude", "codex"] {
        d.fakes.add(name, |_, _, _| done("요약: 했어요"));
    }
    let (id, s) = (d.add("보고서"), &d.app.store);
    s.set(&format!("reqperm:job:{id}"), "auto");
    d.start();
    d.until(id, "done");
    let level = || d.ask("GET", &format!("/permissions/of?job={id}"), Value::Null).1["level"].clone();
    let shown = || d.ask("GET", &format!("/jobs/{id}"), Value::Null).1["job"]["requestContext"]["permission"].clone();
    let go = |once: &Once<'_>| {
        assert!(follow(&d.app, &s.job(id).unwrap(), "표도 넣어 줘", once));
        d.until(id, "done");
    };
    assert_eq!(shown(), "auto");
    go(&Once { want: Some("codex"), effort: None, level: Some(Level::Read), by_job: false, lead: "" });
    let last = d.fakes.calls().pop().unwrap();
    assert_eq!((last.engine.as_str(), level(), shown()), ("codex", json!("read"), json!("read")));
    assert!(last.resume.is_none() && last.prompt.contains("[이어서 시키는 말]\n표도 넣어 줘"), "다른 AI 는 새 대화로 받는다");
    go(&Once::default());
    assert_eq!((level(), shown()), (json!("basic"), Value::Null), "고르지 않은 말은 앞 말의 단계를 물려받지 않는다");
}

#[test]
fn a_job_cannot_widen_itself_through_another() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    let (id, s) = (d.add("넓은 일"), &d.app.store);
    d.start();
    d.until(id, "done");
    let level = || crate::permissions::round::of(s, id).and_then(|r| r.0);
    crate::permissions::round::open(s, id, Some(Level::Super));
    assert!(follow(&d.app, &s.job(id).unwrap(), "다 지워 줘", &Once { by_job: true, ..Default::default() }));
    assert_eq!(level(), Some(Level::Basic), "기본 단계를 넘지 못한다");
    d.until(id, "done");
    crate::permissions::round::open(s, id, Some(Level::Read));
    assert!(follow(&d.app, &s.job(id).unwrap(), "고쳐 줘", &Once { by_job: true, ..Default::default() }));
    assert_eq!(level(), Some(Level::Read), "사람이 좁혀 둔 것은 그대로");
}

#[test]
fn words_that_change_the_work_change_its_name() {
    let d = open(json!({}));
    d.fakes.add("claude", |c, _, _| {
        done(if c.resume.is_some() { "요약: 넣었어요\n제목: 고른 시안 넣기" } else { "요약: 만들었어요\n제목: 딴 이름" })
    });
    let id = d.add("시안 만들기");
    d.start();
    assert_eq!(d.until(id, "done").s("title"), "시안 만들기", "처음 맡긴 일은 이름을 바꾸지 않는다");
    say(&d.app, id, "둘째 시안을 실제로 넣어 줘").unwrap();
    let named = d.app.store.wait_for(10.0, || d.app.store.job(id).filter(|j| j.s("title") == "고른 시안 넣기" && j.s("status") == "done"));
    assert!(named.is_some(), "{}", d.app.store.job(id).unwrap().s("title"));
    assert!(d.notes(id).contains("이름을 바꿨어요: 시안 만들기 → 고른 시안 넣기"));
    let calls = d.fakes.calls();
    assert!(!calls[0].prompt.contains("[일 이름]") && calls[1].prompt.contains("지금 일 이름은 '시안 만들기'이다"));
    let rounds = d.app.store.get(crate::state::ROUNDS);
    assert_eq!(rounds[id.to_string()].as_array().map(Vec::len), Some(1), "이어 시킨 때부터 걸린 시간을 센다: {rounds}");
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
fn a_job_that_never_reached_the_ai_starts_again_by_itself() {
    let d = open(json!({}));
    let tries = Arc::new(Mutex::new(0));
    let t = tries.clone();
    d.fakes.add("claude", move |_, _, _| {
        *t.lock() += 1;
        match *t.lock() {
            1 => Outcome { fail: Some(Fail::Down), ..Default::default() },
            _ => done("요약: 했어요"),
        }
    });
    let id = d.add("보고서");
    d.start();
    d.until(id, "failed");
    let key = format!("execution:{id}");
    let rec = d.app.store.wait_for(5.0, || Some(d.app.store.get(&key)).filter(|r| r["state"] == "retrying")).expect("다시 할 때를 적는다");
    // 저장소와 JSON 을 오가면 소수 끝자리가 달라질 수 있다
    assert!((num(&rec["finished"]) - d.app.store.job(id).unwrap().f("finished")).abs() < 0.001);
    d.app.store.set(&key, json!({"state": "retrying", "attempts": 0, "retry_at": now() - 1.0}));
    kick(&d.app);
    d.until(id, "done");
    assert!(d.app.store.get(&key).is_null(), "끝까지 갔으면 잊는다");
    assert_eq!(*tries.lock(), 2);
}

#[test]
fn a_job_cut_off_in_the_middle_waits_for_the_connection() {
    let d = open(json!({}));
    let cut = d.fakes.cut.clone();
    d.fakes.add("claude", move |req, on, _| {
        if req.resume.is_some() {
            return done("요약: 마저 했어요");
        }
        on(Event::Text("[단계 1] 자료를 읽었어요".into()));
        *cut.lock() = true;
        Outcome::failed(Fail::Other, "exit 1")
    });
    d.fakes.add("codex", |_, _, _| done("요약: 넘겨받았어요"));
    let id = d.add("보고서");
    d.start();
    d.until(id, "failed");
    let j = d.app.store.job(id).unwrap();
    assert_eq!(j.s("error"), "인터넷이 끊겨 Claude 에 연결하지 못했어요. 인터넷을 확인하고 다시 해 주세요.");
    assert_eq!(d.fakes.calls().len(), 1, "다른 AI 에게 넘기지 않는다");
    *d.fakes.cut.lock() = false;
    followup::retry(&d.app, id).unwrap();
    kick(&d.app);
    d.until(id, "done");
    let again = &d.fakes.calls()[1];
    assert!(again.engine == "claude" && again.resume.is_some(), "하던 대화를 잇는다: {again:?}");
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

#[test]
fn new_settings_reach_a_running_job() {
    // 고른 AI 를 쓸 수 있는지는 진짜 엔진이 답한다
    let bin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fake_claude.py");
    let d = open(json!({"engines": {"claude": {"bin": bin, "models": ["opus", "sonnet"]}}}));
    d.fakes.add_with("claude", &["opus", "sonnet"], |req, _, stop| if req.model == "sonnet" { done("요약: 됐어요") } else { hold(stop, 20.0, "") });
    let id = d.add("보고서");
    d.start();
    d.app.store.wait_for(5.0, || (!d.fakes.calls().is_empty()).then_some(())).unwrap();
    let set = |engine: &str, model: &str| d.ask("POST", &format!("/jobs/{id}/config"), json!({"engine": engine, "model": model}));
    assert_eq!(set("nope", "").1["error"], "없는 AI예요.");
    assert_eq!(set("claude", "sonnet").0, 200);
    let j = d.until(id, "done");
    assert_eq!((j.s("want"), j.s("model"), d.fakes.calls().len()), ("claude:sonnet", "sonnet", 2));
    assert_eq!(set("claude", "opus").1["error"], "끝난 일은 다시 하기로만 바꿀 수 있어요.");
}

#[test]
fn a_family_name_and_an_effort_make_one_model() {
    // Gemini 는 화면에서 이름과 노력을 따로 고른다
    let bin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fake_claude.py");
    let models = ["g-neon-high", "g-neon-low", "g-carbon-medium"];
    let d = open(json!({"engines": {"gemini": {"bin": bin, "models": models}}}));
    d.fakes.add_with("gemini", &models, |_, _, _| done("요약: 됐어요"));
    let id = d.add("보고서");
    let set = |model: &str, effort: &str| {
        let (code, _) = d.ask("POST", &format!("/jobs/{id}/config"), json!({"engine": "gemini", "model": model, "effort": effort}));
        (code, d.app.store.job(id).unwrap().s("want").to_string())
    };
    assert_eq!(set("g-neon", "low"), (200, "gemini:g-neon-low".into()));
    assert_eq!(set("g-carbon", ""), (200, "gemini:g-carbon-medium".into()));
    assert_eq!(set("g-neon-high", ""), (200, "gemini:g-neon-high".into()));
    assert_eq!(set("g-neon", "max"), (200, "gemini:g-neon-high".into()), "그 이름에 없는 노력이면 바로 아래 것");
    assert_eq!(set("g-neon", "엉뚱").0, 400);
    assert_eq!(set("nope", "").0, 400);
}

#[test]
fn the_screen_gets_answers_it_can_read() {
    let d = open(json!({}));
    d.fakes.add("claude", |_, _, _| done("요약: 했어요"));
    let id = d.add("보고서");
    d.app.store.set("reqperm:job:1", "auto");
    let ask = |method: &str, path: &str, body: Value| d.ask(method, path, body);
    assert_eq!(ask("POST", "/worker", json!({"action": "pause"})), (200, json!({"worker": "paused"})));
    d.start();
    let waits = d.app.store.wait_for(5.0, || Some(ask("GET", &format!("/jobs/{id}"), Value::Null).1).filter(|r| r["job"]["wait_why"].is_string()));
    let job = waits.unwrap()["job"].take();
    assert_eq!((&job["wait_why"], &job["requestContext"]), (&json!("멈춤이 풀리면 시작"), &json!({"permission": "auto"})));
    ask("POST", "/worker", json!({"action": "resume"}));
    d.until(id, "done");
    let (_, r) = ask("GET", &format!("/jobs/{id}?desktop=1"), Value::Null);
    assert_eq!((&r["job"]["result"]["summary"], &r["job"]["runs"][0]["kind"]), (&json!("했어요"), &json!("work")));
    assert_eq!(ask("POST", &format!("/jobs/{id}/cancel"), json!({})), (409, json!({"ok": false, "error": "지금은 취소할 수 없어요."})));
    assert_eq!(ask("POST", &format!("/jobs/{id}/rate"), json!({"rate": 1})), (200, json!({"ok": true, "rate": 1})));
    assert_eq!(ask("GET", "/jobs/999", Value::Null).0, 404);
}

#[test]
fn delegation_survives_a_restart_between_durable_finish_and_callback() {
    let d = open(json!({"verify":{"off":true}}));
    let id = d.add("모아서 보고해 줘");
    let t = crate::threads::open(&d.app.store, None, "보고서");
    crate::threads::attach(&d.app.store, "job", id, t);
    // 종료 직후 콜백보다 먼저 본체가 내려간 상황.
    let fin = crate::store::Finish { text: Some("맡기기: 통계를 모아 줘".into()), ..Default::default() };
    assert!(d.app.store.finish_job(id, fin.clone()));
    let d = d.reopen();
    let tick = || (crate::agents::PIECE.tick)(&d.app);
    tick();
    let s = &d.app.store;
    let j = s.job(id).unwrap();
    (crate::agents::PIECE.finished)(&d.app, &j, &fin);
    let child = int(&s.get(&format!("left:{id}"))["kids"][0]["job"]);
    assert!(child > id);
    assert_eq!(s.n("SELECT COUNT(*) FROM jobs", []), 2);
    let ids = Arc::new(Mutex::new(vec![]));
    let got = ids.clone();
    d.fakes.add("claude", move |req, _, _| {
        got.lock().push(req.job.unwrap_or_default());
        if req.job == Some(id) {
            assert!(req.prompt.contains("표의 값은 1234"));
            done("종합 완료")
        } else {
            done("표의 값은 1234")
        }
    });
    d.start();
    d.until(child, "done");
    tick();
    tick();
    d.until(id, "done");
    assert_eq!(*ids.lock(), [child, id]);
    let d = d.reopen();
    (crate::agents::PIECE.tick)(&d.app);
    assert_eq!(d.status(id), "done");
    assert!(d.app.store.get(&format!("left:{id}")).is_null());
}

#[test]
fn a_summary_waits_until_a_real_queue_finishes_the_new_child() {
    let d = open(json!({"perm_level":"auto","verify":{"off":true}}));
    let weak = Arc::downgrade(&d.app);
    let trace = Arc::new(Mutex::new(Vec::<(i64, i64)>::new()));
    let stamp = trace.clone();
    d.app.store.finish_post.write().push(Arc::new(move |s: &crate::store::Store, id, fin: &crate::store::Finish| {
        if let (Some(a), Some(j)) = (weak.upgrade(), s.job(id)) {
            (crate::agents::PIECE.finished)(&a, &j, fin);
            let kid = int(&s.get(&format!("left:{id}"))["kids"][0]["job"]);
            stamp.lock().push((id, kid));
        }
    }));
    let seq = Arc::new(Mutex::new(Vec::<i64>::new()));
    let logged = seq.clone();
    d.fakes.add("claude", move |req, _, _| {
        let mut calls = logged.lock();
        calls.push(req.job.unwrap_or(0));
        match calls.len() {
            1 => done("자료를 모으고 있어요.\n맡기기: 자료 정리해 줘 | 검토"),
            2 => done("정리한 자료를 보냅니다.\n요약: 표를 만들었어요."),
            _ => done("종합을 마쳤어요.\n요약: 종합을 마쳤어요."),
        }
    });
    let top = d.add("최종 보고서 작성");
    let t = crate::threads::open(&d.app.store, None, "작업");
    crate::threads::attach(&d.app.store, "job", top, t);
    d.start();
    d.until(top, "done");
    let first = trace.lock().first().copied().unwrap();
    assert_eq!(first.0, top);
    assert_ne!(first.1, top);
    d.until(first.1, "done");
    for _ in 0..3 {
        (crate::agents::PIECE.tick)(&d.app);
    }
    d.until(top, "done");
    assert_eq!(*seq.lock(), [top, first.1, top]);
    assert!(d.app.store.get(&format!("left:{top}")).is_null());
    assert_eq!(d.fakes.calls().last().unwrap().prompt.matches("정리한 자료를 보냅니다.").count(), 1);
}

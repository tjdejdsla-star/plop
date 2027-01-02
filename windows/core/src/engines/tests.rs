//! 가짜 AI(server/tests/fake_claude.py)로 엔진을 끝까지 돌려 본다.
use super::agy::Agy;
use super::claude::Claude;
use super::codex::Codex;
use super::local::Local;
use super::*;
use crate::app::App;
use crate::store::{memory_store, shared_store};
use crate::temp;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Instant;

/// 시험이 함께 쓰는 plop 하나.
pub fn app() -> &'static A {
    temp::shared_data("engines");
    &SHARED.1
}

/// 다른 시험과 나눠 쓰지 않는 plop. 저장소와 조각의 기억(켜 둔 자리 등)이 따로다.
pub fn own_app() -> A {
    temp::shared_data("engines");
    App::with(SHARED.0.handle().clone(), memory_store())
}

static SHARED: LazyLock<(tokio::runtime::Runtime, A)> = LazyLock::new(|| {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::with(rt.handle().clone(), shared_store());
    (rt, app)
});

/// 시험마다 쓰는 빈 폴더.
pub use temp::folder as room;

/// 가짜 AI 의 자리: 여기의 fakes 폴더, 없으면 Mac 판의 시험 폴더.
pub fn fake(name: &str) -> String {
    let core = Path::new(env!("CARGO_MANIFEST_DIR"));
    let py = [core.join("src/engines/fakes").join(name), core.join("../../server/tests").join(name)].into_iter().find(|p| p.is_file()).unwrap();
    if cfg!(not(windows)) {
        return py.to_string_lossy().into_owned();
    }
    // 윈도우는 .py 를 바로 켜지 못해 .cmd 로 감싼다
    let cmd = room("fake").join("fake.cmd");
    std::fs::write(&cmd, format!("@set PYTHONUTF8=1\r\n@python \"{}\" %*\r\n", py.display())).unwrap();
    cmd.to_string_lossy().into_owned()
}

/// 돌리고 (사건들, 끝)을 준다.
pub fn play(e: &dyn Engine, req: Req, stop: &Stop) -> (Vec<Event>, Outcome) {
    let mut seen = vec![];
    let out = e.run(app(), &req, &mut |ev| seen.push(ev), stop);
    (seen, out)
}

/// 한 번 켜고 끝나는 길. 켜 두는 길은 warm.rs 에서 본다.
fn claude() -> Claude {
    Claude::new("claude", json!({"bin": fake("fake_claude.py"), "warm": false}))
}

fn ask(role: Role, tools: Tools, prompt: &str) -> Req {
    Req { tools, cwd: room("work"), stream: role == Role::Talk, limit: Duration::from_secs(20), ..Req::new(role, prompt) }
}

fn deltas(seen: &[Event]) -> String {
    seen.iter().filter_map(|e| if let Event::Delta(t) = e { Some(t.as_str()) } else { None }).collect()
}

/// 이 번호의 프로그램이 아직 있나.
#[cfg(unix)]
fn alive(pid: &str) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).unwrap_or_default();
    !stat.is_empty() && !stat.contains(") Z ")
}

#[test]
fn a_talk_comes_letter_by_letter() {
    let (seen, out) = play(&claude(), ask(Role::Talk, Tools::Read, "안녕하세요"), &Stop::default());
    assert!(out.ok(), "{out:?}");
    assert_eq!(out.text, "바로 답합니다: 안녕하세요");
    assert_eq!(deltas(&seen), out.text);
    assert_eq!(out.session.as_deref(), Some("talk-sess-1"));
    assert!(matches!(&seen[0], Event::Session(s) if s == "talk-sess-1"));
    assert_eq!((int(&out.usage["output_tokens"]), int(&out.usage["cache_read"])), (200, 3000));
}

#[test]
fn a_talk_goes_on_where_it_was() {
    let req = Req { resume: Some("talk-sess-1".into()), ..ask(Role::Talk, Tools::Read, "그리고요") };
    assert!(play(&claude(), req, &Stop::default()).1.text.starts_with("이어서 답합니다."));
}

#[test]
fn a_plan_comes_in_the_given_shape() {
    let req = Req { schema: Some(json!({"type": "object"})), ..ask(Role::Plan, Tools::None, "나눠 줘 <<<세탁소 가기, 우유 사기>>>") };
    let (_, out) = play(&claude(), req, &Stop::default());
    assert!(out.ok(), "{out:?}");
    assert_eq!(out.data.unwrap()["items"].as_array().unwrap().len(), 2);
}

#[test]
fn work_tells_its_steps_and_limits() {
    let (seen, out) = play(&claude(), ask(Role::Work, Tools::All, "[맡은 일] 정리하기"), &Stop::default());
    assert!(out.ok(), "{out:?}");
    assert!(seen.iter().any(|e| matches!(e, Event::Text(t) if t.contains("[단계 1]"))));
    assert!(seen.iter().any(|e| matches!(e, Event::Limit(v) if v["rate_limit_info"]["status"] == "allowed")));
}

#[test]
fn a_failure_says_why() {
    let limit = play(&claude(), ask(Role::Talk, Tools::Read, "[받은 말]한도"), &Stop::default()).1;
    assert_eq!(limit.fail, Some(Fail::Limit));
    assert!(limit.why.contains("5-hour limit") && !limit.unpaid());
    assert_eq!(play(&claude(), ask(Role::Work, Tools::All, "실패"), &Stop::default()).1.fail, Some(Fail::Other));
    let missing = Claude::new("claude", json!({"bin": "/no/such/claude"}));
    assert!(!missing.available());
    assert_eq!(play(&missing, ask(Role::Talk, Tools::Read, "안녕"), &Stop::default()).1.fail, Some(Fail::Down));
}

#[test]
fn stopping_ends_it_at_once() {
    let req = Req { env: vec![("FAKE_TALK_SLOW".into(), "30".into())], ..ask(Role::Talk, Tools::Read, "느린대화") };
    let stop = Stop::default();
    let hand = stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        hand.now();
    });
    let t = Instant::now();
    assert_eq!(play(&claude(), req, &stop).1.fail, Some(Fail::Stopped));
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[cfg(unix)]
#[test]
fn stopping_takes_its_children_too() {
    use std::os::unix::fs::PermissionsExt;
    let dir = room("child");
    let bin = dir.join("claude");
    std::fs::write(&bin, "#!/bin/sh\nsleep 60 &\necho $! > child\nwait\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let e = Claude::new("claude", json!({"bin": bin}));
    let stop = Stop::default();
    let (hand, note) = (stop.clone(), dir.join("child"));
    let killer = std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(5);
        while std::fs::read_to_string(&note).unwrap_or_default().trim().is_empty() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        hand.now();
        std::fs::read_to_string(&note).unwrap()
    });
    let out = play(&e, Req { cwd: dir, ..ask(Role::Work, Tools::All, "일") }, &stop).1;
    assert_eq!(out.fail, Some(Fail::Stopped));
    let pid = killer.join().unwrap();
    let end = Instant::now() + Duration::from_secs(3);
    while alive(&pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(&pid));
}

#[test]
fn a_late_answer_is_a_timeout() {
    let req = Req { env: vec![("FAKE_TALK_SLOW".into(), "30".into())], limit: Duration::from_millis(600), ..ask(Role::Talk, Tools::Read, "느린대화") };
    assert_eq!(play(&claude(), req, &Stop::default()).1.fail, Some(Fail::Timeout));
}

#[test]
fn a_tired_ai_rests_until_its_limit_opens() {
    let (a, e) = (app(), Claude::new("claude-rest", json!({})));
    let t = now();
    crate::usage::heard(a, "claude-rest", &json!({"rate_limit_info": {"status": "rejected", "resetsAt": t + 900.0, "rateLimitType": "five_hour"}}));
    let out = Outcome::failed(Fail::Limit, "You've hit your 5-hour limit");
    assert!((limited(a, &e, "", &out) - (t + 960.0)).abs() < 2.0);
    assert!(resting(a, "claude-rest").is_some());
    wake(a, Some("claude-rest"));
    assert_eq!(resting(a, "claude-rest"), None);
}

#[test]
fn a_quiet_run_still_writes_down_the_limit_notice() {
    let (a, e) = (app(), Claude::new("claude-quiet", json!({"bin": fake("fake_claude.py"), "warm": false})));
    assert!(quiet(a, &e, &ask(Role::Work, Tools::All, "[맡은 일] 정리하기")).ok());
    assert_eq!(crate::usage::limit(a, "five", "claude-quiet")["pct"], 37);
    let stopped = quiet(a, &e, &ask(Role::Work, Tools::All, "[맡은 일] 한도시험"));
    assert_eq!(stopped.fail, Some(Fail::Limit));
    assert!(resting(a, "claude-quiet").is_some());
}

#[test]
fn a_quiet_run_is_written_once_under_what_it_was_for() {
    let (a, e) = (app(), Claude::new("claude-gate", json!({"bin": fake("fake_claude.py"), "warm": false})));
    let polish = Req { job: Some(7), schema: Some(json!({"type": "object"})), ..ask(Role::Plan, Tools::None, "다듬어 줘 <<<보고>>>") };
    assert!(quiet(a, &e, &polish).ok());
    assert!(quiet(a, &e, &Req { job: None, ..polish.clone() }).ok());
    assert!(quiet(a, &e, &Req { job: None, kind: "memo", ..polish }).ok());
    let told: Vec<_> = a
        .store
        .q("SELECT job_id, kind FROM runs WHERE engine='claude-gate' ORDER BY id", [])
        .iter()
        .map(|r| (r.i("job_id"), r.s("kind").to_string()))
        .collect();
    assert_eq!(told, [(7, "gate".to_string()), (0, "plan".to_string()), (0, "memo".to_string())]);
}

#[test]
fn a_limit_of_one_model_leaves_the_others() {
    let (a, e) = (app(), Claude::new("claude-fable", json!({})));
    let until = now() + 4000.0;
    crate::usage::heard(
        a,
        "claude-fable",
        &json!({"rate_limit_info": {"status": "rejected", "resetsAt": until, "rateLimitType": "seven_day_overage_included"}}),
    );
    limited(a, &e, "fable", &Outcome::failed(Fail::Limit, "You've hit your Fable limit · resets Dec 3 at 1am"));
    assert_eq!(resting(a, "claude-fable"), None);
    assert_eq!(resting_models(a, "claude-fable").iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["fable"]);
}

fn codex() -> Codex {
    Codex::new("codex", json!({"bin": fake("codex_server.py")}))
}

#[test]
fn codex_history_survives_missing_naming_support_without_repeating_the_turn() {
    let probe = |history: ThreadHistory| {
        let req = Req { history, ..ask(Role::Work, Tools::Read, "history-probe") };
        let (events, out) = play(&codex(), req, &Stop::default());
        assert!(out.ok(), "{out:?}");
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Session(_))).count(), usize::from(out.session.is_some()));
        (out.text, out.session)
    };
    assert_eq!(probe(ThreadHistory::TemporaryReview), ("들은 말: temporary".into(), None));
    assert_eq!(probe(ThreadHistory::Named("플롭 · 진동".into())), ("들은 말: 플롭 · 진동".into(), Some("thread-1".into())));
    assert_eq!(probe(ThreadHistory::Named("unsupported".into())), ("들은 말: kept".into(), Some("thread-1".into())));
}

#[test]
fn codex_talks_and_counts_only_this_turn() {
    let (seen, out) = play(&codex(), ask(Role::Talk, Tools::Read, "안녕하세요"), &Stop::default());
    assert!(out.ok(), "{out:?}");
    assert_eq!((out.text.as_str(), out.session.as_deref(), out.model.as_deref()), ("들은 말: 안녕하세요", Some("thread-1"), Some("gpt-fake")));
    assert_eq!(deltas(&seen), out.text);
    let again = play(&codex(), Req { resume: Some("thread-9".into()), ..ask(Role::Talk, Tools::Read, "그리고요") }, &Stop::default()).1;
    assert_eq!(again.session.as_deref(), Some("thread-9"));
    let branch = play(&codex(), Req { resume: Some("thread-9".into()), fork: true, ..ask(Role::Talk, Tools::Read, "그리고요") }, &Stop::default()).1;
    assert_eq!(branch.session.as_deref(), Some("thread-9-fork"), "밖에서 하던 대화는 갈래를 내어 잇는다");
    for o in [&out, &again] {
        assert_eq!((int(&o.usage["input_tokens"]), int(&o.usage["cache_read"]), int(&o.usage["output_tokens"])), (60, 40, 20));
    }
}

#[test]
fn a_picture_goes_with_the_words_in_the_way_each_ai_takes_it() {
    let at = room("pics").join("후보.jpg");
    std::fs::write(&at, b"\xff\xd8demo").unwrap();
    let req = Req { pics: vec![at.clone()], ..ask(Role::Plan, Tools::None, "골라 줘") };
    let echo = Claude::new("claude", json!({"bin": fake("claude_echo.py")}));
    let heard = parse(st(&parse(&play(&echo, req.clone(), &Stop::default()).1.text)["prompt"]));
    let parts = &heard["message"]["content"];
    assert_eq!((&parts[0]["source"]["media_type"], &parts[0]["source"]["data"]), (&json!("image/jpeg"), &json!("/9hkZW1v")));
    assert_eq!(parts[1]["text"], req.prompt);
    let out = play(&codex(), req.clone(), &Stop::default()).1;
    assert!(out.text.ends_with("후보.jpg"), "{}", out.text);
    let opened = agy::opened(&req);
    assert!(opened.tools == Tools::Read && opened.prompt.contains(&at.display().to_string()) && opened.prompt.ends_with("골라 줘"));
}

#[test]
fn codex_may_not_run_a_command_while_it_only_talks() {
    let (seen, out) = play(&codex(), ask(Role::Talk, Tools::Read, "명령을 해 봐"), &Stop::default());
    assert!(out.text.starts_with("명령: decline · ") && out.text.contains("읽고 찾기만"), "{}", out.text);
    assert!(seen.iter().any(|e| matches!(e, Event::ToolEnd { ok: false, .. })));
}

#[test]
fn an_answer_from_outside_the_files_is_not_used() {
    let turn = |tools, prompt: &str| heard(app(), &codex(), &ask(Role::Talk, tools, prompt), &mut |_| {});
    let out = turn(Tools::Files, "슬쩍 봐 줘");
    assert_eq!((out.text.as_str(), out.fail, out.why.as_str()), ("", Some(Fail::Other), indoors::WHY));
    assert!(turn(Tools::Files, "안녕하세요").ok() && turn(Tools::Read, "슬쩍 봐 줘").ok());
}

#[test]
fn codex_hears_why_it_was_refused() {
    let out = play(&codex(), ask(Role::Work, Tools::All, "명령을 해 봐"), &Stop::default()).1;
    assert!(out.text.starts_with("명령: decline · 방금 하려던 동작은 plop 이 허락하지 않았다. 까닭: ") && out.text.contains("지우"), "{}", out.text);
}

#[test]
fn codex_plans_in_the_given_shape_and_says_its_limit() {
    let plan = Req { schema: Some(json!({"type": "object"})), ..ask(Role::Plan, Tools::None, "나눠 줘") };
    assert_eq!(play(&codex(), plan, &Stop::default()).1.data, Some(json!({"items": []})));
    let out = play(&codex(), ask(Role::Work, Tools::All, "한도"), &Stop::default()).1;
    assert_eq!((out.fail, out.why.as_str()), (Some(Fail::Limit), "You've hit your usage limit."));
}

#[test]
fn codex_tells_its_quota_and_what_changed() {
    let q = codex().quota().unwrap();
    assert_eq!((q.plan.as_str(), q.account.as_str(), q.windows.len()), ("plus", "me@example.com", 2));
    let (seen, _) = play(&codex(), ask(Role::Talk, Tools::Read, "안녕"), &Stop::default());
    let limit = seen.iter().find_map(|e| if let Event::Limit(v) = e { Some(v) } else { None }).unwrap();
    assert_eq!(codex_windows(&limit["rateLimits"])[0].pct, 13.0);
}

#[test]
fn stopping_ends_codex_and_gemini_at_once() {
    let gemini = Agy::new("gemini", json!({"bin": fake("fake_agy.py"), "warm": false}));
    let slow: [(&dyn Engine, &str); 2] = [(&codex(), "느린 일"), (&gemini, "멈춰있기")];
    for (e, text) in slow {
        let (stop, t) = (Stop::default(), Instant::now());
        let hand = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            hand.now();
        });
        assert_eq!(play(e, ask(Role::Work, Tools::All, text), &stop).1.fail, Some(Fail::Stopped), "{}", e.name());
        assert!(t.elapsed() < Duration::from_secs(5), "{}", e.name());
    }
}

#[test]
fn gemini_talks_and_says_its_limit() {
    let gemini = Agy::new("gemini", json!({"bin": fake("fake_agy.py"), "warm": false}));
    let (seen, out) = play(&gemini, ask(Role::Talk, Tools::Read, "안녕하세요"), &Stop::default());
    assert!(out.ok() && !out.text.is_empty(), "{out:?}");
    // 윈도우의 가짜는 .cmd 라 글을 명령줄에 싣지 않는다
    let session = if cfg!(windows) { "agy-acp-1" } else { "agy-conv-1" };
    assert!(!deltas(&seen).is_empty() && out.session.as_deref() == Some(session));
    for (role, tools) in [(Role::Talk, Tools::Read), (Role::Work, Tools::All)] {
        assert_eq!(play(&gemini, ask(role, tools, "제미나이한도"), &Stop::default()).1.fail, Some(Fail::Limit));
    }
    assert_eq!(play(&gemini, ask(Role::Work, Tools::All, "한도글만"), &Stop::default()).1.fail, Some(Fail::Limit));
}

#[test]
fn gemini_takes_a_text_too_long_for_the_command_line_and_still_writes_nothing() {
    let gemini = Agy::new("gemini", json!({"bin": fake("fake_agy.py"), "warm": false}));
    let req = ask(Role::Talk, Tools::Read, &"긴 글 ".repeat(20_000));
    let cwd = req.cwd.clone();
    let (seen, out) = play(&gemini, req, &Stop::default());
    assert!(out.ok() && out.text.contains("쓰기를 거절당함"), "{out:?}");
    assert!(!deltas(&seen).is_empty() && std::fs::read_dir(cwd).unwrap().next().is_none());
}

/// 물을 때마다 다음 답을 주는 가짜 모델 서버. (주소, 받은 부탁들)
pub fn model_server(answers: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", door.local_addr().unwrap());
    let got = Arc::new(Mutex::new(vec![]));
    let told = got.clone();
    std::thread::spawn(move || {
        let mut answers = answers.into_iter();
        for s in door.incoming().flatten() {
            let mut r = BufReader::new(s);
            let mut lines = vec![];
            while !lines.last().is_some_and(|l: &String| l.trim().is_empty()) {
                let mut l = String::new();
                r.read_line(&mut l).unwrap();
                lines.push(l.to_lowercase());
            }
            let size = lines.iter().find_map(|l| l.strip_prefix("content-length:")).map_or(0, |n| n.trim().parse().unwrap());
            let mut body = vec![0; size];
            r.read_exact(&mut body).unwrap();
            let answer = if lines[0].starts_with("get") {
                json!({"data": [{"id": "tiny"}]}).to_string()
            } else {
                told.lock().push(parse(&String::from_utf8(body).unwrap()));
                format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": answers.next().unwrap()}]}))
            };
            let _ = write!(r.into_inner(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
        }
    });
    (base, got)
}

#[test]
fn a_local_model_reads_with_our_tools_but_never_a_secret() {
    let read =
        |i: i64, path: &str| json!({"index": i, "id": format!("c{i}"), "function": {"name": "read_file", "arguments": json!({"path": path}).to_string()}});
    let (base, got) =
        model_server(vec![json!({"tool_calls": [read(0, "memo.txt"), read(1, ".env")]}), json!({"content": "우유 사기예요."}), json!({"content": "네."})]);
    let local = Local::new("local", json!({"base_url": base}));
    let req = ask(Role::Talk, Tools::Read, "메모에 뭐가 있어?");
    std::fs::write(req.cwd.join("memo.txt"), "우유 사기").unwrap();
    std::fs::write(req.cwd.join(".env"), "KEY=1").unwrap();
    let (seen, out) = play(&local, req, &Stop::default());
    assert!(out.ok(), "{out:?}");
    assert_eq!((out.text.as_str(), deltas(&seen).as_str()), ("우유 사기예요.", "우유 사기예요."));
    let tools: Vec<String> = got.lock()[1]["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| st(&m["content"]).into()).collect();
    assert_eq!(tools, ["우유 사기", "비밀 파일로 보여서 읽지 않습니다."]);
    // 이어 하면 앞에서 나눈 말이 함께 간다
    play(&local, Req { resume: out.session, ..ask(Role::Talk, Tools::Read, "고마워") }, &Stop::default());
    assert!(got.lock()[2]["messages"].to_string().contains("메모에 뭐가 있어?"));
}

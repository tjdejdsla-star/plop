//! 가짜 AI(server/tests/fake_claude.py)로 엔진을 끝까지 돌려 본다.
use super::claude::Claude;
use super::*;
use crate::app::App;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Instant;

/// 시험이 함께 쓰는 plop 하나. 자료는 빈 임시 폴더에 둔다.
pub fn app() -> &'static A {
    &SHARED.1
}

/// 다른 시험과 나눠 쓰지 않는 plop. 저장소는 같고, 조각의 기억(켜 둔 자리 등)만 따로다.
pub fn own_app() -> A {
    App::new(SHARED.0.handle().clone()).unwrap()
}

static SHARED: LazyLock<(tokio::runtime::Runtime, A)> = LazyLock::new(|| {
    crate::conf::use_data(&room("data"));
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let app = App::new(rt.handle().clone()).unwrap();
    (rt, app)
});

/// 시험마다 쓰는 빈 폴더.
pub fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plop-engines-{name}-{}", token(8)));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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

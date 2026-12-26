use super::*;
use crate::engines::own_app;
use crate::permissions::services;
use crate::store::memory_store;
use crate::testing::Plop;

fn seen(s: &Store, rows: &[(&str, &'static str)]) {
    let rows: Vec<(String, &'static str)> = rows.iter().map(|(n, st)| (n.to_string(), *st)).collect();
    listed(s, Ok(&rows));
}

const CALENDAR: (&str, &str) = ("claude.ai Google Calendar", "ready");
const MAIL: (&str, &str) = ("claude.ai Gmail", "login");

#[test]
fn what_is_attached_is_read_from_the_list_of_the_ai() {
    crate::temp::shared_data("connectors");
    let s = memory_store();
    assert_eq!(status(&s)["items"][0]["state"], "unknown");
    assert_eq!(line(&s), "바깥 연결: 캘린더 아직 알아보지 않음, 메일 아직 알아보지 않음, 드라이브 아직 알아보지 않음");
    seen(&s, &[CALENDAR, MAIL, ("notes", "ready")]);
    let v = status(&s);
    let state: Vec<&str> = v["items"].as_array().unwrap().iter().map(|i| st(&i["state"])).collect();
    assert_eq!(state, ["on", "off", "off"], "로그인이 풀린 것은 이어진 것이 아니다");
    assert_eq!((&v["items"][0]["via"], &v["items"][0]["can"]), (&json!(["claude"]), &json!(["일정 보기", "일정 적기"])));
    assert!(st(&v["items"][1]["how"]).contains("커넥터에서 Gmail 을"));
    let tools = known::readers(&s, "calendar", "claude");
    assert!(tools.contains(&"mcp__claude_ai_Google_Calendar__list_events".to_string()));
    assert!(tools.iter().all(|t| services::reads(t)), "적는 도구는 열지 않는다");
    assert_eq!(others(&s, &tools), ["mcp__claude_ai_Gmail", "mcp__notes"]);
    listed(&s, Err("Claude Code 를 켜지 못했어요."));
    assert_eq!((status(&s)["error"].clone(), holders(&s, "calendar")), (json!("Claude Code 를 켜지 못했어요."), vec!["claude".to_string()]));
}

#[test]
fn real_tool_names_replace_guessed_ones() {
    crate::temp::shared_data("connectors");
    let s = memory_store();
    seen(&s, &[CALENDAR]);
    let real = ["mcp__claude_ai_Google_Calendar__find_events", "mcp__claude_ai_Google_Calendar__make_event", "mcp__school__get_calendar", "Read"];
    met(&s, "claude", &real.map(String::from), &[]);
    assert_eq!(known::readers(&s, "calendar", "claude"), ["mcp__claude_ai_Google_Calendar__find_events"], "이름만 비슷한 다른 연결은 넣지 않는다");
    seen(&s, &[CALENDAR]);
    assert_eq!(known::readers(&s, "calendar", "claude").len(), 1, "다시 알아봐도 진짜 이름을 지킨다");
    used(&s, "claude", "mcp__claude_ai_Google_Calendar__list_calendars");
    assert_eq!(known::readers(&s, "calendar", "claude").len(), 2);
    seen(&s, &[]);
    assert!(holders(&s, "calendar").is_empty(), "끊은 연결은 사라진다");
}

#[test]
fn a_connection_can_be_rested_from_the_screen() {
    crate::temp::data("connectors-off");
    let p = Plop::new();
    seen(p.store(), &[CALENDAR]);
    let v = p.call("POST", "/connectors", json!({"off": ["calendar", "bank"]})).unwrap();
    assert_eq!((&v["items"][0]["state"], &v["refreshing"]), (&json!("paused"), &json!(false)));
    assert_eq!(conf::get()["connectors"]["off"], json!(["calendar"]));
    assert!(holders(p.store(), "calendar").is_empty());
    assert_eq!(p.call("GET", "/calendar/free?days=3", json!({})).unwrap_err(), 409);
    assert_eq!(p.call("GET", "/calendar/free?days=30", json!({})).unwrap_err(), 400);
    let v = p.call("POST", "/connectors", json!({"off": []})).unwrap();
    assert_eq!(v["items"][0]["state"], "on");
    let brief = p.call("GET", "/state", json!({})).unwrap()["connectors"].clone();
    assert_eq!(brief[0], json!({"kind": "calendar", "label": "캘린더", "state": "on"}));
}

#[test]
fn a_question_opens_only_reading_and_a_change_becomes_a_job() {
    let app = &own_app();
    crate::temp::data("connectors-talk");
    seen(&app.store, &[CALENDAR, ("claude.ai Google Drive", "ready")]);
    let link = for_talk(app, "내일 일정 뭐 있어?", false).unwrap();
    assert!(link.opens("claude") && !link.opens("gemini"));
    assert!(link.tools.iter().all(|t| t.starts_with("mcp__claude_ai_Google_Calendar__") && services::reads(t)));
    assert!(link.note("claude").contains("이번에는 보기만 한다") && link.note("gemini").contains("지금은 확인할 수 없어요"));
    assert!(for_talk(app, "캘린더에 내일 3시 치과 넣어 줘", false).is_none(), "바꾸는 일은 허용 카드를 거친다");
    assert!(for_talk(app, "캘린더에 내일 3시 치과 넣어 줘", true).is_some_and(|l| l.tools.iter().all(|t| services::reads(t))), "물어보기로 한 말은 보기만");
    assert!(for_talk(app, "안녕", false).is_none());
    // 이어지지 않은 것을 짚어 물으면 잇는 법을 알리고, 어렴풋한 말이면 보통 대화로 둔다
    let mail = for_talk(app, "새 메일 왔어?", false).unwrap();
    assert!(mail.engine.is_none() && mail.tools.is_empty() && mail.note("claude").contains("Gmail 을 한 번 연결하면"));
    seen(&app.store, &[]);
    assert!(for_talk(app, "내일 회의 뭐야?", false).is_none());
    // 하나는 이어졌고 하나는 아니면 둘 다 말한다
    seen(&app.store, &[CALENDAR]);
    let both = for_talk(app, "캘린더 일정이랑 새 메일 알려 줘", false).map(|l| (l.opens("claude"), l.note("claude").to_string())).unwrap();
    assert!(both.0 && both.1.contains("메일 쪽은 아직 연결되지 않았어요"), "{}", both.1);
}

#[test]
fn a_job_learns_how_to_use_its_connection() {
    let app = &own_app();
    crate::temp::data("connectors-job");
    let s = &app.store;
    seen(s, &[CALENDAR]);
    let job = |raw: &str, follow: &str| {
        let id = s.add_job(crate::store::NewJob { raw: raw.into(), title: "일".into(), ..Default::default() });
        s.update_job(id, json!({"followup": follow}));
        s.job(id).unwrap()
    };
    let note = job_note(app, &job("캘린더에 치과 넣어 줘", ""), "claude");
    assert!(note.contains("다른 사람을 초대에 넣지 않는다") && note.contains("지우지 않는다"));
    assert!(job_note(app, &job("캘린더에 치과 넣어 줘", ""), "gemini").is_empty(), "연결이 없는 AI 에게는 말하지 않는다");
    assert!(job_note(app, &job("캘린더에 치과 넣어 줘", ""), "codex").contains("Codex 계정에 캘린더"), "Codex 는 제 계정에 이어 둔 것을 쓴다");
    assert_eq!((own(&job("캘린더에 치과 넣어 줘", "")), own(&job("보고서 써 줘", ""))), (Some("calendar"), None));
    assert!(job_note(app, &job("보고서 써 줘", "캘린더에도 넣어 줘"), "claude").contains("[바깥 연결: 캘린더]"));
    assert!(job_note(app, &job("캘린더에 치과 넣어 줘", "[올리기 허락] 올려도 돼요"), "claude").contains("[바깥 연결: 캘린더]"));
    conf::patch("connectors", json!({"off": ["calendar"]})).unwrap();
    assert!(job_note(app, &job("캘린더에 치과 넣어 줘", ""), "claude").contains("연결을 꺼 두었다"));
    conf::patch("connectors", json!({"off": []})).unwrap();
}

#[test]
fn a_job_goes_to_the_ai_that_has_the_connection() {
    let app = &own_app();
    crate::temp::data("connectors-first");
    let s = &app.store;
    seen(s, &[CALENDAR]);
    let j = s.job(s.add_job(crate::store::NewJob { raw: "캘린더에 치과 넣어 줘".into(), title: "일".into(), ..Default::default() })).unwrap();
    let pick = |name: &str| crate::route::Pick { engine: name.into(), label: name.to_uppercase(), ..Default::default() };
    let took = first(app, &j, vec![pick("codex"), pick("claude")], false).unwrap();
    assert_eq!((took.engine.as_str(), took.by.as_str(), took.why.as_str()), ("claude", "link", "캘린더 연결을 가진 AI 라서 CLAUDE 에 맡겼어요."));
    assert_eq!(first(app, &j, vec![pick("codex"), pick("claude")], true).unwrap().engine, "codex", "사람이 고른 AI 는 그대로");
    assert_eq!(first(app, &j, vec![pick("codex")], false).unwrap().engine, "codex");
    assert!(first(app, &j, vec![], false).is_none());
}

#[test]
fn a_connection_whose_sign_in_lapsed_is_not_counted() {
    crate::temp::shared_data("connectors");
    let s = memory_store();
    seen(&s, &[CALENDAR, ("claude.ai Google Drive", "ready")]);
    met(&s, "claude", &[], &["claude.ai Google Calendar".into()]);
    assert!(holders(&s, "calendar").is_empty() && !holders(&s, "drive").is_empty());
    met(&s, "claude", &["mcp__claude_ai_Google_Calendar__list_events".into()], &[]);
    assert_eq!(holders(&s, "calendar"), ["claude"], "다시 로그인하면 돌아온다");
}

#[test]
fn a_follow_up_about_a_connection_is_answered_in_place() {
    let app = &own_app();
    crate::temp::data("connectors-again");
    seen(&app.store, &[CALENDAR]);
    let again = |said: &str, handed: &str| on_second_look(app, said, handed).is_some();
    assert!(again("그 다음 날은?", "내일 캘린더 일정이 몇 개인지 알려 주기"));
    assert!(!again("3시로 옮겨 줘", "치과 일정 내일 3시로 옮기기") && !again("좋아 그걸로", "보고서 표지 다시 만들기"));
}

#[test]
fn an_ai_at_its_limit_is_asked_last() {
    let app = &own_app();
    crate::temp::data("connectors-rest");
    conf::patch("engines", json!({"claude-2": {"type": "claude_code"}})).unwrap();
    let tool = ["mcp__claude_ai_Google_Calendar__list_events".to_string()];
    seen(&app.store, &[CALENDAR]);
    met(&app.store, "claude-2", &tool, &[]);
    let who = || for_talk(app, "내일 일정 뭐 있어?", false).unwrap().engine.unwrap();
    assert_eq!(who(), "claude-2", "도구의 진짜 이름을 들은 AI 가 먼저다");
    crate::engines::rest(app, "claude-2", now() + 600.0, "");
    assert_eq!(who(), "claude");
}

//! 지어낸 대화 기록으로 찾기, 읽기, 이어 가기와 기억·예약 옮기기를 본다.
use super::*;
use crate::temp;
use crate::testing::Plop;
use std::path::PathBuf;

const ONE: &str = "aaaa1111-2222";
const TWO: &str = "dddd7777-8888";
const THREE: &str = "99990000-1111-2222";

/// 자료 폴더 안의 사용자 폴더. 시험마다 비운다.
fn home(group: &str) -> PathBuf {
    temp::data(group);
    let home = conf::ai_home();
    std::fs::create_dir_all(&home).unwrap();
    home
}

fn write(path: PathBuf, rows: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, rows.iter().map(|r| r.to_string() + "\n").collect::<String>()).unwrap();
}

fn claude(id: &str, cwd: &str, first: &str, more: Value) -> Vec<Value> {
    let mut row = json!({"type": "user", "cwd": cwd, "sessionId": id, "entrypoint": "cli", "message": {"content": first}});
    row.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
    vec![row]
}

fn records(home: &std::path::Path) {
    let mut one = claude(ONE, "/Users/me/app", "<command-name>/clear</command-name>", json!({}));
    one.extend(claude(ONE, "/Users/me/app", "로그인 화면 버그 고쳐 줘 sk-ant-abcdefghijklmnopqrstuvwxyz123456", json!({})));
    one.push(json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "원인을 찾았어요. 만료 때문이에요."}, {"type": "tool_use", "name": "Bash"}]}}));
    one.push(json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "x".repeat(200_000)}]}}));
    one.push(json!({"type": "user", "message": {"content": "그럼 고쳐 줘"}}));
    let projects = home.join(".claude/projects");
    write(projects.join("-Users-me-app").join(format!("{ONE}.jsonl")), &one);
    write(projects.join("-x/bbbb3333-4444.jsonl"), &claude("bbbb3333-4444", "/x", "프로그램이 부른 것", json!({"entrypoint": "sdk-cli"})));
    write(projects.join("-x/cccc5555-6666.jsonl"), &claude("cccc5555-6666", "/x", "plop 이 하던 일", json!({})));
    write(projects.join("-x/eeee5555-6666.jsonl"), &claude("eeee5555-6666", "/x", "ok", json!({})));
    let says = |role: &str, text: &str| json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": "input_text", "text": text}]}});
    let meta = |id: &str, by: &str| json!({"type": "session_meta", "payload": {"id": id, "cwd": "/Users/me/site", "originator": by}});
    let day = home.join(".codex/sessions/2026/12/10");
    let two = [
        meta(TWO, "codex_cli_rs"),
        says("user", "# AGENTS.md instructions for /Users/me/site"),
        says("user", "사이트 글꼴 바꿔 줘"),
        says("assistant", "바꿨어요"),
    ];
    write(day.join(format!("rollout-2026-12-10T10-00-00-{TWO}.jsonl")), &two);
    write(day.join("rollout-2026-12-10T11-00-00-ffff7777-8888.jsonl"), &[meta("ffff7777-8888", "codex_exec"), says("user", "스스로 돈 것")]);
    let garden = home.join(".gemini/tmp/garden");
    let three =
        json!({"sessionId": THREE, "messages": [{"type": "user", "content": [{"text": "정원 사진 정리해 줘"}]}, {"type": "gemini", "content": "정리했어요"}]});
    write(garden.join("chats/session-2026-12-09T10-00-99990000.json"), &[three]);
    std::fs::write(garden.join(".project_root"), "/Users/me/garden\n").unwrap();
}

#[test]
fn talks_a_person_had_in_other_apps_are_listed_and_read_without_their_keys() {
    let home = home("bring");
    records(&home);
    let p = Plop::new();
    let mine = p.store().ins("INSERT INTO jobs(raw,title,status,session_id) VALUES('x','x','done','cccc5555-6666')", []);
    assert!(mine > 0);
    let all = p.call("GET", "/chats", Value::Null).unwrap();
    let mut seen: Vec<_> = all["items"].as_array().unwrap().iter().map(|c| (st(&c["engine"]), st(&c["id"]), st(&c["cwd"]))).collect();
    seen.sort_unstable();
    let want = [("claude", ONE, "/Users/me/app"), ("codex", TWO, "/Users/me/site"), ("gemini", THREE, "/Users/me/garden")];
    assert_eq!(seen, want, "프로그램이 부른 것, plop 의 것, 한마디로 끝난 것은 뺀다");
    assert!(!all.to_string().contains("sk-ant-abcdefghij"));
    let hit = p.call("GET", "/chats?q=%EA%B8%80%EA%BC%B4", Value::Null).unwrap();
    assert_eq!((hit["items"].as_array().unwrap().len(), st(&hit["items"][0]["first"])), (1, "사이트 글꼴 바꿔 줘"));
    let one = p.call("GET", &format!("/chats/claude/{ONE}"), Value::Null).unwrap();
    let said: Vec<_> = one["tail"].as_array().unwrap().iter().map(|t| (st(&t["who"]), st(&t["text"]))).collect();
    assert_eq!(said[1..], [("ai", "원인을 찾았어요. 만료 때문이에요."), ("me", "그럼 고쳐 줘")], "긴 도구 결과 앞의 말까지 읽는다");
    let rows = p.call("GET", "/import/sessions", Value::Null).unwrap();
    assert!(rows["sessions"].as_array().unwrap().iter().any(|r| r["title"] == "정원 사진 정리해 줘" && r["folder"] == "/Users/me/garden"));
    for id in ["cccc5555-6666", "..%2F..%2Fetc", "aaaa1111"] {
        assert_eq!(p.call("GET", &format!("/chats/claude/{id}"), Value::Null).unwrap_err(), 404, "{id}");
    }
}

#[test]
fn a_talk_becomes_a_job_that_can_go_on() {
    let home = home("bring");
    records(&home);
    let p = Plop::new();
    let file = home.join(".codex/sessions/2026/12/10").join(format!("rollout-2026-12-10T10-00-00-{TWO}.jsonl"));
    let before = std::fs::read(&file).unwrap();
    let got = p.call("POST", "/import/session", json!({"engine": "codex", "id": TWO})).unwrap();
    let j = p.store().job(int(&got["job"])).unwrap();
    assert_eq!((j.s("status"), j.s("session_id"), &got["resume"]), ("done", TWO, &json!(true)));
    assert_eq!((j.s("title"), j.s("result_text")), ("가져온 대화: 사이트 글꼴 바꿔 줘", "사람: 사이트 글꼴 바꿔 줘\nAI: 바꿨어요"));
    assert_eq!(threads_of(&p, &got), 1);
    let far = p.call("POST", "/import/session", json!({"engine": "claude", "id": ONE})).unwrap();
    assert!(far["resume"] == false && p.store().job(int(&far["job"])).unwrap().s("session_id").is_empty(), "그 폴더가 없으면 하던 대화를 찾지 못한다");
    let on = p.call("POST", &format!("/chats/gemini/{THREE}/continue"), json!({"text": "표로도 만들어 줘"})).unwrap();
    let j = p.store().job(int(&on["parts"][0]["id"])).unwrap();
    assert_eq!((j.s("status"), j.s("followup"), on["ok"].as_bool()), ("queued", "표로도 만들어 줘", Some(true)));
    assert_eq!(std::fs::read(&file).unwrap(), before, "그 앱의 기록은 그대로다");
    assert_eq!(p.call("POST", "/import/session", json!({"engine": "codex", "id": "nope-nope"})).unwrap_err(), 404);
    assert_eq!(p.call("POST", "/import/session", json!({"engine": "other"})).unwrap_err(), 400);
}

fn threads_of(p: &Plop, got: &Value) -> i64 {
    p.store().n("SELECT COUNT(*) FROM thread_items WHERE kind='job' AND ref=? AND thread=?", (int(&got["job"]), int(&got["thread"])))
}

const NOTES: &str =
    "# 규칙\n- 항상 존댓말로 답해 주세요\n- 짧은 줄\n- api_key: abc123 을 써 주세요\n```\n항상 이 줄은 코드다\n```\n## 정원\n1. 물은 아침에 준다\n";

#[test]
fn notes_for_other_ais_are_offered_and_only_the_picked_ones_are_kept() {
    let home = home("bring");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::write(home.join(".codex/AGENTS.md"), "Never use tabs in code\n").unwrap();
    let p = Plop::new();
    p.store().x("INSERT INTO projects(name,state,created,updated) VALUES('정원','on',1,1)", []);
    let got = p.call("POST", "/import", json!({"text": NOTES, "scan": true})).unwrap();
    let one = &got["import"];
    let items: Vec<_> = one["items"].as_array().unwrap().iter().map(|i| (st(&i["to"]), st(&i["text"]), st(&i["src"]))).collect();
    let want = [
        ("aboutme", "항상 존댓말로 답해 주세요", "붙여 넣은 글"),
        ("memsheet", "물은 아침에 준다", "붙여 넣은 글"),
        ("aboutme", "Never use tabs in code", "Codex 지시문"),
    ];
    assert_eq!((items.as_slice(), &one["skipped"], st(&one["state"])), (want.as_slice(), &json!(1), "draft"));
    assert!(!got.to_string().contains("abc123"), "비밀처럼 보이는 줄은 싣지 않는다");
    let path = format!("/import/{}", st(&one["id"]));
    let card = p.call("GET", "/extend", Value::Null).unwrap()["cards"][0].clone();
    assert_eq!((st(&card["kind"]), st(&card["acts"][0]["call"]["path"])), ("import", format!("{path}/apply").as_str()));
    let done = p.call("POST", &format!("{path}/apply"), json!({"pick": [0, 1]})).unwrap();
    assert_eq!((st(&done["import"]["state"]), &done["import"]["done"]), ("applied", &json!({"aboutme": 1, "memsheet": 1, "schedule": 0, "failed": 0})));
    let kept = crate::memory::for_work(&p.app, "글을 써 줘", Some("정원"));
    assert!(kept.contains("항상 존댓말로") && kept.contains("물은 아침에") && !kept.contains("tabs"), "{kept}");
    assert_eq!(p.call("POST", &format!("{path}/apply"), json!({"pick": "all"})).unwrap_err(), 409, "두 번 넣지 않는다");
    assert_eq!(p.call("GET", &path, Value::Null).unwrap()["import"]["state"], "applied");
    assert!(p.call("GET", "/extend", Value::Null).unwrap()["cards"].as_array().unwrap().is_empty());
    assert_eq!(p.call("POST", "/import", json!({})).unwrap_err(), 400);
    assert_eq!(p.call("GET", "/import/inope", Value::Null).unwrap_err(), 404);
}

#[test]
fn a_moved_timer_waits_until_a_person_turns_it_on() {
    home("bring");
    let p = Plop::new();
    crate::schedule::row::table(p.store());
    assert!(crate::schedule::bring(p.store(), "`backup.cmd` 돌려 줘", "평일 08:30"));
    let all = crate::schedule::row::live(p.store());
    assert_eq!((all.len(), all[0].status.as_str(), all[0].text.as_str()), (1, "paused", "`backup.cmd` 돌려 줘"));
}

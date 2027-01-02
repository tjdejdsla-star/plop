//! 진짜 plop 대신 한 줄짜리 서버를 세워 본다.
use super::*;
use std::io::Read;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// 차례대로 답하는 서버. 받은 요청을 돌려받을 수 있다.
fn server(answers: Vec<(u16, Value)>) -> (Plop, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for (code, body) in answers {
            let Ok((mut c, _)) = l.accept() else { return };
            let mut buf = vec![0; 65536];
            let mut got = String::new();
            loop {
                let n = c.read(&mut buf).unwrap_or(0);
                got += &String::from_utf8_lossy(&buf[..n]);
                let need = got.to_lowercase().split("content-length: ").nth(1).and_then(|t| t.split("\r\n").next()?.parse::<usize>().ok()).unwrap_or(0);
                if n == 0 || got.split_once("\r\n\r\n").is_some_and(|(_, b)| b.len() >= need) {
                    break;
                }
            }
            log.lock().unwrap().push(got);
            let b = body.to_string();
            let _ = write!(c, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
        }
    });
    let mut p = Plop::new(&url, Some(7));
    p.away = Duration::ZERO;
    p.pause = Duration::from_millis(10);
    (p, seen)
}

fn approve(p: &Plop, tool: &str) -> Result<(), String> {
    p.approve(&Act { tool, input: &json!({}), id: "", cwd: None })
}

fn call(p: &Plop, name: &str, args: Value) -> Value {
    let m = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let r = p.reply(&m).unwrap();
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[test]
fn it_waits_for_the_answer_of_a_person() {
    let (p, seen) = server(vec![
        (200, json!({"id": 3, "status": "pending"})),
        (200, json!({"id": 3, "status": "pending"})),
        (200, json!({"id": 3, "status": "allowed", "note": null})),
    ]);
    let got = call(&p, "approve", json!({"tool_name": "Bash", "input": {"command": "git push"}}));
    assert_eq!(got, json!({"behavior": "allow", "updatedInput": {"command": "git push"}}));
    let seen = seen.lock().unwrap();
    assert!(
        seen[0].starts_with("POST /internal/asks ") && seen[0].contains("\"job_id\":7") && seen[0].to_lowercase().contains("content-type: application/json")
    );
    assert!(seen[1].starts_with("GET /internal/asks/3?wait=25 "));
}

#[test]
fn a_refusal_carries_the_words_of_the_person() {
    let (p, _) = server(vec![(200, json!({"id": 3, "status": "denied", "note": "내일 올려요"}))]);
    let got = call(&p, "approve", json!({"tool_name": "Bash", "input": {"command": "git push"}}));
    assert_eq!(got["behavior"], "deny");
    assert!(got["message"].as_str().unwrap().ends_with("사용자의 말: 내일 올려요"));
}

#[test]
fn it_refuses_when_plop_is_away_or_answers_nonsense() {
    let (p, _) = server(vec![]);
    let away = Plop { url: "http://127.0.0.1:1".into(), ..p };
    assert_eq!(call(&away, "approve", json!({"tool_name": "Bash", "input": {}}))["behavior"], "deny");
    let (p, _) = server(vec![(500, json!({"error": "안 돼요"}))]);
    assert_eq!(call(&p, "approve", json!({"tool_name": "Bash", "input": {}}))["behavior"], "deny");
    let (p, _) = server(vec![(200, json!({"status": "allowed"}))]);
    assert_eq!(call(&p, "approve", json!({"tool_name": "Bash", "input": {}}))["behavior"], "deny", "번호 없는 답은 믿지 않는다");
}

#[test]
fn its_own_tools_are_not_asked_but_a_lookalike_is() {
    let p = Plop { away: Duration::ZERO, ..Plop::new("http://127.0.0.1:1", None) };
    assert!(approve(&p, "mcp__plopgate__ask_choice").is_ok());
    assert!(approve(&p, "mcp__plop__capture").is_ok());
    assert!(approve(&p, "mcp__plopgate2__x").is_err());
    assert!(approve(&p, "mcp__plop-evil__x").is_err());
}

#[test]
fn the_first_tool_is_approve() {
    let p = Plop::new("http://127.0.0.1:1", Some(1));
    let list = p.reply(&json!({"id": 2, "method": "tools/list"})).unwrap();
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["approve", "ask_choice", "choice_answer"]);
    assert_eq!(tools(false).len(), 1);
    assert!(p.reply(&json!({"method": "notifications/initialized"})).is_none());
    assert_eq!(p.reply(&json!({"id": 3, "method": "x"})).unwrap()["error"]["code"], -32601);
}

#[test]
fn a_choice_that_plop_refuses_says_why() {
    let (p, _) = server(vec![(400, json!({"error": "보기(options)는 서로 다른 것으로 2개 이상이어야 해요."})), (200, json!({"id": 9, "status": "pending"}))]);
    assert_eq!(call(&p, "ask_choice", json!({"q": "?"}))["error"], "보기(options)는 서로 다른 것으로 2개 이상이어야 해요.");
    assert!(call(&p, "ask_choice", json!({"q": "?"}))["say"].as_str().unwrap().contains("choice_answer(id=9)"));
}

#[test]
fn the_hook_is_silent_when_allowed_and_says_why_it_refuses() {
    let asked = json!({"hook_event_name": "PreToolUse", "tool_name": "mcp__claude-in-chrome__computer", "tool_input": {"action": "left_click"},
        "tool_use_id": "toolu_1", "cwd": "/work"});
    let (p, seen) = server(vec![(200, json!({"id": 1, "status": "allowed"}))]);
    assert_eq!(p.hook(&asked), None);
    let seen = seen.lock().unwrap();
    assert!(seen[0].contains("\"call\":\"toolu_1\"") && seen[0].contains("\"cwd\":\"/work\""));
    let (p, _) = server(vec![(200, json!({"id": 1, "status": "denied", "message": "누르지 않는다"}))]);
    assert_eq!(p.hook(&asked).as_deref(), Some("누르지 않는다"));
}

#[test]
fn a_hook_that_cannot_ask_refuses() {
    let (p, _) = server(vec![]);
    let deny = |m: Value| p.hook(&m).is_some();
    assert!(deny(Value::Null) && deny(json!({"tool_name": "x"})) && deny(json!({"tool_name": "x", "tool_input": {}})));
    for args in [&["--hook"][..], &["--hook", "http://127.0.0.1:9"], &["--hook", "http://127.0.0.1:9", "일곱"]] {
        assert_eq!(main(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()), SHUT, "{args:?}");
    }
}

#[test]
fn news_is_handed_to_the_ai_that_leads_the_job_and_is_silent_otherwise() {
    let used = json!({"hook_event_name": "PostToolUse", "tool_name": "Edit"});
    let (p, seen) = server(vec![(200, json!({"news": "같은 곳을 고쳐요"}))]);
    let p = Plop { job: Some(7), ..p };
    let said = p.news(&used).unwrap();
    assert_eq!(said["hookSpecificOutput"], json!({"hookEventName": "PostToolUse", "additionalContext": "같은 곳을 고쳐요"}));
    assert!(seen.lock().unwrap()[0].contains("/internal/kin/7"));
    let (p, _) = server(vec![(200, json!({"news": null}))]);
    assert_eq!(Plop { job: Some(7), ..p }.news(&used), None);
    let (p, seen) = server(vec![]);
    assert_eq!(Plop { job: Some(7), ..p }.news(&json!({"agent_id": "a1"})), None);
    assert!(seen.lock().unwrap().is_empty());
}

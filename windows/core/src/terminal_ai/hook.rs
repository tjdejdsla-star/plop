//! `plop hook <claude|codex> <ask|stop|wait|settle>`: 그 AI 가 때마다 부른다. 사정은 표준 입력의 JSON 으로 온다.
//!
//! 무엇이 잘못돼도 0 으로 조용히 끝난다. 그러면 그 AI 가 원래대로 제 화면에서 묻고 이어 간다.
use super::TOOLS;
use crate::command::line::Plop;
use crate::prelude::*;
use std::ops::Not;

/// 기다림 알림이 스스로 걷힐 때까지(초)
const WAITS: i64 = 12 * 3600;

/// 부른 AI 와 그 사정.
struct Told<'a> {
    app: &'a str,
    name: &'a str,
    m: &'a Value,
    cwd: String,
    /// plop 의 터미널 안에서 켰으면 그 번호
    term: Option<String>,
}

pub fn main(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("off") => {
            super::let_go().iter().for_each(|ai| println!("{ai}"));
            return 0;
        }
        Some("renew") => {
            super::renew();
            return 0;
        }
        _ => {}
    }
    let [app, when] = args else { return 0 };
    let Some(tool) = TOOLS.iter().find(|t| t.id == app) else { return 0 };
    // plop 이 시킨 일은 plop 이 이미 제 길로 묻고 알린다
    if std::env::var_os("PLOP_INSIDE").is_some() {
        return 0;
    }
    let m: Value = serde_json::from_reader(std::io::stdin().lock()).unwrap_or_default();
    let here = || std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let cwd = m["cwd"].as_str().map_or_else(here, String::from);
    let told = Told { app, name: tool.name, m: &m, cwd, term: std::env::var("PLOP_TERM").ok().filter(|t| !t.is_empty()) };
    let plop = Plop::find();
    let call = |path: &str, body: Value, seconds: u64| plop.call(path, Some(&body), seconds).ok();
    match when.as_str() {
        "ask" => {
            if let Some(said) = told.ask(&call) {
                println!("{said}");
            }
        }
        "settle" => told.settle(&call),
        // 앱과 SDK 로 돌린 것은 그 앱이 따로 알린다. 터미널에서 켠 것만 알린다
        "stop" | "wait" if told.term.is_some() || std::env::var("CLAUDE_CODE_ENTRYPOINT").is_ok_and(|e| !e.is_empty() && e != "cli").not() => {
            told.tell(when == "stop", &call);
        }
        _ => {}
    }
    0
}

/// Claude Code 의 영어 안내를 알림의 둘째 줄로 쓸 쉬운 말로. 모르는 것은 원문도 보인다.
fn plainly(said: &str) -> String {
    let asks = said.strip_prefix("Claude needs your permission");
    match (asks.map(|rest| rest.trim_start_matches(" to use ")), said) {
        (Some("Bash" | "PowerShell"), _) => "\n명령을 실행해도 되는지 묻고 있어요".into(),
        (Some("Write" | "Edit" | "NotebookEdit"), _) => "\n파일을 고쳐도 되는지 묻고 있어요".into(),
        (Some(_), _) => "\n허용할지 묻고 있어요".into(),
        (_, "") => String::new(),
        (_, "Claude is waiting for your input") => "\n입력을 기다리고 있어요".into(),
        _ => format!("\n답을 기다리고 있어요\n\n원문: {said}"),
    }
}

/// plop 에 묻는 길: (주소, 보낼 것, 기다릴 초)
type Call<'c> = &'c dyn Fn(&str, Value, u64) -> Option<Value>;

impl Told<'_> {
    /// 권한 설정대로 바로 정해지는 것만 답한다. 사람이 정할 것은 그 AI 의 화면에 남긴다.
    fn ask(&self, call: Call) -> Option<Value> {
        let tool = self.m["tool_name"].as_str().filter(|t| !t.is_empty() && self.m["hook_event_name"] == "PermissionRequest")?;
        let input = if self.m["tool_input"].is_object() { self.m["tool_input"].clone() } else { json!({}) };
        let got = call("/internal/asks", json!({"tool_name": tool, "tool_input": input, "outside": {"app": self.app, "cwd": self.cwd}}), 8)?;
        let decision = match st(&got["status"]) {
            "allowed" => json!({"behavior": "allow"}),
            "denied" => json!({"behavior": "deny", "message": got["message"].as_str().unwrap_or("plop 의 안전선에 걸려 하지 않았어요.")}),
            _ => return None,
        };
        Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}}))
    }

    fn tell(&self, over: bool, call: Call) {
        if let Some(t) = &self.term {
            call(&format!("/internal/term/{t}/ai"), json!({"state": if over { "done" } else { "waiting" }}), 3);
        }
        let folder = self.cwd.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|f| !f.is_empty()).unwrap_or(&self.cwd);
        let mut body = json!({"agent": self.agent(), "label": self.name});
        if over {
            self.settle(call);
            body["kind"] = json!("report");
            body["text"] = json!(format!("{} 가 끝났어요 · {folder}", self.name));
        } else {
            let said = plainly(&head(&one_line(st(&self.m["message"])), 200));
            body["kind"] = json!("alert");
            body["text"] = json!(format!("{} 가 답을 기다려요 · {folder}{said}", self.name));
            body["nid"] = json!(self.nid());
            body["ttl"] = json!(WAITS);
        }
        call("/agent/send", body, 3);
    }

    /// 사람이 답했거나 끝났다: 그 세션의 기다림 알림을 거둔다.
    fn settle(&self, call: Call) {
        call("/agent/settle", json!({"agent": self.agent(), "nid": self.nid()}), 3);
    }

    fn agent(&self) -> &str {
        if self.app == "claude" {
            "claude-code"
        } else {
            self.app
        }
    }

    fn nid(&self) -> String {
        let id: String = st(&self.m["session_id"]).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
        format!("wait-{}-{id}", self.app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn told<'a>(m: &'a Value, term: Option<&str>) -> Told<'a> {
        Told { app: "claude", name: "Claude Code", m, cwd: r"C:\Users\민지\가게".into(), term: term.map(String::from) }
    }

    #[test]
    fn only_what_the_settings_decide_is_answered() {
        let m = json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}});
        let says = |got: Value| {
            told(&m, None).ask(&move |path, body, _| {
                assert_eq!((path, &body["tool_input"]["command"], &body["outside"]["app"]), ("/internal/asks", &json!("git push"), &json!("claude")));
                Some(got.clone())
            })
        };
        let decision = |v: Option<Value>| v.unwrap()["hookSpecificOutput"]["decision"].clone();
        assert_eq!(decision(says(json!({"status": "allowed"}))), json!({"behavior": "allow"}));
        assert_eq!(decision(says(json!({"status": "denied", "message": "안 돼요"}))), json!({"behavior": "deny", "message": "안 돼요"}));
        assert!(says(json!({"status": "pass"})).is_none(), "사람이 정할 것은 그 AI 의 화면에서 묻는다");
        assert!(told(&m, None).ask(&|_, _, _| None).is_none(), "plop 이 꺼져 있으면 원래대로");
        let other = json!({"hook_event_name": "Stop"});
        assert!(told(&other, None).ask(&|_, _, _| panic!("물을 것이 없다")).is_none());
    }

    #[test]
    fn the_english_notice_is_put_plainly() {
        for (said, want) in [
            ("Claude needs your permission to use Bash", "\n명령을 실행해도 되는지 묻고 있어요"),
            ("Claude needs your permission to use mcp__x__y", "\n허용할지 묻고 있어요"),
            ("Claude is waiting for your input", "\n입력을 기다리고 있어요"),
            ("Something new", "\n답을 기다리고 있어요\n\n원문: Something new"),
            ("", ""),
        ] {
            assert_eq!(plainly(said), want);
        }
    }

    #[test]
    fn a_wait_is_told_once_and_taken_back_when_it_ends() {
        let m = json!({"session_id": "ab12-cd34", "message": "Claude needs\n your permission"});
        let sent = RefCell::new(vec![]);
        let call = |path: &str, body: Value, _: u64| {
            sent.borrow_mut().push((path.to_string(), body));
            None
        };
        told(&m, Some("t3")).tell(false, &call);
        told(&m, None).tell(true, &call);
        let sent = sent.into_inner();
        assert_eq!(sent.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["/internal/term/t3/ai", "/agent/send", "/agent/settle", "/agent/send"]);
        assert_eq!(sent[1].1["text"], "Claude Code 가 답을 기다려요 · 가게\n허용할지 묻고 있어요");
        assert_eq!((&sent[1].1["nid"], &sent[2].1["nid"]), (&json!("wait-claude-ab12-cd34"), &json!("wait-claude-ab12-cd34")));
        assert_eq!((&sent[3].1["text"], &sent[3].1["kind"]), (&json!("Claude Code 가 끝났어요 · 가게"), &json!("report")));
    }
}

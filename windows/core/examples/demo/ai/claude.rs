//! 가짜 Claude Code: `claude auth …` 와 `claude -p …`.
use super::act::{act, Voice};
use super::plop::Plop;
use super::{asked, line, Asked, Tool};
use plop_core::prelude::*;
use std::io::Read;

const EMAIL: &str = "demo@example.com";

pub fn main(t: &Tool) -> i32 {
    let home = t.home("CLAUDE_CONFIG_DIR", ".claude");
    match (t.args.first().map(String::as_str), t.args.get(1).map(String::as_str)) {
        (Some("auth"), Some("status")) => {
            let on = t.signed(&home);
            line(&if on {
                json!({"loggedIn": true, "authMethod": "claude.ai", "email": EMAIL, "subscriptionType": "max"})
            } else {
                json!({"loggedIn": false})
            });
            i32::from(!on)
        }
        (Some("auth"), Some("login")) => t.login(&home),
        (Some("-p"), _) => ask(t, t.signed(&home)),
        _ => 0,
    }
}

fn model(t: &Tool) -> &'static str {
    let m = t.value("--model").unwrap_or("opus");
    let names = [("fable", "claude-fable-5-2"), ("sonnet", "claude-sonnet-5-6"), ("haiku", "claude-haiku-5-5")];
    names.iter().find(|(n, _)| m.contains(n)).map_or("claude-opus-5-6", |(_, id)| id)
}

/// 로그인이나 한도로 못 하는 답.
fn refuse(kind: &str, status: u16, why: &str) -> i32 {
    line(&json!({"type": "assistant", "error": kind, "message": {"content": [{"type": "text", "text": why}]}}));
    line(&json!({"type": "result", "subtype": "success", "is_error": true, "api_error_status": status, "result": why}));
    1
}

fn ask(t: &Tool, signed: bool) -> i32 {
    let mut prompt = String::new();
    let _ = std::io::stdin().read_to_string(&mut prompt);
    if prompt.trim() == "/usage" {
        line(&json!({"type": "result", "subtype": "success", "result": usage()}));
        return 0;
    }
    if !signed {
        return refuse("authentication_failed", 401, "Not logged in · Please run /login");
    }
    let system = t.value("--append-system-prompt").map(String::from);
    let system = system.or_else(|| std::fs::read_to_string(t.value("--append-system-prompt-file")?).ok()).unwrap_or_default();
    let mut v = Claude { stream: t.value("--output-format") == Some("stream-json"), id: t.value("--resume").map_or_else(|| token(12), String::from), calls: 0 };
    if v.stream {
        line(&json!({"type": "system", "subtype": "init", "session_id": v.id, "model": model(t)}));
    }
    match asked(t, &system, &prompt, t.value("--json-schema").map(parse)) {
        Asked::Work(play) => act(t, play, &mut v),
        Asked::Talk(text) => {
            t.nap(0.8);
            t.flow(&text, |piece| {
                line(&json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": piece}}}))
            });
            v.say(&text);
            v.end(&text);
        }
        Asked::Form(d) => {
            t.nap(0.6);
            let text = d.as_str().map_or_else(|| d.to_string(), String::from);
            v.finish(&text, Some(d));
        }
    }
    0
}

/// 공식 `/usage` 가 주는 글. 다섯 시간은 넉넉하고 한 주는 거의 찼다.
fn usage() -> String {
    let at = |sec: f64| fmt("%b %-d at %-I%P", now() + sec);
    format!(
        "Current session: 34% used · resets {}\nCurrent week (all models): 81% used · resets {}\nCurrent week (Fable): 92% used · resets {}",
        fmt("%-I:%M%P", now() + 7800.0),
        at(2.2 * 86400.0),
        at(2.2 * 86400.0)
    )
}

struct Claude {
    stream: bool,
    id: String,
    calls: usize,
}

impl Claude {
    fn spoke(&self, content: Value) {
        line(
            &json!({"type": "assistant", "message": {"content": [content], "usage": {"input_tokens": 1200, "cache_read_input_tokens": 28_000, "output_tokens": 300}}}),
        );
    }

    fn finish(&self, text: &str, data: Option<Value>) {
        let mut end = json!({
            "type": "result", "subtype": "success", "is_error": false, "result": text, "session_id": self.id, "total_cost_usd": 0.12, "duration_ms": 9000, "num_turns": 4,
            "usage": {"input_tokens": 5200, "output_tokens": 1800, "cache_read_input_tokens": 64_000, "cache_creation_input_tokens": 9000},
        });
        if let Some(d) = data {
            end["structured_output"] = d;
        }
        line(&end);
    }
}

impl Voice for Claude {
    fn say(&mut self, text: &str) {
        if self.stream {
            self.spoke(json!({"type": "text", "text": text}));
        }
    }

    fn used(&mut self, name: &str, input: &Value, result: &str, ok: bool) {
        self.calls += 1;
        let id = format!("call-{}-{}", self.id, self.calls);
        self.spoke(json!({"type": "tool_use", "id": id, "name": name, "input": input}));
        line(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": result, "is_error": !ok}]}}));
    }

    fn may(&mut self, job: i64, command: &str) -> bool {
        Plop::here().may(job, "Bash", &json!({"command": command, "description": "Install the formatter"}))
    }

    fn limit(&mut self) {
        refuse("rate_limit", 429, "You've hit your session limit");
    }

    fn fail(&mut self, why: &str) {
        self.say(why);
        line(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": why, "session_id": self.id}));
    }

    fn end(&mut self, text: &str) {
        if self.stream {
            self.say(text);
        }
        self.finish(text, None);
    }
}

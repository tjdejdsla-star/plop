//! 가짜 Antigravity(Gemini): `agy login`, `agy models`, `agy usage`, `agy --print=…`, `agy acp`.
use super::act::{act, Voice};
use super::{asked, line, Asked, Tool};
use plop_core::prelude::*;
use std::io::{BufRead, Lines, StdinLock};

const MODELS: [&str; 9] = [
    "gemini-4-neon-medium",
    "gemini-4-neon-high",
    "gemini-4-argon-high",
    "gemini-4-carbon-low",
    "gemini-4-carbon-medium",
    "gemini-4-carbon-high",
    "gemini-4-helium-medium",
    "gemini-4-hydrogen-low",
    "gemini-4-hydrogen-medium",
];

pub fn main(t: &Tool) -> i32 {
    let home = conf::home().join(".gemini"); // 계정을 여럿 두면 plop 이 HOME 을 바꿔 준다
    let on = t.signed(&home);
    match t.args.first().map(String::as_str) {
        Some("login") if t.has("--status") => i32::from(!on),
        Some("login") => t.login(&home),
        Some("models") => {
            MODELS.iter().for_each(|m| println!("{m}\t{m}"));
            0
        }
        Some("usage") => {
            line(&usage());
            0
        }
        Some("acp") => {
            Acp { lines: std::io::stdin().lock().lines(), session: String::new(), calls: 0, ended: None }.serve(t);
            0
        }
        Some(_) => print(t),
        None => 0,
    }
}

fn usage() -> Value {
    let at = |sec: f64| fmt("%Y-%m-%dT%H:%M:%S%:z", now() + sec);
    let group = |name: &str, day: f64, week: f64| {
        json!({"name": name, "buckets": [
            {"id": "5h", "window": "5h", "remaining_fraction": day, "reset_time": at(10_800.0)},
            {"id": "weekly", "window": "weekly", "remaining_fraction": week, "reset_time": at(400_000.0)},
        ]})
    };
    json!({"command": {"data": {"plan": "AI Pro", "groups": [group("Gemini 4", 0.76, 0.63), group("Gemini 4 Hydrogen", 0.95, 0.9)]}}})
}

fn print(t: &Tool) -> i32 {
    let text = t.args.iter().find_map(|a| a.strip_prefix("--print=")).unwrap_or("");
    let (system, prompt) = text.split_once("\n\n[받은 글]\n").unwrap_or(("", text));
    line(&json!({"event": "init", "conversation_id": t.value("--conversation").map_or_else(|| token(12), String::from)}));
    let (answer, stream) = match asked(t, system, prompt, None) {
        Asked::Talk(s) => (s, true),
        Asked::Form(d) => (d.to_string(), false),
        Asked::Work(p) => (p.end, false),
    };
    let step = |piece: &str, state: &str| {
        line(&json!({"event": "step_update", "step_update": {"step_index": 1, "step_type": "agent_response", "state": state, "text_delta": piece}}))
    };
    if stream {
        t.flow(&answer, |piece| step(piece, "ACTIVE"));
        step("", "DONE");
    }
    line(
        &json!({"event": "result", "result": {"status": "success", "response": answer, "num_turns": 1, "usage": {"input_tokens": 3100, "output_tokens": 420, "cache_read_tokens": 9000}}}),
    );
    0
}

/// `agy acp`: 맡은 일을 주고받는 규약(Agent Client Protocol).
struct Acp {
    lines: Lines<StdinLock<'static>>,
    session: String,
    calls: usize,
    /// 차례가 실패로 끝났으면 그 까닭
    ended: Option<String>,
}

impl Acp {
    fn serve(mut self, t: &Tool) {
        while let Some(m) = self.next() {
            let p = &m["params"];
            let answer = match st(&m["method"]) {
                "initialize" => json!({"protocolVersion": 1, "agentCapabilities": {"loadSession": true}}),
                "session/new" => {
                    self.session = token(12);
                    json!({"sessionId": self.session})
                }
                "session/load" => {
                    self.session = st(&p["sessionId"]).into();
                    json!({})
                }
                "session/prompt" => {
                    let text = st(&p["prompt"][0]["text"]);
                    let (system, prompt) = text.split_once("\n\n[받은 글]\n").unwrap_or(("", text));
                    match asked(t, system, prompt, None) {
                        Asked::Work(play) => act(t, play, &mut self),
                        Asked::Talk(s) => self.end(&s),
                        Asked::Form(d) => self.end(&d.to_string()),
                    }
                    if let Some(why) = self.ended.take() {
                        line(&json!({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32000, "message": why}}));
                        continue;
                    }
                    json!({"stopReason": "end_turn", "usage": {"inputTokens": 5200, "outputTokens": 1300, "cachedReadTokens": 22_000}})
                }
                _ => json!({}),
            };
            if !m["id"].is_null() {
                line(&json!({"jsonrpc": "2.0", "id": m["id"], "result": answer}));
            }
        }
    }

    fn next(&mut self) -> Option<Value> {
        self.lines.next()?.ok().map(|l| parse(&l))
    }

    fn update(&self, u: Value) {
        line(&json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": self.session, "update": u}}));
    }
}

impl Voice for Acp {
    fn say(&mut self, text: &str) {
        self.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": format!("{text}\n")}}));
    }

    fn used(&mut self, name: &str, input: &Value, result: &str, ok: bool) {
        self.calls += 1;
        let id = format!("tool-{}", self.calls);
        let kind = if name == "Write" { "edit" } else { "read" };
        self.update(
            json!({"sessionUpdate": "tool_call", "toolCallId": id, "name": name, "title": name, "kind": kind, "rawInput": input, "status": "in_progress"}),
        );
        self.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": if ok { "completed" } else { "failed" }, "rawOutput": result}));
    }

    fn may(&mut self, _: i64, command: &str) -> bool {
        let id = 9000 + self.calls;
        let options = json!([{"optionId": "yes", "kind": "allow_once", "name": "Allow"}, {"optionId": "no", "kind": "reject_once", "name": "Reject"}]);
        let call = json!({"toolCallId": format!("ask-{id}"), "kind": "execute", "title": command, "rawInput": {"command": command, "description": "Install the formatter"}});
        line(
            &json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"sessionId": self.session, "toolCall": call, "options": options}}),
        );
        while let Some(m) = self.next() {
            if m["id"] == id && m["method"].is_null() {
                return m["result"]["outcome"]["optionId"] == "yes";
            }
        }
        false
    }

    fn limit(&mut self) {
        self.ended = Some("Quota exceeded: RESOURCE_EXHAUSTED".into());
    }

    fn fail(&mut self, why: &str) {
        self.ended = Some(why.into());
    }

    fn end(&mut self, text: &str) {
        self.say(text);
    }
}

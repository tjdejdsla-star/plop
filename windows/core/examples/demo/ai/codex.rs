//! 가짜 Codex: `codex login …` 과 `codex app-server`(줄마다 JSON-RPC 하나).
use super::act::{act, Voice};
use super::{asked, line, Asked, Tool};
use plop_core::prelude::*;
use std::io::{BufRead, Lines, StdinLock};

const MODELS: [(&str, &str, &[&str]); 2] =
    [("gpt-6-astra", "GPT-6 Astra", &["low", "medium", "high", "xhigh"]), ("gpt-6-astra-mini", "GPT-6 Astra mini", &["low", "medium"])];

pub fn main(t: &Tool) -> i32 {
    let home = t.home("CODEX_HOME", ".codex");
    if t.has("login") {
        if !t.has("status") {
            return t.login(&home);
        }
        let on = t.signed(&home);
        println!("{}", if on { "Logged in using ChatGPT" } else { "Not logged in" });
        return i32::from(!on);
    }
    if !t.has("app-server") {
        return 0;
    }
    let mut me = Codex { lines: std::io::stdin().lock().lines(), calls: 0, turn: String::new(), thread: String::new(), system: String::new() };
    while let Some(m) = me.next() {
        me.heard(t, &m, t.signed(&home));
    }
    0
}

fn tell(method: &str, params: Value) {
    line(&json!({"method": method, "params": params}));
}

fn limits() -> Value {
    let at = |sec: f64| (now() + sec) as i64;
    json!({"planType": "plus", "primary": {"usedPercent": 22, "windowDurationMins": 300, "resetsAt": at(9000.0)}, "secondary": {"usedPercent": 58, "windowDurationMins": 10080, "resetsAt": at(320_000.0)}})
}

struct Codex {
    lines: Lines<StdinLock<'static>>,
    calls: usize,
    turn: String,
    thread: String,
    system: String,
}

impl Codex {
    fn next(&mut self) -> Option<Value> {
        self.lines.next()?.ok().map(|l| parse(&l))
    }

    fn heard(&mut self, t: &Tool, m: &Value, signed: bool) {
        let p = &m["params"];
        let model = |m: &(&str, &str, &[&str])| json!({"model": m.0, "displayName": m.1, "supportedReasoningEfforts": m.2.iter().map(|e| json!({"reasoningEffort": e})).collect::<Vec<_>>()});
        let answer = match st(&m["method"]) {
            "account/rateLimits/read" => json!({"rateLimits": limits()}),
            "account/read" => json!({"account": {"type": "chatgpt", "email": "demo@example.com", "planType": "plus"}}),
            "model/list" => json!({"data": MODELS.iter().map(model).collect::<Vec<_>>()}),
            "thread/start" | "thread/resume" => {
                self.system = st(&p["developerInstructions"]).into();
                self.thread = p["threadId"].as_str().map_or_else(|| token(12), String::from);
                json!({"thread": {"id": self.thread}, "model": p["model"].as_str().unwrap_or(MODELS[0].0)})
            }
            "turn/start" => {
                self.turn = token(8);
                line(&json!({"id": m["id"], "result": {"turn": {"id": self.turn}}}));
                return self.play(t, st(&p["input"][0]["text"]), signed);
            }
            _ => json!({}),
        };
        if !m["id"].is_null() {
            line(&json!({"id": m["id"], "result": answer}));
        }
    }

    fn play(&mut self, t: &Tool, prompt: &str, signed: bool) {
        tell("turn/started", json!({"turn": {"id": self.turn}}));
        if !signed {
            return self.stop("Your access token could not be refreshed. Please log in again.", "unauthorized");
        }
        let system = std::mem::take(&mut self.system);
        match asked(t, &system, prompt, None) {
            Asked::Work(play) => act(t, play, self),
            Asked::Talk(text) => {
                t.flow(&text, |piece| tell("item/agentMessage/delta", json!({"itemId": "say", "delta": piece})));
                self.end(&text);
            }
            Asked::Form(d) => self.end(&d.to_string()),
        }
    }

    fn stop(&mut self, why: &str, info: &str) {
        let error = json!({"message": why, "codexErrorInfo": info});
        tell("error", json!({"error": error, "willRetry": false}));
        tell("turn/completed", json!({"turn": {"id": self.turn, "status": "failed", "error": error}}));
    }

    fn item(&mut self, state: &str, item: Value) {
        tell(&format!("item/{state}"), json!({"threadId": self.thread, "turnId": self.turn, "item": item}));
    }
}

impl Voice for Codex {
    fn say(&mut self, text: &str) {
        self.item("completed", json!({"type": "agentMessage", "id": format!("say-{}", self.calls), "text": text}));
    }

    fn used(&mut self, name: &str, input: &Value, result: &str, ok: bool) {
        self.calls += 1;
        let id = format!("item-{}", self.calls);
        let one = |state: &str| match name {
            "Write" | "Edit" => {
                json!({"type": "fileChange", "id": id, "changes": [{"path": input["file_path"], "kind": {"type": "add"}, "diff": ""}], "status": state})
            }
            _ => {
                json!({"type": "commandExecution", "id": id, "command": input["command"].as_str().unwrap_or("ls"), "status": state, "aggregatedOutput": result})
            }
        };
        let (began, ended) = (one("inProgress"), one(if ok { "completed" } else { "failed" }));
        self.item("started", began);
        self.item("completed", ended);
    }

    fn may(&mut self, _: i64, command: &str) -> bool {
        let id = 9000 + self.calls;
        let params = json!({"threadId": self.thread, "turnId": self.turn, "itemId": format!("ask-{id}"), "command": command, "reason": "Install the formatter", "cwd": std::env::current_dir().ok()});
        line(&json!({"id": id, "method": "item/commandExecution/requestApproval", "params": params}));
        while let Some(m) = self.next() {
            if m["id"] == id && m["method"].is_null() {
                return m["result"]["decision"] == "accept";
            }
        }
        false
    }

    fn limit(&mut self) {
        self.stop("You've hit your usage limit.", "usageLimitExceeded");
    }

    fn fail(&mut self, why: &str) {
        self.stop(why, "other");
    }

    fn end(&mut self, text: &str) {
        self.say(text);
        let one = json!({"inputTokens": 6400, "cachedInputTokens": 41_000, "outputTokens": 1500, "totalTokens": 48_900});
        tell("thread/tokenUsage/updated", json!({"turnId": self.turn, "tokenUsage": {"last": one, "total": one}}));
        tell("turn/completed", json!({"turn": {"id": self.turn, "status": "completed", "error": null}}));
    }
}

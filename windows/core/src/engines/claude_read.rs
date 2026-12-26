//! Claude Code 가 한 줄씩 내는 JSON(stream-json)을 읽어 사건과 끝 결과로 바꾼다.
use super::cli::{self, Ended, Next};
use super::warm::Hear;
use super::{fault, shape, Event, Fail, Outcome, Req};
use crate::util::*;
use serde_json::{json, Value};
use std::time::Duration;

/// 로그인이 풀려도 Claude Code 는 열 번까지, 몇 분을 되풀이한다. 이만큼 해도 안 되면 그만 기다린다.
const LOGIN_TRIES: i64 = 2;

pub struct Reader {
    /// 답을 정해 준 모양으로 받는가
    shaped: bool,
    /// 화면에 흘려보낸 글
    said: String,
    /// 마지막 말 한 덩어리. 모양을 정하면 끝 줄에는 JSON 만 와서 따로 쥔다
    last: String,
    /// JSON 이 아닌 줄(켜지 못했을 때의 오류 글)
    plain: String,
    session: Option<String>,
    model: Option<String>,
    /// 지금 문맥의 크기(토큰)
    ctx: i64,
    /// 답 대신 온 오류의 이름(rate_limit, authentication_failed …)
    error: String,
    /// 되풀이해도 로그인이 안 되어 그만 기다렸다
    signed_out: bool,
    end: Option<Value>,
    /// 켜질 때 알려 준 도구 이름 모두
    pub tools: Vec<String>,
    /// 켜질 때 로그인이 풀려 있던 서버의 이름
    pub shut: Vec<String>,
    /// 부른 연결 도구
    pub called: Vec<String>,
}

/// 켜질 때의 첫 줄이 말하는 도구 이름 모두와, 로그인이 풀린 서버의 이름.
fn opened(m: &Value) -> (Vec<String>, Vec<String>) {
    let list = |k: &str| m[k].as_array().into_iter().flatten();
    let shut = list("mcp_servers").filter(|s| s["status"] == "needs-auth").map(|s| st(&s["name"]).into()).collect();
    (list("tools").filter_map(|t| t.as_str().map(String::from)).collect(), shut)
}

/// 첫 줄만 듣고 바로 끈다. 모델에게 말이 가기 전에 끝나 사용량이 들지 않는다. `claude mcp list` 는 로그인이 풀린 연결도 이어졌다고 해서 이 줄로 가린다.
pub fn opens(limit: Duration) -> Option<(Vec<String>, Vec<String>)> {
    let args = ["-p", "--output-format", "stream-json", "--verbose", "--max-turns", "1", "--model", "haiku", "--tools", ""];
    let mut cmd = super::claude_command(&args)?;
    let mut got = None;
    let ran = cli::run(&mut cmd, "ok\n", &|t| t.elapsed() > limit, &Default::default(), &mut |l| {
        let m = parse(l);
        got = (m["type"] == "system" && m["subtype"] == "init").then(|| opened(&m));
        if got.is_some() {
            Next::Quit
        } else {
            Next::More
        }
    });
    ran.ok().and(got)
}

impl Reader {
    pub fn new(req: &Req) -> Reader {
        Reader {
            shaped: req.schema.is_some(),
            said: String::new(),
            last: String::new(),
            plain: String::new(),
            session: req.resume.clone(),
            // 진짜 모델은 첫 줄에 온다. 그 줄이 없는 꼴(나누기)이면 부탁한 이름으로 남긴다
            model: Some(req.model.clone()).filter(|m| !m.is_empty()),
            ctx: 0,
            error: String::new(),
            signed_out: false,
            end: None,
            tools: vec![],
            shut: vec![],
            called: vec![],
        }
    }

    fn take(&mut self, m: &Value, on: &mut dyn FnMut(Event)) -> Next {
        match st(&m["type"]) {
            "system" if m["subtype"] == "init" => self.began(m, on),
            "system" if m["subtype"] == "api_retry" => {
                on(Event::Beat);
                self.signed_out = int(&m["attempt"]) >= LOGIN_TRIES && fault::named(st(&m["error"]), int(&m["error_status"])) == Some(Fail::Login);
                if self.signed_out {
                    return Next::Quit;
                }
            }
            "rate_limit_event" => on(Event::Limit(m.clone())),
            "stream_event" => self.piece(&m["event"], on),
            "assistant" => self.spoke(m, on),
            "user" => tool_ends(m, on),
            "result" => {
                self.end = Some(m.clone());
                return Next::Last;
            }
            _ => on(Event::Beat),
        }
        Next::More
    }

    fn began(&mut self, m: &Value, on: &mut dyn FnMut(Event)) {
        if let Some(id) = m["session_id"].as_str() {
            self.session = Some(id.into());
            on(Event::Session(id.into()));
        }
        if let Some(model) = m["model"].as_str() {
            self.model = Some(model.into());
            on(Event::Model(model.into()));
        }
        (self.tools, self.shut) = opened(m);
    }

    /// 글자가 늘어나는 조각.
    fn piece(&mut self, ev: &Value, on: &mut dyn FnMut(Event)) {
        match st(&ev["type"]) {
            "content_block_delta" if ev["delta"]["type"] == "text_delta" => {
                let t = st(&ev["delta"]["text"]);
                self.said.push_str(t);
                on(Event::Delta(t.into()));
            }
            "message_start" if !self.said.is_empty() => {
                self.said.push_str("\n\n");
                on(Event::Gap);
            }
            _ => on(Event::Beat),
        }
    }

    fn spoke(&mut self, m: &Value, on: &mut dyn FnMut(Event)) {
        self.error = st(&m["error"]).into();
        let u = &m["message"]["usage"];
        let size: i64 = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter().map(|k| int(&u[k])).sum();
        // 딸린 AI(subagent)의 문맥은 이 대화의 것이 아니다
        if size > 0 && !truthy(&m["parent_tool_use_id"]) {
            self.ctx = size;
        }
        for c in m["message"]["content"].as_array().into_iter().flatten() {
            match st(&c["type"]) {
                "text" => {
                    let t = st(&c["text"]);
                    if !t.trim().is_empty() {
                        self.last = t.into();
                    }
                    on(Event::Text(t.into()));
                }
                "tool_use" => {
                    let name = st(&c["name"]).to_string();
                    self.called.extend(name.starts_with("mcp__").then(|| name.clone()));
                    on(Event::Tool { id: st(&c["id"]).into(), name, input: c["input"].clone() });
                }
                _ => on(Event::Beat),
            }
        }
    }

    fn answer(self, ended: &Ended) -> Outcome {
        let mut out = Outcome { session: self.session, model: self.model, usage: super::empty_usage(), ..Default::default() };
        let Some(end) = self.end else {
            // 끝 줄 없이 끝났다: 켜지지 못했거나 중간에 죽었다
            out.why = [ended.err.as_str(), self.plain.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
            out.fail = Some(match fault::classify(&out.why) {
                Fail::Other => Fail::Down,
                f => f,
            });
            out.text = self.said.trim().into();
            return out;
        };
        out.usage = usage(&end, self.ctx);
        if let Some(id) = end["session_id"].as_str() {
            out.session = Some(id.into());
        }
        let result = st(&end["result"]);
        out.text = result.into();
        let mut ok = !truthy(&end["is_error"]);
        if self.shaped {
            out.data = structured(&end).or_else(|| shape::find(result)).or_else(|| shape::find(&self.last));
            if !self.last.is_empty() && (result.is_empty() || result.trim_start().starts_with('{')) {
                out.text = self.last;
            }
            // 일은 끝났고 모양만 못 채웠다: 글의 끝맺는 줄로 읽을 수 있게 끝난 것으로 본다
            ok = ok || (!out.text.is_empty() && st(&end["subtype"]).contains("structured"));
        }
        if !ok {
            out.why =
                [result, ended.err.as_str(), st(&end["subtype"]), st(&end["api_error"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
            out.fail = Some(fault::named(&self.error, int(&end["api_error_status"])).unwrap_or_else(|| fault::classify(&out.why)));
        }
        out
    }
}

impl Hear for Reader {
    fn line(&mut self, line: &str, on: &mut dyn FnMut(Event)) -> Next {
        match parse(line) {
            Value::Object(m) => self.take(&Value::Object(m), on),
            Value::Array(list) => list.iter().map(|m| self.take(m, on)).fold(Next::More, |was, n| if n == Next::More { was } else { n }),
            _ => {
                if self.plain.len() < 4000 {
                    self.plain.push_str(line);
                    self.plain.push('\n');
                }
                Next::More
            }
        }
    }

    fn silent(&self) -> bool {
        self.said.trim().is_empty() && self.last.is_empty()
    }

    fn finish(self, _: &Req, ended: &Ended, stopped: bool, took: Duration) -> Outcome {
        let signed_out = self.signed_out;
        let mut out = self.answer(ended);
        if stopped {
            out.fail = Some(Fail::Stopped);
        } else if signed_out {
            out.fail = Some(Fail::Login);
        } else if ended.late && !out.ok() {
            out.fail = Some(Fail::Timeout);
        }
        if int(&out.usage["duration_ms"]) == 0 {
            out.usage["duration_ms"] = json!(took.as_millis() as i64);
        }
        fault::settle(out)
    }
}

fn tool_ends(m: &Value, on: &mut dyn FnMut(Event)) {
    for c in m["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_result") {
        let text = match &c["content"] {
            Value::String(s) => s.clone(),
            list => list.as_array().into_iter().flatten().map(|x| st(&x["text"])).collect::<Vec<_>>().join(" "),
        };
        on(Event::ToolEnd { id: st(&c["tool_use_id"]).into(), ok: !truthy(&c["is_error"]), text });
    }
}

fn structured(end: &Value) -> Option<Value> {
    match &end["structured_output"] {
        Value::String(s) => Some(parse(s)).filter(Value::is_object),
        v if v.is_object() => Some(v.clone()),
        _ => None,
    }
}

fn usage(end: &Value, ctx: i64) -> Value {
    let u = &end["usage"];
    json!({
        "input_tokens": int(&u["input_tokens"]), "output_tokens": int(&u["output_tokens"]),
        "cache_read": int(&u["cache_read_input_tokens"]), "cache_write": int(&u["cache_creation_input_tokens"]),
        "cost": num(&end["total_cost_usd"]), "duration_ms": int(&end["duration_ms"]), "turns": int(&end["num_turns"]), "ctx": ctx,
    })
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;

    /// 진짜 Claude Code 가 낸 줄(2.1.357)의 꼴.
    fn retry(attempt: u32, error: &str, status: Value) -> String {
        json!({"type": "system", "subtype": "api_retry", "attempt": attempt, "max_retries": 10, "retry_delay_ms": 591, "error_status": status, "error": error})
            .to_string()
    }

    /// 줄들을 차례로 읽힌다. (그만 읽은 줄의 차례, 끝)
    fn read(lines: &[String]) -> (Option<usize>, Outcome) {
        let req = Req::new(Role::Work, "");
        let mut r = Reader::new(&req);
        let end = lines.iter().position(|l| r.line(l, &mut |_| {}) != Next::More);
        (end, r.finish(&req, &Ended::default(), false, Duration::ZERO))
    }

    #[test]
    fn a_lost_login_is_not_waited_for() {
        let tries = |error: &str, status: Value| (1..=10).map(|n| retry(n, error, status.clone())).collect::<Vec<_>>();
        let (end, out) = read(&tries("authentication_failed", json!(401)));
        assert_eq!((end, out.fail), (Some(1), Some(Fail::Login)));
        // 붐비거나 잠깐 끊긴 것은 프로그램이 되풀이하게 둔다
        assert_eq!(read(&tries("overloaded", json!(529))).0, None);
        assert_eq!(read(&tries("unknown", Value::Null)).0, None);
    }

    #[test]
    fn the_reason_is_taken_from_its_name_not_its_words() {
        let spoke = json!({"type": "assistant", "error": "rate_limit", "message": {"content": [{"type": "text", "text": "Come back later"}]}});
        let end = json!({"type": "result", "subtype": "success", "is_error": true, "api_error_status": 429, "result": "Come back later"});
        let (at, out) = read(&[spoke.to_string(), end.to_string()]);
        assert_eq!((at, out.fail, out.text.as_str()), (Some(1), Some(Fail::Limit), "Come back later"));
    }
}

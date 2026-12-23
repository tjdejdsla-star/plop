//! Claude Code 가 한 줄씩 내는 JSON(stream-json)을 읽어 사건과 끝 결과로 바꾼다.
use super::cli::Ended;
use super::{fault, shape, Event, Fail, Outcome, Req};
use crate::util::*;
use serde_json::{json, Value};
use std::time::Duration;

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
    end: Option<Value>,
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
            end: None,
        }
    }

    /// 한 줄. 끝 줄이면 true.
    pub fn line(&mut self, line: &str, on: &mut dyn FnMut(Event)) -> bool {
        match parse(line) {
            Value::Object(m) => self.take(&Value::Object(m), on),
            Value::Array(list) => list.iter().filter(|m| self.take(m, on)).count() > 0,
            _ => {
                if self.plain.len() < 4000 {
                    self.plain.push_str(line);
                    self.plain.push('\n');
                }
                false
            }
        }
    }

    fn take(&mut self, m: &Value, on: &mut dyn FnMut(Event)) -> bool {
        match st(&m["type"]) {
            "system" if m["subtype"] == "init" => self.began(m, on),
            "rate_limit_event" => on(Event::Limit(m.clone())),
            "stream_event" => self.piece(&m["event"], on),
            "assistant" => self.spoke(m, on),
            "user" => tool_ends(m, on),
            "result" => {
                self.end = Some(m.clone());
                return true;
            }
            _ => on(Event::Beat),
        }
        false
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
                "tool_use" => on(Event::Tool { id: st(&c["id"]).into(), name: st(&c["name"]).into(), input: c["input"].clone() }),
                _ => on(Event::Beat),
            }
        }
    }

    /// 아직 아무 말도 하지 않았나.
    pub fn silent(&self) -> bool {
        self.said.trim().is_empty() && self.last.is_empty()
    }

    pub fn finish(self, ended: &Ended, stopped: bool, took: Duration) -> Outcome {
        let mut out = self.answer(ended);
        if stopped {
            out.fail = Some(Fail::Stopped);
        } else if ended.late && !out.ok() {
            out.fail = Some(Fail::Timeout);
        }
        if int(&out.usage["duration_ms"]) == 0 {
            out.usage["duration_ms"] = json!(took.as_millis() as i64);
        }
        fault::settle(out)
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
            out.why = [result, ended.err.as_str(), st(&end["subtype"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
            out.fail = Some(fault::classify(&out.why));
        }
        out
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

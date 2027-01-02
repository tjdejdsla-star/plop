//! Codex app-server 의 알림을 Event 와 Outcome 으로 바꾼다.
use super::*;
use std::collections::HashMap;
use std::time::Instant;

/// 도구 결과에서 남길 글자.
const KEEP: usize = 2000;

#[derive(Default)]
pub struct Reader {
    stream: bool,
    session: String,
    /// 지금 도는 차례의 번호
    turn: String,
    model: String,
    /// 지금 늘어나는 말의 번호
    speaking: String,
    /// 앞선 말이 있었나(다음 말 앞에 틈을 알린다)
    spoke: bool,
    /// 마지막으로 다 한 말: 이것이 답이다
    last: String,
    /// 도구를 부른 것들(허용을 물을 때 무엇을 하려는지 찾는다)
    items: HashMap<String, Value>,
    /// 이 차례 앞까지 이 대화가 쓴 토큰. 알려 주는 값은 대화를 연 때부터 더한 것이다
    before: Option<Value>,
    total: Value,
    fail: Option<(Fail, String)>,
    /// 회사 서버와 끊겨 Codex 가 다시 잇는 중이면 (끊긴 때, 까닭)
    cut: Option<(Instant, String)>,
}

/// 도구 하나: 이름과 입력. 말이나 생각이면 None. 이름은 Mac 판과 같다(진행 표시가 이 이름을 읽는다).
fn tool(item: &Value) -> Option<(String, Value)> {
    Some(match st(&item["type"]) {
        "commandExecution" => ("command_execution".into(), json!({"command": item["command"], "cwd": item["cwd"]})),
        "fileChange" => ("file_change".into(), json!({"changes": item["changes"], "path": item["changes"][0]["path"]})),
        "mcpToolCall" => (st(&item["tool"]).into(), json!({"tool": item["tool"], "server": item["server"], "arguments": item["arguments"]})),
        "webSearch" => ("web_search".into(), json!({"query": item["query"]})),
        _ => return None,
    })
}

fn result(item: &Value) -> (bool, String) {
    let text = match st(&item["type"]) {
        "commandExecution" => st(&item["aggregatedOutput"]).to_string(),
        "fileChange" => item["changes"].as_array().into_iter().flatten().map(|c| st(&c["path"])).collect::<Vec<_>>().join(", "),
        "mcpToolCall" if !item["error"].is_null() => st(&item["error"]["message"]).to_string(),
        "mcpToolCall" => item["result"]["content"].as_array().into_iter().flatten().map(|c| st(&c["text"])).collect::<Vec<_>>().join("\n"),
        _ => st(&item["query"]).to_string(),
    };
    let bad = ["failed", "declined"].contains(&st(&item["status"])) || item["exitCode"].as_i64().is_some_and(|c| c != 0) || !item["error"].is_null();
    let skip = text.chars().count().saturating_sub(KEEP);
    (!bad, text.chars().skip(skip).collect())
}

/// 오류를 나눈다. Codex 가 이름을 붙여 주면 그것을 믿고, 아니면 글을 읽는다.
fn fault_of(e: &Value) -> (Fail, String) {
    let why = [st(&e["message"]), st(&e["additionalDetails"])].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let fail = match e["codexErrorInfo"].as_str() {
        Some("usageLimitExceeded" | "rateLimitExceeded" | "apiKeySpendLimitExceeded" | "projectSpendLimitExceeded" | "organizationSpendLimitExceeded") => {
            Fail::Limit
        }
        Some("unauthorized") => Fail::Login,
        Some("serverOverloaded" | "internalServerError") => Fail::Down,
        _ => fault::classify(&why),
    };
    (fail, why)
}

/// 서버의 대답도 듣지 못하고 끊긴 까닭. Codex 는 이어질 때까지 끝없이 다시 해 본다. 끊긴 것이 아니면 None.
fn cut_off(e: &Value) -> Option<String> {
    let kinds = ["responseStreamDisconnected", "responseStreamConnectionFailed", "httpConnectionFailed"];
    let quiet = e["codexErrorInfo"].as_object().is_some_and(|m| m.iter().any(|(k, v)| kinds.contains(&k.as_str()) && v["httpStatusCode"].is_null()));
    quiet.then(|| format!("connection failed: {}", st(&e["additionalDetails"])))
}

impl Reader {
    /// 지금 도는 차례. 아직 시작하지 않았으면 None.
    pub fn turn(&self) -> Option<&str> {
        Some(self.turn.as_str()).filter(|t| !t.is_empty())
    }

    pub fn new(req: &Req) -> Reader {
        Reader { stream: req.stream, ..Default::default() }
    }

    pub fn opened(&mut self, id: Option<&str>, model: &str, on: &mut dyn FnMut(Event)) {
        // 임시 검토의 번호는 다음 차례에 이어 쓸 수 없다.
        if let Some(id) = id {
            self.session = id.into();
            on(Event::Session(id.into()));
        }
        self.now_uses(model, on);
    }

    fn now_uses(&mut self, model: &str, on: &mut dyn FnMut(Event)) {
        if !model.is_empty() && self.model != model {
            self.model = model.into();
            on(Event::Model(model.into()));
        }
    }

    /// 이 고치기가 건드리는 파일: (plop 의 도구 이름, 자리)
    pub fn files(&self, item: &str) -> Vec<(&'static str, String)> {
        let one = |c: &Value| {
            let tool = if c["kind"]["type"] == "add" { "Write" } else { "Edit" };
            let moved = c["kind"]["move_path"].as_str().map(|p| ("Write", p.to_string()));
            [Some((tool, st(&c["path"]).to_string())), moved].into_iter().flatten().collect::<Vec<_>>()
        };
        self.items.get(item).and_then(|i| i["changes"].as_array()).into_iter().flatten().flat_map(one).collect()
    }

    /// 이 서버의 도구 가운데 지금 부르려는 것.
    pub fn mcp_tool(&self, server: &str) -> Option<(String, Value)> {
        let item = self.items.values().find(|i| i["type"] == "mcpToolCall" && i["server"] == server && i["status"] == "inProgress")?;
        Some((format!("mcp__{server}__{}", st(&item["tool"])), item["arguments"].clone()))
    }

    /// 끊긴 채 patience 가 지났으면 그 까닭.
    pub fn still_cut(&self, patience: Duration) -> Option<(Fail, String)> {
        self.cut.as_ref().filter(|(since, _)| since.elapsed() >= patience).map(|(_, why)| (Fail::Down, why.clone()))
    }

    /// 차례가 실패로 끝난 까닭. 끊긴 채 끝난 것은 Codex 가 다른 이름으로 알리기도 한다.
    fn failed(&mut self, e: &Value) {
        let told = fault_of(e);
        self.fail = Some(match &self.cut {
            Some((_, why)) if told.0 == Fail::Other => (Fail::Down, why.clone()),
            _ => told,
        });
    }

    /// 알림 하나. 이 차례가 끝났으면 true.
    pub fn told(&mut self, method: &str, p: &Value, on: &mut dyn FnMut(Event)) -> bool {
        if method.starts_with("item/") {
            self.cut = None;
        }
        match method {
            "item/agentMessage/delta" => {
                if self.speaking != st(&p["itemId"]) {
                    self.speaking = st(&p["itemId"]).into();
                    if std::mem::replace(&mut self.spoke, true) {
                        on(Event::Gap);
                    }
                }
                if self.stream {
                    on(Event::Delta(st(&p["delta"]).into()));
                }
            }
            "item/started" => self.began(&p["item"], on),
            "item/completed" => self.ended(&p["item"], on),
            "item/fileChange/patchUpdated" => {
                if let Some(i) = self.items.get_mut(st(&p["itemId"])) {
                    i["changes"] = p["changes"].clone();
                }
            }
            "turn/started" => self.turn = st(&p["turn"]["id"]).into(),
            "thread/tokenUsage/updated" => self.used(st(&p["turnId"]), &p["tokenUsage"]),
            "account/rateLimits/updated" => on(Event::Limit(p.clone())),
            "model/rerouted" => self.now_uses(st(&p["toModel"]), on),
            "error" if p["willRetry"] != true => self.failed(&p["error"]),
            "error" => {
                on(Event::Beat);
                self.cut = cut_off(&p["error"]).map(|why| (self.cut.as_ref().map_or_else(Instant::now, |c| c.0), why));
            }
            "turn/completed" => {
                match st(&p["turn"]["status"]) {
                    "completed" => self.fail = None,
                    _ if !p["turn"]["error"].is_null() => self.failed(&p["turn"]["error"]),
                    s if self.fail.is_none() => self.fail = Some((Fail::Other, format!("Codex 가 끝까지 하지 못했어요({s})."))),
                    _ => {}
                }
                return true;
            }
            _ => on(Event::Beat),
        }
        false
    }

    fn began(&mut self, item: &Value, on: &mut dyn FnMut(Event)) {
        if let Some((name, input)) = tool(item) {
            let id = st(&item["id"]).to_string();
            self.items.insert(id.clone(), item.clone());
            on(Event::Tool { id, name, input });
        }
    }

    fn ended(&mut self, item: &Value, on: &mut dyn FnMut(Event)) {
        if item["type"] == "agentMessage" {
            self.last = st(&item["text"]).into();
            on(Event::Text(self.last.clone()));
        } else if tool(item).is_some() {
            let id = st(&item["id"]).to_string();
            self.items.insert(id.clone(), item.clone());
            let (ok, text) = result(item);
            on(Event::ToolEnd { id, ok, text });
        }
    }

    fn used(&mut self, turn: &str, u: &Value) {
        if turn != self.turn {
            self.before = Some(u["total"].clone()); // 이어서 하면 지난 차례까지의 합이 먼저 온다
            return;
        }
        let less = |k: &str| int(&u["total"][k]) - int(&u["last"][k]);
        self.before.get_or_insert_with(|| ["inputTokens", "cachedInputTokens", "outputTokens"].iter().map(|k| (k.to_string(), json!(less(k)))).collect());
        self.total = u["total"].clone();
        self.total["ctx"] = u["last"]["totalTokens"].clone();
    }

    /// 이 차례에 쓴 양. Codex 의 입력에는 캐시에서 읽은 것도 들어 있어 뺀다.
    fn usage(&self, took: Duration) -> Value {
        let before = self.before.clone().unwrap_or_default();
        let of = |k: &str| (int(&self.total[k]) - int(&before[k])).max(0);
        let mut u = empty_usage();
        u["input_tokens"] = json!((of("inputTokens") - of("cachedInputTokens")).max(0));
        u["cache_read"] = json!(of("cachedInputTokens"));
        u["output_tokens"] = json!(of("outputTokens"));
        u["duration_ms"] = json!(took.as_millis() as i64);
        u["turns"] = json!(1);
        u["ctx"] = json!(int(&self.total["ctx"]));
        u
    }

    pub fn finish(self, req: &Req, end: Result<(), (Fail, String)>, took: Duration) -> Outcome {
        let usage = self.usage(took);
        let (fail, why) = match end.err().or(self.fail) {
            Some((f, w)) => (Some(f), w),
            None => (None, String::new()),
        };
        let mut data = None;
        let mut out = Outcome {
            text: self.last,
            fail,
            why,
            session: Some(self.session).filter(|s| !s.is_empty()),
            model: Some(self.model).filter(|m| !m.is_empty()),
            usage,
            data: None,
        };
        if out.ok() && req.schema.is_some() {
            data = shape::find(&out.text);
            if data.is_none() {
                out.fail = Some(Fail::Other);
                out.why = format!("정해진 형식으로 답하지 않았어요: {}", head(&out.text, 200));
            }
        }
        out.data = data;
        fault::settle(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hears(read: &mut Reader, method: &str, p: Value) {
        read.told(method, &p, &mut |_| {});
    }

    fn cut(read: &mut Reader, status: Value) {
        let kind = json!({"responseStreamDisconnected": {"httpStatusCode": status}});
        let e = json!({"message": "Reconnecting... waiting for network", "codexErrorInfo": kind, "additionalDetails": "workspace routing discovery failed"});
        hears(read, "error", json!({"error": e, "willRetry": true}));
    }

    #[test]
    fn a_line_that_stays_cut_ends_the_wait_and_a_word_from_the_model_mends_it() {
        let mut read = Reader::default();
        assert!(read.still_cut(Duration::ZERO).is_none());
        cut(&mut read, Value::Null);
        assert!(read.still_cut(Duration::from_secs(60)).is_none());
        let (fail, why) = read.still_cut(Duration::ZERO).unwrap();
        assert_eq!((fail, fault::offline(&why)), (Fail::Down, true));
        hears(&mut read, "item/agentMessage/delta", json!({"itemId": "a", "delta": "안"}));
        assert!(read.still_cut(Duration::ZERO).is_none());
        cut(&mut read, json!(503));
        assert!(read.still_cut(Duration::ZERO).is_none(), "서버가 대답은 했다");
    }

    #[test]
    fn a_turn_that_ends_while_cut_is_told_as_a_lost_line() {
        let end = json!({"turn": {"status": "failed", "error": {"message": "workspace routing discovery failed", "codexErrorInfo": "other"}}});
        let mut read = Reader::default();
        hears(&mut read, "turn/completed", end.clone());
        assert_eq!(read.fail.as_ref().unwrap().0, Fail::Other);
        cut(&mut read, Value::Null);
        hears(&mut read, "turn/completed", end);
        assert!(matches!(&read.fail, Some((Fail::Down, why)) if fault::offline(why)));
    }
}

//! 허용 중계(MCP 표준 입출력 서버). Claude Code 를 `--permission-prompt-tool mcp__plopgate__approve` 로 띄우면
//! 허용이 필요할 때마다 approve 를 부른다. 이 프로그램은 plop 에 물어 답이 올 때까지 기다렸다가 돌려준다.
//!
//! 일마다 하나씩 따로 떠서 일이 끝날 때까지 남아 있으므로 가벼워야 한다: 비동기 실행기 없이 한 줄씩 읽고 답한다.
//! 환경 변수: PLOP_URL(예: http://127.0.0.1:8787), PLOP_JOB_ID
use crate::util::st;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

const NAME: &str = "plopgate";
pub(crate) const HOOK: &str = "--hook";
pub(crate) const NEWS: &str = "--news";
/// 한 번에 이만큼씩 답을 기다린다.
const POLL: u64 = 25;
/// plop 이 다시 켜지는 동안에는 닿지 않는다. 이만큼은 다시 물어본다.
const AWAY: Duration = Duration::from_secs(120);
const PAUSE: Duration = Duration::from_secs(3);

/// plop 과 말이 되지 않은 까닭.
pub(crate) enum Fail {
    /// 닿지 못함(꺼져 있거나 다시 켜지는 중)
    Away(String),
    /// plop 이 받지 않음(번호, 까닭)
    Refused(u16, Option<String>),
}

impl Fail {
    fn name(&self) -> String {
        match self {
            Fail::Away(why) => why.clone(),
            Fail::Refused(code, _) => format!("{code}"),
        }
    }
}

pub(crate) struct Plop {
    url: String,
    job: Option<i64>,
    /// 부를 때마다 붙일 머리말
    pub heads: Vec<(&'static str, String)>,
    agent: ureq::Agent,
    away: Duration,
    pause: Duration,
}

/// plop 자신의 도구인가. 한도와 권한은 plop 이 부를 때마다 스스로 보므로 카드로 묻지 않는다.
pub(crate) fn ours(tool: &str) -> bool {
    [NAME, "plop"].iter().any(|n| tool.strip_prefix("mcp__").and_then(|t| t.strip_prefix(n)).is_some_and(|t| t.starts_with("__")))
}

impl Plop {
    pub fn from_env() -> Plop {
        let url = std::env::var("PLOP_URL").unwrap_or_else(|_| "http://127.0.0.1:8787".into());
        let job = std::env::var("PLOP_JOB_ID").ok().and_then(|j| j.trim().parse().ok());
        Plop::new(&url, job)
    }

    fn new(url: &str, job: Option<i64>) -> Plop {
        // 이 PC 안의 plop 에만 말하므로 회사 프록시를 거치지 않는다
        let agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).timeout_connect(Some(Duration::from_secs(5))).build().into();
        Plop { url: url.trim_end_matches('/').into(), job, heads: vec![], agent, away: AWAY, pause: PAUSE }
    }

    pub fn call(&self, path: &str, body: Option<&Value>, seconds: u64) -> Result<Value, Fail> {
        let url = format!("{}{path}", self.url);
        let limit = Some(Duration::from_secs(seconds));
        let sent = match body {
            Some(b) => {
                let r = self.agent.post(&url).config().timeout_global(limit).build().header("Content-Type", "application/json");
                self.heads.iter().fold(r, |r, (k, v)| r.header(*k, v)).send(b.to_string().as_bytes())
            }
            None => self.agent.get(&url).config().timeout_global(limit).build().call(),
        };
        let mut r = sent.map_err(|e| Fail::Away(short(&e)))?;
        let code = r.status().as_u16();
        let said: Value = r.body_mut().read_to_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        match code {
            200..300 if said.is_object() => Ok(said),
            200..300 => Err(Fail::Away("알 수 없는 답".into())),
            _ => Err(Fail::Refused(code, said["error"].as_str().map(String::from))),
        }
    }

    /// 허용이면 Ok, 아니면 AI 에게 줄 말. 물어볼 수 없으면 거절이다.
    fn approve(&self, act: &Act) -> Result<(), String> {
        if ours(act.tool) {
            return Ok(());
        }
        self.wait_answer(act).unwrap_or_else(|f| Err(format!("plop 에 물어볼 수 없어 거절로 처리했습니다 ({}).", f.name())))
    }

    fn wait_answer(&self, act: &Act) -> Result<Result<(), String>, Fail> {
        let here = || std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).ok();
        let cwd = act.cwd.map(String::from).or_else(here);
        let body = json!({"job_id": self.job, "tool_name": act.tool, "tool_input": act.input, "cwd": cwd, "call": act.id});
        let mut a = self.patient(|| self.call("/internal/asks", Some(&body), 60))?;
        let id = a["id"].as_i64().ok_or_else(|| Fail::Away("확인 번호가 없음".into()))?;
        loop {
            let said = |k: &str| a[k].as_str().filter(|s| !s.is_empty()).map(String::from);
            match a["status"].as_str() {
                Some("allowed") => return Ok(Ok(())),
                Some("denied") => {
                    let words = said("note").map(|n| format!(" 사용자의 말: {n}")).unwrap_or_default();
                    return Ok(Err(said("message").unwrap_or_else(|| format!("{}{words}", crate::permissions::REFUSED))));
                }
                Some("expired") => return Ok(Err(crate::permissions::EXPIRED.into())),
                _ => {}
            }
            a = self.patient(|| self.call(&format!("/internal/asks/{id}?wait={POLL}"), None, POLL + 15))?;
        }
    }

    /// 닿지 않으면 잠깐 쉬고 다시 묻는다. plop 이 받지 않은 것은 다시 물어도 같다.
    fn patient(&self, ask: impl Fn() -> Result<Value, Fail>) -> Result<Value, Fail> {
        let since = Instant::now();
        loop {
            match ask() {
                Err(Fail::Away(_)) if since.elapsed() < self.away => std::thread::sleep(self.pause),
                other => return other,
            }
        }
    }

    /// 고르는 카드 내기와 답 보기.
    fn choice(&self, name: &str, args: &Value) -> Value {
        let got = if name == "ask_choice" {
            let body = json!({"job_id": self.job, "q": args["q"], "options": args["options"], "rec": args.get("rec").cloned().unwrap_or(json!(0)),
                "why": args["why"], "hold": args["hold"] == true});
            self.call("/internal/choice", Some(&body), 40).map(|mut r| {
                // 묻지 않고 바로 정해진 답(Super)에는 어떻게 할지가 함께 온다
                if r["say"].is_null() && args["hold"] == true {
                    r["say"] = json!(format!("지금 사용자에게 물었어요. 답이 오기 전에는 이 단계를 실행하지 마세요. 끝맺기 전에 choice_answer(id={}) 로 답을 확인하고, 아직이면 어디까지 했고 무엇을 확인하면 이어지는지 알려 주세요.", r["id"]));
                } else if r["say"].is_null() {
                    r["say"] =
                        json!(format!("카드를 냈어요. 기다리지 말고 추천안대로 이어서 하세요. 끝맺기 전에 choice_answer(id={}) 로 답을 보세요.", r["id"]));
                }
                r
            })
        } else {
            self.call(&format!("/internal/choice/{}", args["id"].as_i64().unwrap_or(0)), None, 40)
        };
        got.unwrap_or_else(|f| match f {
            Fail::Refused(code, why) => json!({"error": why.unwrap_or_else(|| format!("plop 이 받지 않았어요 ({code})."))}),
            Fail::Away(why) if args["hold"] == true => json!({"error": format!("plop 에 닿지 못했어요 ({why}). 허락할 때까지 이 단계는 실행하지 마세요.")}),
            Fail::Away(why) => json!({"error": format!("plop 에 닿지 못했어요 ({why}). 추천안대로 하고 요약에 적으세요.")}),
        })
    }

    /// 요청 하나의 답. 알림(id 없음)이면 None.
    fn reply(&self, m: &Value) -> Option<Value> {
        let id = m.get("id").filter(|i| !i.is_null())?;
        let text = |v: Value| json!({"content": [{"type": "text", "text": v.to_string()}]});
        let params = &m["params"];
        let result = match m["method"].as_str().unwrap_or("") {
            "initialize" => json!({"protocolVersion": params["protocolVersion"].as_str().unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}}, "serverInfo": {"name": NAME, "version": "1.0.0"}}),
            "tools/list" => json!({"tools": tools(self.job.is_some())}),
            "tools/call" => {
                let args = &params["arguments"];
                match params["name"].as_str().unwrap_or("") {
                    n @ ("ask_choice" | "choice_answer") => text(self.choice(n, args)),
                    "approve" => text(self.verdict(args)),
                    _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "unknown tool"}})),
                }
            }
            "ping" => json!({}),
            _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}})),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn verdict(&self, args: &Value) -> Value {
        let input = if args["input"].is_object() { args["input"].clone() } else { json!({}) };
        let act = Act { tool: args["tool_name"].as_str().unwrap_or("?"), input: &input, id: st(&args["tool_use_id"]), cwd: None };
        match self.approve(&act) {
            Ok(()) => json!({"behavior": "allow", "updatedInput": input}),
            Err(m) => json!({"behavior": "deny", "message": m}),
        }
    }

    /// 도구를 쓰기 앞의 훅. 해도 되면 None, 아니면 거절하는 까닭. 알아볼 수 없는 것은 거절한다.
    fn hook(&self, m: &Value) -> Option<String> {
        let act = Act { tool: st(&m["tool_name"]), input: &m["tool_input"], id: st(&m["tool_use_id"]), cwd: m["cwd"].as_str() };
        let said = match act.input.is_object() && !act.tool.is_empty() {
            true => self.approve(&act),
            false => Err("plop 이 이 동작을 알아보지 못해 거절로 처리했습니다.".into()),
        };
        said.err()
    }

    /// 도구를 쓴 뒤의 훅: 함께 맞출 다른 스레드의 새 소식. 없거나 물어볼 수 없으면 조용히 지나간다.
    fn news(&self, m: &Value) -> Option<Value> {
        if !m["agent_id"].is_null() {
            return None; // 나눠 맡은 AI 가 받으면 일을 이끄는 AI 는 모른다
        }
        let got = self.call(&format!("/internal/kin/{}", self.job?), Some(&json!({})), 10).ok()?;
        let text = got["news"].as_str()?;
        Some(json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": text}}))
    }
}

/// 하려는 동작 하나.
struct Act<'a> {
    tool: &'a str,
    input: &'a Value,
    /// AI 가 그 부르기에 붙인 이름표
    id: &'a str,
    cwd: Option<&'a str>,
}

fn short(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "시간 초과".into(),
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "연결 안 됨".into(),
        _ => "연결 오류".into(),
    }
}

fn tools(with_job: bool) -> Vec<Value> {
    let approve = json!({"name": "approve", "description": "plop 화면의 확인 카드로 사용자에게 허락을 구한다.",
        "inputSchema": {"type": "object", "properties": {"tool_name": {"type": "string"}, "input": {"type": "object"}, "tool_use_id": {"type": "string"}},
            "required": ["tool_name", "input"]}});
    let ask = json!({"name": "ask_choice",
        "description": "목표가 갈리거나 사용자 확인이 꼭 필요한 단계에서 고르는 카드를 낸다. 한 일에 한두 번만 쓴다. 되돌릴 수 없거나 사용자가 직접 확인해야 할 때는 hold=true 로 내고 답에 달린 일은 기다린다. 그 외에는 추천대로 진행한다. 끝맺기 전에 choice_answer 로 답을 보고 그대로 맞춘다. 답이 없으면 기다리는 부분과 그 까닭을 알린다. Super에서는 도구가 돌려준 안내를 따른다.",
        "inputSchema": {"type": "object", "properties": {
            "q": {"type": "string", "description": "묻는 말 한 줄, 해요체, 40자 안팎. 예: 설정에 남은 '나를 기억하기'를 어디로 옮길까요?"},
            "options": {"type": "array", "minItems": 2, "maxItems": 4, "items": {"type": "object", "properties": {
                "label": {"type": "string", "description": "보기 이름, 20자 안팎. 누르면 무엇이 되는지 이것만 읽고도 알 수 있는 일상 말"},
                "does": {"type": "string", "description": "고르면 어떻게 되는지 한 문장, 해요체, 60자 안팎"},
                "pic": {"type": "string", "description": "이 보기를 보여 주는 그림이나 HTML 파일의 경로. 모양을 고르는 질문이면 보기마다 한 파일씩 꼭 넣는다(여럿을 한 그림에 모으지 않는다). 볼 것이 없는 질문이면 넣지 않는다"}},
                "required": ["label", "does"]}},
            "rec": {"type": "integer", "description": "추천하는 보기 번호(0부터). 지금 추천대로 하고 있는 것. 화면에서 가장 눈에 띄니 부탁한 일을 곧바로 나아가게 하는 보기로 한다. 미루기나 그만두기는 추천하지 않는다"},
            "why": {"type": "string", "description": "추천하는 까닭 한 줄(없어도 됨)"},
            "hold": {"type": "boolean", "description": "되돌릴 수 없거나 사용자가 직접 확인해야 이어 갈 수 있으면 true"}},
            "required": ["q", "options", "rec"]}});
    let look = json!({"name": "choice_answer",
        "description": "ask_choice 로 낸 카드의 답을 본다. 기다리지 않는다. status: pending(아직)·answered(pick·label 또는 사용자가 쓴 words)·expired.",
        "inputSchema": {"type": "object", "properties": {"id": {"type": "integer"}}, "required": ["id"]}});
    if with_job {
        vec![approve, ask, look]
    } else {
        vec![approve]
    }
}

/// 훅이 이 번호로 끝나면 Claude Code 는 어느 판이든 그 동작을 막고 오류 출력의 글을 까닭으로 읽는다.
/// 표준 출력에 거절을 적으면 다른 글이 한 줄만 섞여도 읽지 못하고 지나간다.
const SHUT: i32 = 2;

/// `gate` 는 허용 도구, `gate --hook <plop 의 주소> <일 번호>` 는 도구를 쓰기 앞마다, `--news` 는 쓴 뒤마다 불리는 훅.
pub fn main(args: &[String]) -> i32 {
    if args.first().is_some_and(|a| a == NEWS) {
        let job = args.get(2).and_then(|j| j.parse().ok());
        let used = serde_json::from_reader(std::io::stdin().lock()).unwrap_or(Value::Null);
        if let Some(said) = args.get(1).and_then(|url| Plop::new(url, job).news(&used)) {
            println!("{said}");
        }
        return 0;
    }
    if args.first().is_some_and(|a| a == HOOK) {
        let job = args.get(2).and_then(|j| j.parse().ok());
        let (Some(url), Some(job)) = (args.get(1), job) else { return SHUT };
        let asked = serde_json::from_reader(std::io::stdin().lock()).unwrap_or(Value::Null);
        return match Plop::new(url, Some(job)).hook(&asked) {
            Some(why) => {
                let _ = writeln!(std::io::stderr(), "{why}");
                SHUT
            }
            None => 0,
        };
    }
    let plop = Plop::from_env();
    serve(|m| plop.reply(m))
}

/// 표준 입력이 닫힐 때까지 한 줄에 하나씩 답한다.
pub(crate) fn serve(reply: impl Fn(&Value) -> Option<Value>) -> i32 {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().split(b'\n') {
        let Ok(line) = line else { return 1 };
        let Ok(m) = serde_json::from_slice::<Value>(&line) else { continue };
        if let Some(r) = reply(&m) {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                return 0; // 부른 쪽이 먼저 끝났다
            }
        }
    }
    0
}

#[cfg(test)]
mod tests;

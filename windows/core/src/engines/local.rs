//! OpenAI 와 같은 말을 쓰는 주소의 AI(server/engines/openai_compat.py). 내 PC 의 LM Studio 와 Ollama, 열쇠로 쓰는 API 에 함께 쓴다.
//! 모델이 스스로 도구를 갖지 못해 plop 의 도구(toolbox.rs)를 쥐여 준다. 대화는 자료 폴더의 run/sessions 에 남겨 이어 한다.
use super::agy::shaped;
use super::find::{self, Look};
use super::toolbox::Toolbox;
use super::*;
use crate::{conf, outside};
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::LazyLock;
use std::time::Instant;

const LM_STUDIO: &str = "http://127.0.0.1:1234/v1";
const OLLAMA: &str = "http://127.0.0.1:11434/v1";
const LMS: Look = Look { name: "lms", env: "PLOP_LMS", dirs: Vec::new, inside: in_lm_studio };
const OLLAMA_EXE: Look = Look { name: "ollama", env: "PLOP_OLLAMA", dirs: ollama_dirs, inside: Vec::new };
/// 도구를 쓰며 주고받는 차례의 끝. 작은 모델이 같은 일을 되풀이할 때 멈춘다.
const TURNS: i64 = 40;
/// 주소가 살아 있는지 물어본 답을 다시 쓰는 시간.
const KEEP: Duration = Duration::from_secs(15);

fn ollama_dirs() -> Vec<PathBuf> {
    let apart = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("Ollama"));
    apart.into_iter().chain(find::bundles(&["Ollama"]).into_iter().map(|a| a.join("Contents/Resources"))).collect()
}

/// macOS 의 LM Studio 앱에 든 것. 한 번도 열지 않은 앱은 아직 ~/.lmstudio 에 꺼내 두지 않았다.
fn in_lm_studio() -> Vec<PathBuf> {
    find::bundles(&["LM Studio"]).into_iter().map(|a| a.join("Contents/Resources/app/.webpack/lms")).filter(|p| p.is_file()).collect()
}

/// 이 PC 에 깔린 모델 프로그램의 이름.
pub fn app() -> Option<&'static str> {
    if find::program(&LMS, "").is_some() {
        Some("LM Studio")
    } else {
        find::program(&OLLAMA_EXE, "").map(|_| "Ollama")
    }
}

/// 지금 켜져 있나(연결 화면).
pub fn up() -> bool {
    Local::new("local", set::conf_of("local")).answers()
}

/// 모델 프로그램을 켠다. 켜 둔 채로 두고, plop 이 꺼질 때 함께 꺼진다.
fn turn_on() {
    let (look, args): (&Look, &[&str]) = if app() == Some("Ollama") { (&OLLAMA_EXE, &["serve"]) } else { (&LMS, &["server", "start"]) };
    if let Some(p) = find::program(look, "") {
        let mut cmd = p.command();
        cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        crate::app::App::thread("모델 프로그램 켜기", move || {
            if let Ok(mut p) = crate::os::proc::spawn(&mut cmd) {
                let _ = p.child.wait();
            }
        });
    }
}

pub struct Local {
    name: String,
    conf: Value,
    base: String,
}

/// 주소마다 마지막으로 본 것: 때, 모델 목록(닿지 않으면 None).
type Looked = Vec<(String, Instant, Option<Vec<String>>)>;
static SEEN: LazyLock<Mutex<Looked>> = LazyLock::new(Mutex::default);

impl Local {
    pub fn new(name: &str, conf: Value) -> Local {
        let base = match st(&conf["base_url"]) {
            "" if app() == Some("Ollama") => OLLAMA,
            "" => LM_STUDIO,
            b => b,
        };
        Local { name: name.into(), base: base.trim_end_matches('/').into(), conf }
    }

    fn here(&self) -> bool {
        let host = self.base.split("://").last().unwrap_or("").split(['/', ':']).next().unwrap_or("");
        ["127.0.0.1", "localhost", "[::1]"].contains(&host) || truthy(&self.conf["local"])
    }

    /// 열쇠. 설정에는 이름만 있고 값은 윈도우의 자격 증명 관리자나 환경 변수에 있다.
    fn key(&self) -> Option<String> {
        let kept = Some(st(&self.conf["key"])).filter(|k| !k.is_empty()).and_then(crate::keybox::value);
        kept.or_else(|| std::env::var(st(&self.conf["key_env"])).ok()).filter(|k| !k.is_empty())
    }

    /// 마지막으로 본 것. 오래됐으면 뒤에서 다시 묻는다: 윈도우는 닫힌 포트의 답을 2초쯤 기다려, 상태를 만드는 화면이 함께 멈춘다.
    fn look(&self) -> Option<Vec<String>> {
        let mut seen = SEEN.lock();
        let was = seen.iter().position(|(b, ..)| *b == self.base);
        let last = was.and_then(|i| seen[i].2.clone());
        if was.is_none_or(|i| seen[i].1.elapsed() >= KEEP) {
            seen.retain(|(b, ..)| *b != self.base);
            seen.push((self.base.clone(), Instant::now(), last.clone())); // 묻는 동안 또 묻지 않게
            let again = Local { name: self.name.clone(), conf: self.conf.clone(), base: self.base.clone() };
            crate::app::App::thread("로컬 AI 보기", move || drop(again.ask_models()));
        }
        last
    }

    /// 지금 이 주소가 모델 목록을 주나.
    pub fn answers(&self) -> bool {
        self.ask_models().is_some()
    }

    fn chat_models(data: &Value) -> Vec<String> {
        data["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let id = row["id"].as_str()?;
                let kind = st(&row["type"]).to_ascii_lowercase();
                let other = matches!(kind.as_str(), "embedding" | "embeddings" | "tts" | "stt" | "asr" | "text-to-speech" | "speech-to-text" | "reranker");
                (!other && menu::writes(id)).then(|| id.to_owned())
            })
            .take(50)
            .collect()
    }

    /// 지금 닿는지 묻고 기다린다.
    fn ask_models(&self) -> Option<Vec<String>> {
        const LIMIT: Duration = Duration::from_millis(2500);
        let mut ask = outside::agent(0, LIMIT).get(format!("{}/models", self.base)).config().timeout_global(Some(LIMIT)).build();
        if let Some(k) = self.key() {
            ask = ask.header("Authorization", format!("Bearer {k}"));
        }
        let got: Option<Value> = ask.call().ok().filter(|r| r.status().is_success()).and_then(|mut r| r.body_mut().read_json().ok());
        let models = got.as_ref().map(Self::chat_models);
        let mut seen = SEEN.lock();
        seen.retain(|(b, ..)| *b != self.base);
        seen.push((self.base.clone(), Instant::now(), models.clone()));
        models
    }

    /// 켜질 때까지 잠깐 기다린다.
    fn wait_up(&self, stop: &Stop) {
        let end = Instant::now() + Duration::from_secs(30);
        while Instant::now() < end && !stop.is() && app().is_some() {
            std::thread::sleep(Duration::from_millis(500));
            if self.ask_models().is_some() {
                break;
            }
        }
    }

    fn memory(&self, id: &str) -> PathBuf {
        let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        conf::data().join("run").join("sessions").join(format!("{safe}.json"))
    }

    /// 지난 대화에 이번 물음을 더한 것. 현황이 든 지시문은 매번 새것으로 바꾼다.
    fn messages(&self, req: &Req, id: &str) -> Vec<Value> {
        let mut list: Vec<Value> = std::fs::read_to_string(self.memory(id)).map(|t| parse(&t)).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        list.retain(|m| m["role"] != "system");
        if !req.system.is_empty() {
            list.insert(0, json!({"role": "system", "content": req.system}));
        }
        let mut text = req.prompt.clone();
        if let Some(s) = &req.schema {
            text.push_str(&shape::ask_for(s));
        }
        list.push(json!({"role": "user", "content": text}));
        list
    }

    fn body(&self, req: &Req, messages: &[Value], tools: &Value) -> Value {
        let mut b = json!({"messages": messages, "stream": true, "stream_options": {"include_usage": true}});
        if let Some(m) = [req.model.as_str(), st(&self.conf["model"])].into_iter().find(|m| !m.is_empty() && menu::writes(m)) {
            b["model"] = json!(m);
        } else if self.here() {
            // 고를 줄이 없을 때에도 모델 서버가 첫 항목(음성 등)을 고르지 않게 한다.
            if let [only] = self.models().as_slice() {
                b["model"] = json!(only);
            }
        }
        for k in ["temperature", "max_tokens", "top_p"] {
            if !self.conf[k].is_null() {
                b[k] = self.conf[k].clone();
            }
        }
        if !tools.is_null() {
            b["tools"] = tools.clone();
        }
        b
    }

    /// 부탁을 보내고 오는 줄을 받는다. 기다리는 동안에도 멈출 수 있게 딴 스레드에서 읽는다.
    fn post(&self, body: Value, limit: Duration) -> Receiver<Result<String, (u16, String)>> {
        let (tx, rx) = channel();
        let mut ask = outside::agent(0, limit).post(format!("{}/chat/completions", self.base)).config().timeout_global(Some(limit)).build();
        if let Some(k) = self.key() {
            ask = ask.header("Authorization", format!("Bearer {k}"));
        }
        std::thread::spawn(move || {
            let r = match ask.header("Accept", "text/event-stream").send_json(body) {
                Ok(r) => r,
                Err(e) => return drop(tx.send(Err((0, e.to_string())))),
            };
            let status = r.status().as_u16();
            let mut from = BufReader::new(r.into_body().into_reader());
            if status != 200 {
                let mut text = String::new();
                let _ = (&mut from).take(4000).read_to_string(&mut text);
                return drop(tx.send(Err((status, text))));
            }
            for line in from.lines().map_while(Result::ok) {
                if tx.send(Ok(line)).is_err() {
                    break; // 멈추라고 했다
                }
            }
        });
        rx
    }
}

/// 한 번 부른 답: 글과, 부르려는 도구들.
#[derive(Default)]
struct Said {
    text: String,
    calls: Vec<(String, String, String)>,
}

impl Said {
    /// 흘러오는 조각 하나를 붙인다.
    fn add(&mut self, m: &Value, usage: &mut Value, on: &mut dyn FnMut(Event), stream: bool) {
        for (to, n) in [("input_tokens", &m["usage"]["prompt_tokens"]), ("output_tokens", &m["usage"]["completion_tokens"])] {
            usage[to] = json!(int(&usage[to]) + int(n));
        }
        for d in m["choices"].as_array().into_iter().flatten().map(|c| &c["delta"]) {
            if let Some(piece) = d["content"].as_str().filter(|p| !p.is_empty()) {
                self.text.push_str(piece);
                if stream {
                    on(Event::Delta(piece.into()));
                }
            }
            for c in d["tool_calls"].as_array().into_iter().flatten() {
                let i = int(&c["index"]).clamp(0, 63) as usize;
                if self.calls.len() <= i {
                    self.calls.resize(i + 1, Default::default());
                }
                let call = &mut self.calls[i];
                for (slot, v) in [(&mut call.0, &c["id"]), (&mut call.1, &c["function"]["name"])] {
                    if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                        *slot = s.into();
                    }
                }
                call.2.push_str(st(&c["function"]["arguments"]));
            }
        }
    }

    fn message(&self) -> Value {
        let mut m = json!({"role": "assistant", "content": self.text});
        if !self.calls.is_empty() {
            let call = |(id, name, args): &(String, String, String)| json!({"id": id, "type": "function", "function": {"name": name, "arguments": if args.is_empty() { "{}" } else { args }}});
            m["tool_calls"] = self.calls.iter().map(call).collect();
        }
        m
    }
}

/// 일 하나를 도는 동안 들고 있는 것.
struct Job<'a> {
    app: &'a A,
    ai: &'a Local,
    req: &'a Req,
    stop: &'a Stop,
    start: Instant,
    usage: Value,
}

impl Job<'_> {
    fn over(&self) -> Result<Duration, (Fail, String)> {
        if self.stop.is() {
            return Err((Fail::Stopped, String::new()));
        }
        let late = || (Fail::Timeout, format!("{}초 안에 끝나지 않았어요.", self.req.limit.as_secs()));
        self.req.left(self.app, self.start).ok_or_else(late)
    }

    /// 한 번 부른다. 서버가 모르는 옵션을 싫어하면 하나씩 빼고 다시 해 본다.
    fn ask(&mut self, messages: &[Value], tools: &mut Value, on: &mut dyn FnMut(Event)) -> Result<Said, (Fail, String)> {
        let mut body = self.ai.body(self.req, messages, tools);
        'again: loop {
            let lines = self.ai.post(body.clone(), self.over()?);
            let mut said = Said::default();
            loop {
                self.over()?;
                let line = match lines.recv_timeout(Duration::from_millis(300)) {
                    Ok(Ok(l)) => l,
                    Ok(Err((400 | 422, _))) if body.as_object_mut().is_some_and(|b| b.shift_remove("stream_options").is_some()) => continue 'again,
                    Ok(Err((400 | 422, _))) if body.as_object_mut().is_some_and(|b| b.shift_remove("tools").is_some()) => {
                        *tools = Value::Null; // 도구를 못 쓰는 모델: 글로만 답하게 한다
                        continue 'again;
                    }
                    Ok(Err((0, why))) => return Err((Fail::Down, why)),
                    Ok(Err((code, why))) => return Err((fault::classify(&format!("HTTP {code} {why}")), format!("HTTP {code} {}", head(&why, 400)))),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return Ok(said),
                };
                match line.strip_prefix("data:").map(str::trim) {
                    Some("[DONE]") => return Ok(said),
                    Some(d) => said.add(&parse(d), &mut self.usage, on, self.req.stream),
                    None => {}
                }
            }
        }
    }

    /// 답이 나올 때까지 도구를 쓰며 주고받는다.
    fn talk(&mut self, messages: &mut Vec<Value>, on: &mut dyn FnMut(Event)) -> Result<String, (Fail, String)> {
        let tools_on = self.req.tools != Tools::None && !truthy(&self.ai.conf["no_tools"]);
        let bench = Toolbox::new(self.app, self.req, self.stop);
        let mut tools = if tools_on { bench.specs() } else { Value::Null };
        for turn in 0..TURNS {
            self.usage["turns"] = json!(turn + 1);
            if turn > 0 {
                on(Event::Gap);
            }
            let said = self.ask(messages, &mut tools, on)?;
            if !said.text.is_empty() {
                on(Event::Text(said.text.clone()));
            }
            messages.push(said.message());
            if said.calls.is_empty() {
                return Ok(said.text);
            }
            for (id, name, args) in &said.calls {
                let input = parse(args);
                on(Event::Tool { id: id.clone(), name: name.clone(), input: input.clone() });
                let done = bench.call(name, &input);
                let (ok, text) = (done.is_ok(), done.unwrap_or_else(|why| why));
                on(Event::ToolEnd { id: id.clone(), ok, text: head(&text, 2000) });
                messages.push(json!({"role": "tool", "tool_call_id": id, "content": text}));
            }
        }
        Err((Fail::Other, format!("{TURNS}번을 주고받아도 끝내지 못해 멈췄어요.")))
    }
}

impl Engine for Local {
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> &str {
        "openai"
    }
    fn label(&self) -> String {
        set::label_of(&self.conf, if self.here() { "로컬 모델" } else { &self.name })
    }
    fn auth(&self) -> Auth {
        if self.here() {
            Auth::Local
        } else {
            Auth::Key
        }
    }
    /// 내 PC 의 것은 꺼져 있어도 깔려 있으면 plop 이 켠다.
    fn available(&self) -> bool {
        match self.here() {
            true => !truthy(&self.conf["base_url"]) && app().is_some() || self.look().is_some(),
            false => self.key().is_some() && self.look().is_some(),
        }
    }
    fn place(&self) -> Option<String> {
        Some(self.base.clone())
    }
    fn models(&self) -> Vec<String> {
        set::models_of(&self.conf).or_else(|| self.look()).unwrap_or_default().into_iter().filter(|m| menu::writes(m)).collect()
    }

    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let started = Instant::now();
        if self.here() && self.ask_models().is_none() {
            turn_on();
            self.wait_up(stop);
        }
        let id = req.resume.clone().unwrap_or_else(|| token(32));
        on(Event::Session(id.clone()));
        let mut messages = self.messages(req, &id);
        let mut job = Job { app, ai: self, req, stop, start: started, usage: empty_usage() };
        let end = job.talk(&mut messages, on);
        let from = messages.len().saturating_sub(200);
        if let Err(e) = write_file(&self.memory(&id), json!(messages[from..]).to_string().as_bytes()) {
            crate::note!("로컬 AI 의 대화를 남기지 못했어요: {e}");
        }
        let mut usage = job.usage;
        usage["duration_ms"] = json!(started.elapsed().as_millis() as i64);
        let model = Some(req.model.clone()).filter(|m| !m.is_empty());
        let (text, fail, why) = match end {
            Ok(text) => (text, None, String::new()),
            Err((f, w)) => (String::new(), Some(f), w),
        };
        shaped(req, Outcome { text, fail, why, session: Some(id), model, usage, ..Default::default() })
    }
}

#[cfg(test)]
mod chat_model_tests {
    use super::*;

    #[test]
    fn chat_selection_uses_the_only_writable_model_and_preserves_explicit_choices() {
        let catalog = json!({"data":[{"id":"some-voice","type":"tts"}, {"id":"gradium/phonon-40m-multilingual"},
            {"id":"search-vector","type":"embeddings"}, {"id":"google/gemma-4-26b-a4b","type":"llm"}]});
        let available = Local::chat_models(&catalog);
        assert_eq!(available, ["google/gemma-4-26b-a4b"]);
        let ai = Local::new("local", json!({"base_url": LM_STUDIO, "models":["phonon-40m-multilingual",available[0]]}));
        let mut req = Req::new(Role::Talk, "hello");
        assert_eq!(ai.body(&req, &[], &Value::Null)["model"], available[0]);
        req.model = "my-other-chat".into();
        assert_eq!(ai.body(&req, &[], &Value::Null)["model"], "my-other-chat");
    }
}

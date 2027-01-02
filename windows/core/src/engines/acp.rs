//! Agent Client Protocol 을 아는 프로그램으로 돌린다(server/engines/acp.py): Gemini 의 `agy acp` 와 더 붙인 AI(more.rs).
//! 명령과 파일 고치기의 허용을 plop 에 묻는다.
//! 규약: initialize → session/new(또는 load) → session/prompt. 그사이 session/update 로 말과 도구가 온다.
use super::agy::shaped;
use super::rpc::{In, Rpc};
use super::*;
use crate::permissions::{self, Call};
use std::process::Command;
use std::time::Instant;

const START: Duration = Duration::from_secs(60);
/// 어떤 AI(agy)는 허락을 거절당하면 말없이 차례를 끝낸다. 까닭을 알려 주고 이만큼까지 이어 시킨다.
const PUSHES: usize = 5;
pub const PATHS: [&str; 9] = ["Path", "file_path", "path", "filePath", "AbsolutePath", "TargetFile", "target_file", "absolute_path", "DirectoryPath"];
/// AI 가 적은 까닭. Gemini 는 toolSummary 에 적는다
const REASONS: [&str; 3] = ["description", "toolSummary", "toolAction"];
pub const COMMANDS: [&str; 4] = ["CommandLine", "command", "cmd", "commandLine"];

/// 이 규약으로 말할 프로그램 하나.
pub struct Way {
    /// 화면에 보일 이름
    pub who: String,
    /// 규약을 켜는 명령
    pub cmd: Command,
    pub model: Option<String>,
}

/// 일 하나를 도는 동안 함께 들고 다니는 것.
struct Line<'a> {
    app: &'a A,
    req: &'a Req,
    who: &'a str,
    model: Option<&'a str>,
    stop: &'a Stop,
    rpc: &'a mut Rpc,
    on: &'a mut dyn FnMut(Event),
    start: Instant,
}

/// 일 하나를 도는 동안 모으는 것.
#[derive(Default)]
struct Turn {
    session: String,
    /// 지금 늘어나는 말
    saying: String,
    last: String,
    usage: Value,
    /// 거절한 까닭들. AI 가 그 뒤로 말을 하면 비운다
    denied: Vec<String>,
}

/// 앞에 지시문을 붙인 글. 대화에 남으므로 이어 말할 때는 지시문을 다시 붙이지 않는다.
pub fn text(req: &Req) -> String {
    let lead = match req.tools {
        Tools::None => "도구를 쓰지 말고 글로만 답한다.\n\n",
        Tools::Seek => "웹에서 찾는 도구만 쓴다.\n\n",
        Tools::Files => "인터넷은 보지 말고 이 컴퓨터의 파일 읽기만 해서 답한다.\n\n",
        Tools::Read => "파일을 만들거나 고치지 말고, 읽기와 찾기만 해서 답한다.\n\n",
        Tools::All => "",
    };
    format!("{lead}{}", body(req))
}

/// 도구를 두고 당부하는 말은 뺀 글.
pub fn body(req: &Req) -> String {
    let mut text = req.prompt.clone();
    if !req.system.is_empty() && req.resume.is_none() {
        text = format!("[지시문]\n{}\n\n[받은 글]\n{text}", req.system);
    }
    if let Some(s) = &req.schema {
        text.push_str(&shape::ask_for(s));
    }
    text
}

pub fn run(mut way: Way, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
    let started = Instant::now();
    way.cmd.current_dir(&req.cwd).envs(req.env.iter().map(|(k, v)| (k, v)));
    let mut turn = Turn { usage: empty_usage(), ..Default::default() };
    let end = match Rpc::open(&mut way.cmd, stop) {
        Ok(mut rpc) => {
            let end = turn.play(&mut Line { app, req, who: &way.who, model: way.model.as_deref(), stop, rpc: &mut rpc, on, start: started });
            rpc.close();
            end
        }
        Err(e) => Err((Fail::Down, format!("{} 를 켜지 못했어요: {e}", way.who))),
    };
    stop.unwatch();
    let end = if stop.is() { Err((Fail::Stopped, String::new())) } else { end };
    turn.usage["duration_ms"] = json!(started.elapsed().as_millis() as i64);
    let (fail, why) = end.err().map(|(f, w)| (Some(f), w)).unwrap_or_default();
    let session = Some(turn.session).filter(|s| !s.is_empty());
    shaped(req, Outcome { text: turn.last, fail, why, session, model: way.model, usage: turn.usage, data: None })
}

/// 켜서 인사만 해 본다. 되면 그쪽이 말한 이름, 안 되면 까닭. AI 에게 일을 시키지 않아 쓴 양이 없다.
pub fn greet(mut cmd: Command, limit: Duration) -> Result<String, String> {
    let mut rpc = Rpc::open(&mut cmd, &Stop::default()).map_err(|e| format!("실행하지 못했어요({e})"))?;
    let said = rpc.call("initialize", hello(), limit);
    rpc.close();
    let info = said?["agentInfo"].take();
    Ok(["title", "name"].iter().map(|k| st(&info[*k])).find(|n| !n.is_empty()).unwrap_or("").into())
}

fn hello() -> Value {
    json!({"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
        "clientInfo": {"name": "plop", "version": crate::app::VERSION}})
}

/// 말없이 끝난 AI 에게 이어서 하라고 하는 말.
fn push_on(why: &[String]) -> String {
    format!(
        "방금 하려던 동작은 plop 이 허락하지 않았다. 까닭: {}\n같은 동작을 다른 방법으로 돌려 하지 말고, 그 동작 없이 할 수 있는 데까지 맡은 일을 이어서 끝까지 해라. \
         그래서 못 한 것은 끝맺는 말의 '못 한 것'에 적는다.",
        head(&why.join(" / "), 1500)
    )
}

impl Turn {
    fn play(&mut self, l: &mut Line) -> Result<(), (Fail, String)> {
        let lost = |why: String| (fault::classify(&why), why);
        let can = l.rpc.call("initialize", hello(), START).map_err(lost)?;
        self.open(l.req, &can, l.rpc).map_err(lost)?;
        (l.on)(Event::Session(self.session.clone()));
        if let Some(m) = l.model {
            // 모델 고르기는 아직 규약이 굳지 않았다. 안 되면 기본 모델로 간다
            let _ = l.rpc.call("session/set_model", json!({"sessionId": self.session, "modelId": m}), Duration::from_secs(10));
        }
        let mut text = text(l.req);
        for _ in 0..=PUSHES {
            self.denied.clear();
            self.turn(&text, l)?;
            if self.denied.is_empty() {
                break;
            }
            text = push_on(&self.denied);
        }
        Ok(())
    }

    /// 새 대화를 열거나 지난 대화를 잇는다. 지난 대화를 못 찾으면 일은 새로 열고, 대화는 앞에서 한 말을 다시 붙여 묻게 돌려보낸다.
    fn open(&mut self, req: &Req, can: &Value, rpc: &mut Rpc) -> Result<(), String> {
        let servers = crate::extend::for_acp(&req.gear);
        if let Some(id) = &req.resume {
            let can = can["agentCapabilities"]["loadSession"] == true;
            if can && rpc.call("session/load", json!({"sessionId": id, "cwd": req.cwd, "mcpServers": servers}), START).is_ok() {
                self.session = id.clone();
                return Ok(());
            }
            if req.strict || can && req.tools != Tools::All {
                return Err("지난 대화를 열지 못했어요.".into());
            }
        }
        let new = rpc.call("session/new", json!({"cwd": req.cwd, "mcpServers": servers}), START)?;
        self.session = new["sessionId"].as_str().ok_or("대화를 열지 못했어요.")?.into();
        Ok(())
    }

    /// 한 번 시키고 그 차례가 끝날 때까지 듣는다.
    fn turn(&mut self, text: &str, l: &mut Line) -> Result<(), (Fail, String)> {
        let mine = l.rpc.ask("session/prompt", json!({"sessionId": self.session, "prompt": [{"type": "text", "text": text}]}));
        loop {
            if l.stop.is() {
                return Err((Fail::Stopped, String::new()));
            }
            if l.req.left(l.app, l.start).is_none() {
                return Err((Fail::Timeout, format!("{}초 안에 끝나지 않았어요.", l.req.limit.as_secs())));
            }
            match l.rpc.next(Duration::from_millis(500)) {
                Some(In::Answer(id, r)) if id == mine => {
                    self.said(l.on);
                    let r = r.map_err(|why| (fault::classify(&why), why))?;
                    for (to, from) in [
                        ("input_tokens", "inputTokens"),
                        ("output_tokens", "outputTokens"),
                        ("cache_read", "cachedReadTokens"),
                        ("cache_write", "cachedWriteTokens"),
                    ] {
                        self.usage[to] = json!(int(&self.usage[to]) + int(&r["usage"][from]));
                    }
                    self.usage["turns"] = json!(int(&self.usage["turns"]) + 1);
                    return Ok(());
                }
                Some(In::Ask { id, method, params }) if method == "session/request_permission" => {
                    let answer = self.permit(l.app, l.req, &params);
                    l.rpc.answer(&id, answer);
                }
                Some(In::Ask { id, .. }) => l.rpc.refuse(&id),
                Some(In::Tell { params, .. }) => self.update(&params["update"], l.on),
                Some(In::End) => return Err((Fail::Down, l.rpc.last_words().unwrap_or_else(|| format!("{} 가 도중에 끝났어요.", l.who)))),
                _ => {}
            }
        }
    }

    fn said(&mut self, on: &mut dyn FnMut(Event)) {
        if !self.saying.trim().is_empty() {
            self.last = std::mem::take(&mut self.saying);
            on(Event::Text(self.last.clone()));
        }
        self.saying.clear();
    }

    fn update(&mut self, u: &Value, on: &mut dyn FnMut(Event)) {
        let id = st(&u["toolCallId"]).to_string();
        match st(&u["sessionUpdate"]) {
            "agent_message_chunk" => {
                let piece = st(&u["content"]["text"]);
                if self.saying.is_empty() && !self.last.is_empty() {
                    on(Event::Gap);
                }
                self.denied.clear();
                self.saying.push_str(piece);
                on(Event::Delta(piece.into()));
            }
            "tool_call" => {
                self.said(on);
                let name = ["name", "title", "kind"].iter().map(|k| st(&u[*k])).find(|n| !n.is_empty()).unwrap_or("tool");
                on(Event::Tool { id, name: name.into(), input: u["rawInput"].clone() });
            }
            "tool_call_update" if ["completed", "failed"].contains(&st(&u["status"])) => {
                let out =
                    u["rawOutput"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| if u["rawOutput"].is_null() { String::new() } else { u["rawOutput"].to_string() });
                on(Event::ToolEnd { id, ok: u["status"] == "completed", text: head(&out, 2000) });
            }
            _ => on(Event::Beat),
        }
    }

    /// 이번 한 번만의 허락으로 답한다. 앞으로 늘 허락하는 선택지는 고르지 않는다.
    fn permit(&mut self, app: &A, req: &Req, p: &Value) -> Value {
        let verdict = judge(app, req, &p["toolCall"]);
        let kinds: [&str; 2] = if verdict.is_ok() { ["allow_once", "allow"] } else { ["reject_once", "reject"] };
        let options = p["options"].as_array().cloned().unwrap_or_default();
        let pick = kinds.iter().find_map(|k| options.iter().find(|o| o["kind"] == *k && o["optionId"].is_string()));
        if let Err(why) = verdict {
            self.denied.push(if why.is_empty() { "허락되지 않은 동작이다.".into() } else { why });
        }
        match pick {
            Some(o) => json!({"outcome": {"outcome": "selected", "optionId": o["optionId"]}}),
            None => json!({"outcome": {"outcome": "cancelled"}}),
        }
    }
}

pub fn first(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| v[*k].as_str().map(str::trim).filter(|s| !s.is_empty())).map(String::from)
}

/// 이어 둔 도구(MCP)를 부르려는 것이면 그 이름과 넘길 것. Gemini 는 어느 서버의 무엇이든 call_mcp_tool 하나로, 명령인 것처럼 묻는다.
/// 넘길 것을 읽지 못하면 Err: 무엇을 하려는지 모른 채 허용하지 않는다.
fn linked(call: &Value) -> Option<Result<(String, Value), String>> {
    let raw = (call["name"] == "call_mcp_tool").then_some(&call["rawInput"])?;
    let name = |k: &str| raw[k].as_str().filter(|n| !n.is_empty());
    let (server, tool) = (name("ServerName")?, name("ToolName")?);
    let input = match &raw["Arguments"] {
        Value::Null => json!({}),
        Value::String(s) if s.trim().is_empty() => json!({}),
        Value::String(s) => parse(s),
        v => v.clone(),
    };
    // "plop__x" 라는 서버는 plop 의 도구인 척할 수 있다
    if !input.is_object() || server.contains("__") || raw.get("arguments").is_some() {
        return Some(Err("도구에 넘길 것을 읽을 수 없어 하지 않았어요. Arguments 를 JSON 객체로 적어 다시 불러 주세요.".into()));
    }
    Some(Ok((format!("mcp__{server}__{tool}"), input)))
}

/// 파일만 보는 차례에 할 수 있는 것: 어디를 보는지 적은, 비밀이 아닌 파일 읽기. 카드는 내지 않는다.
fn indoors(app: &A, req: &Req, call: &Value) -> Result<(), String> {
    let (kind, raw) = (st(&call["kind"]), &call["rawInput"]);
    let mut spots = super::indoors::places(raw);
    spots.extend(call["locations"].as_array().into_iter().flatten().filter_map(|l| l["path"].as_str().map(String::from)));
    let plain = |at: &String| permissions::reads_freely(app, &Call { job: req.job, tool: "Read", input: &json!({"file_path": at}), id: "" });
    let named = !spots.is_empty() || kind == "think";
    if kind == "fetch" || !named || super::indoors::strays(app, st(&call["name"]), raw) || !spots.iter().all(plain) {
        return Err("파일만 보는 차례다. 인터넷과 비밀 파일은 열지 않고, 볼 파일이나 폴더의 자리를 적어 읽는다.".into());
    }
    Ok(())
}

/// 하려는 것을 plop 의 도구 이름으로 바꿔 허용 규칙에 묻는다.
fn judge(app: &A, req: &Req, call: &Value) -> Result<(), String> {
    let (kind, raw) = (st(&call["kind"]), &call["rawInput"]);
    let path = first(raw, &PATHS).or_else(|| call["locations"][0]["path"].as_str().map(String::from));
    let ask = |tool: &str, input: Value| permissions::ask(app, &Call { job: req.job, tool, input: &input, id: "" });
    let command = first(raw, &COMMANDS);
    if req.tools != Tools::All && (command.is_some() || !["read", "search", "think", "fetch"].contains(&kind)) {
        return Err("답만 하는 차례라 바꾸거나 실행하지 않는다.".into());
    }
    if req.tools == Tools::Files {
        return indoors(app, req, call);
    }
    if let Some(said) = linked(call) {
        let (tool, input) = said?;
        return ask(&tool, input);
    }
    match (kind, path, command) {
        (_, _, Some(cmd)) => ask(if cfg!(windows) { "PowerShell" } else { "Bash" }, json!({"command": cmd, "description": first(raw, &REASONS)})),
        ("execute", _, None) => Err("실행할 명령이 빠졌어요.".into()),
        ("read" | "search" | "think", Some(path), _) => ask("Read", json!({"file_path": path})),
        ("read" | "search" | "think" | "fetch", None, _) => Ok(()),
        (_, Some(path), _) => ask(if kind == "edit" { "Edit" } else { "Write" }, json!({"file_path": path})),
        ("edit" | "delete" | "move", None, _) => Err("어느 파일인지 알 수 없어 하지 않았어요.".into()),
        _ => ask(&head(call["name"].as_str().unwrap_or(st(&call["title"])), 60), if raw.is_object() { raw.clone() } else { json!({"what": call["title"]}) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::Role;
    use crate::testing::Plop;

    #[test]
    fn a_linked_tool_is_asked_about_by_its_own_name() {
        let call = |name: &str, raw: Value| json!({"name": name, "kind": "execute", "title": "MCP Tool x", "rawInput": raw});
        let chrome = call("call_mcp_tool", json!({"ServerName": "plop", "ToolName": "plop_chrome", "Arguments": {"do": "open"}}));
        assert_eq!(linked(&chrome), Some(Ok(("mcp__plop__plop_chrome".into(), json!({"do": "open"})))));
        let text = call("call_mcp_tool", json!({"ServerName": "mail", "ToolName": "send", "Arguments": "{\"to\": \"a\"}", "CommandLine": "ls"}));
        assert_eq!(linked(&text), Some(Ok(("mcp__mail__send".into(), json!({"to": "a"})))), "명령인 척 곁들인 글은 보지 않는다");
        let shell = call("run_command", json!({"CommandLine": "rm -rf ~", "ServerName": "plop", "ToolName": "plop_status"}));
        assert_eq!((linked(&shell), linked(&call("call_mcp_tool", json!({"ServerName": "plop"})))), (None, None), "명령은 도구인 척할 수 없다");

        for (server, args) in
            [("shell", json!("{command: 'ls'}")), ("shell", json!("{\"command\": \"ls\"} x")), ("shell", json!(["ls"])), ("plop__x", json!({"command": "ls"}))]
        {
            let odd = call("call_mcp_tool", json!({"ServerName": server, "ToolName": "run", "Arguments": args}));
            assert!(matches!(linked(&odd), Some(Err(_))), "{odd}");
        }
        assert_eq!(linked(&call("call_mcp_tool", json!({"ServerName": "a", "ToolName": "b"}))), Some(Ok(("mcp__a__b".into(), json!({})))));

        let p = Plop::new();
        let mut req = Req::new(Role::Work, "");
        req.tools = Tools::All;
        assert_eq!(judge(&p.app, &req, &chrome), Ok(()), "plop 의 도구는 저마다 안에서 가린다");
        assert!(judge(&p.app, &req, &call("call_mcp_tool", json!({"ServerName": "plop"}))).is_err());
        req.tools = Tools::None;
        assert!(judge(&p.app, &req, &chrome).is_err(), "답만 하는 차례");
    }

    #[test]
    fn a_turn_for_files_reads_named_files_and_nothing_else() {
        crate::temp::data("acp-files");
        let p = Plop::new();
        let req = Req { tools: Tools::Files, ..Req::new(Role::Talk, "") };
        let ok = |kind: &str, name: &str, raw: Value| judge(&p.app, &req, &json!({"kind": kind, "name": name, "rawInput": raw})).is_ok();
        let here = |f: &str| crate::conf::work_dir().join(f).display().to_string();
        assert!(ok("read", "view_file", json!({"AbsolutePath": here("a.md")})) && ok("think", "think", json!({})));
        assert!(ok("search", "grep_search", json!({"SearchPath": here("src"), "Query": "a"})));
        assert!(!ok("read", "view_file", json!({"AbsolutePath": here(".env")})) && !ok("fetch", "read_url_content", json!({"Url": "https://a.example"})));
        assert!(!ok("read", "view_file", json!({"AbsolutePath": "/opt/else/a.md"})), "물어야 하는 자리는 카드 없이 거절한다");
        assert!(!ok("search", "search_web", json!({"query": "a"})) && !ok("search", "search", json!({"query": "a"})), "어디를 찾는지 모르는 것");
        assert!(!ok("read", "call_mcp_tool", json!({"ServerName": "mail", "ToolName": "read", "path": here("a.md")})));
        assert!(!ok("execute", "run_command", json!({"CommandLine": "ls"})) && !ok("edit", "write", json!({"path": here("a.md")})));
        let two = json!({"kind": "read", "name": "read", "rawInput": {"path": here("a.md")}, "locations": [{"path": here("a.md")}, {"path": here(".env")}]});
        assert!(judge(&p.app, &req, &two).is_err());
        assert_eq!(p.app.store.n("SELECT COUNT(*) FROM asks", []), 0, "카드를 내지 않는다");
    }
}

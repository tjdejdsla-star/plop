//! Codex(`codex app-server`, ChatGPT 로그인). server/engines/codex.py 의 자리.
//! Mac 판이 쓰던 `codex exec` 는 허용을 묻지 못해 막힌 동작이 그냥 실패하고, 글자가 늘어나는 것도 주지 않는다.
//! app-server 는 둘 다 되어, 하려는 동작마다 plop 의 허용 규칙을 거치게 할 수 있다.
use super::codex_read::Reader;
use super::find::{self, Look, Program};
use super::link::Maker;
use super::rpc::{In, Rpc};
use super::*;
use crate::conf;
use crate::hands::{self, Hand};
use crate::permissions::{self, Call};
use std::sync::LazyLock;
use std::time::Instant;

const LOOK: Look = Look { name: "codex", env: "PLOP_CODEX", dirs: installed, inside: in_desktop_app };

/// 같은 설치를 Codex 폴더의 짧은 이름(C:\Users\1A2B~1)으로 한 번 더. 설치 스크립트가 부르는 tar 는 그 PC 의 글자표에 없는 글자가 든 자리를 열지 못한다.
const SHORT_HOME: &str = r#"$d = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { "$env:USERPROFILE\.codex" }
$null = New-Item -ItemType Directory -Force $d
$env:CODEX_HOME = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($d).ShortPath
irm https://chatgpt.com/codex/install.ps1 | iex"#;

pub const MAKER: Maker = Maker {
    id: "codex",
    kind: "codex",
    name: "Codex",
    look: LOOK,
    install: [&["irm https://chatgpt.com/codex/install.ps1 | iex", SHORT_HOME], &["curl -fsSL https://chatgpt.com/codex/install.sh | sh"]],
    status: &["login", "status"],
    signed: |o| {
        let said = format!("{}{}", o.out, o.err).to_lowercase();
        Some(o.code == 0 && said.contains("logged in") && !said.contains("not logged in"))
    },
    login: &["login"],
    whose: "브라우저에서 ChatGPT 계정으로",
    app: ("ChatGPT", &["OpenAI."]),
    bundles: &["ChatGPT", "Codex"],
    profile: "CODEX_HOME",
};

/// 켜지고 첫 답을 하기까지.
const START: Duration = Duration::from_secs(60);
const MODELS: Duration = Duration::from_secs(1800);
/// 목록을 받지 못했을 때(로그인 전). 고를 때마다 몇 초씩 다시 묻지 않게.
const NO_MODELS: Duration = Duration::from_secs(60);
/// 맡긴 일이 이만큼 길어지면 앞을 간추린다. 그냥 두면 도구를 부를 때마다 쌓인 것을 모두 다시 읽는다.
const COMPACT_AT: i64 = 160_000;
/// 다른 열쇠로 돌릴 때 Codex 에 더해 주는 곳의 이름과, 그 열쇠를 건네는 환경 변수.
const VIA: &str = "plop";
const VIA_KEY: &str = "PLOP_VIA_KEY";
/// 인터넷이 끊기면 Codex 는 이어질 때까지 끝없이 기다린다. 묻고 답하는 사람은 곧 알아야 하고, 하던 일은 잠깐 끊긴 것쯤 넘긴다.
const BRIEF: Duration = Duration::from_secs(10);
const PATIENT: Duration = Duration::from_secs(180);
/// 화면을 누르는 것. 무엇을 누르는지 plop 이 알 수 없어 어떤 일에도 켜지 않는다.
const PRESS: [&str; 3] = ["features.computer_use", "features.browser_use", "features.in_app_browser"];
/// ChatGPT 앱이 Codex 설정에 달아 둔 서버. 브라우저를 직접 다뤄 위의 것과 같은 까닭으로 끈다. 없는 사람의 설정이 깨지지 않게 돌릴 것도 적는다.
const NO_REPL: &str = "mcp_servers.node_repl={command=\"false\",enabled=false}";
/// plop 의 일에는 쓰지 않는 것. 켜 두면 허용을 거치지 않고 창을 띄우거나 밖에 말을 보낼 수 있다.
const OFF: [&str; 3] = ["features.chronicle", "features.plugins", "features.apps"];

/// 공식 설치 스크립트가 두는 자리.
fn installed() -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    local.map(|d| d.join("Programs").join("OpenAI").join("Codex").join("bin")).into_iter().collect()
}

/// macOS 의 ChatGPT 앱과 Codex 앱에 든 것. 윈도우의 것은 스토어가 막아 다른 프로그램이 띄울 수 없다.
fn in_desktop_app() -> Vec<PathBuf> {
    let spots = ["Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex", "Contents/Resources/codex"];
    let apps = find::bundles(MAKER.bundles);
    apps.iter().flat_map(|a| spots.iter().map(move |s| a.join(s))).filter(|p| p.is_file()).collect()
}

pub struct Codex {
    name: String,
    conf: Value,
}

/// 고를 수 있는 모델 하나.
#[derive(Clone)]
struct Model {
    id: String,
    name: String,
    efforts: Vec<String>,
}

/// 프로그램 자리와 계정마다: 물어본 때와 모델 목록. 목록을 묻는 데 몇 초 걸려 잠깐 기억한다.
type Listed = Vec<(String, Instant, Vec<Model>)>;
static SEEN: LazyLock<Mutex<Listed>> = LazyLock::new(Mutex::default);

/// 화면에 보일 이름과 고를 수 있는 노력. 목록을 한 번 물어본 뒤에 안다.
pub fn label(id: &str) -> (String, Vec<String>) {
    let seen = SEEN.lock();
    let known = seen.iter().flat_map(|(_, _, l)| l).find(|m| m.id == id);
    known.map(|m| (m.name.clone(), m.efforts.clone())).unwrap_or_else(|| (crate::models::codex_label(id), vec![]))
}

impl Codex {
    pub fn new(name: &str, conf: Value) -> Codex {
        Codex { name: name.into(), conf }
    }

    fn program(&self) -> Option<Program> {
        find::program(&LOOK, st(&self.conf["bin"]))
    }

    /// Codex 의 설정과 꾸러미가 있는 폴더.
    fn home(&self) -> PathBuf {
        set::profile_dir(&self.conf).or(std::env::var_os("CODEX_HOME").map(PathBuf::from)).unwrap_or_else(|| conf::home().join(".codex"))
    }

    fn command(&self, p: &Program, hand: Option<Hand>) -> std::process::Command {
        let mut c = p.command();
        c.args(set::extra_args(&self.conf)).arg("app-server");
        let hand = hands::codex(hand).unwrap_or_default();
        c.args(PRESS.iter().flat_map(|k| ["-c".into(), format!("{k}=false")])).args(["-c", NO_REPL]);
        if self.conf["lean"] != false {
            let off = OFF.iter().filter(|k| !hand.iter().any(|h| h.starts_with(*k)));
            c.args(off.flat_map(|k| ["-c".into(), format!("{k}=false")]));
            c.args(["-c", "notify=[]"]);
        } else if let Some(off) = hands::no_screen(&self.home()) {
            c.args(["-c", &off]);
        }
        c.args(hand.iter().flat_map(|h| ["-c", h]));
        if !truthy(&self.conf["use_api_key"]) {
            c.env_remove("OPENAI_API_KEY");
        }
        if let Some(d) = set::profile_dir(&self.conf) {
            c.env(MAKER.profile, d).env_remove("CODEX_API_KEY");
        }
        c.envs(set::via(&self.conf).map(|v| (VIA_KEY, v.key)));
        c
    }

    /// 켜고 인사까지 한다.
    fn open(&self, cmd: &mut std::process::Command, stop: &Stop) -> Result<Rpc, String> {
        let mut rpc = Rpc::open(cmd, stop).map_err(|e| format!("Codex 를 켜지 못했어요: {e}"))?;
        let me = json!({"name": "plop", "title": "plop", "version": crate::app::VERSION});
        rpc.call("initialize", json!({"clientInfo": me, "capabilities": null}), START)?;
        rpc.tell("initialized");
        Ok(rpc)
    }

    /// 하나만 묻고 닫는다.
    fn query(&self, asks: &[(&str, Value)]) -> Option<Vec<Value>> {
        let mut rpc = self.open(self.command(&self.program()?, None).current_dir(conf::home()), &Stop::default()).ok()?;
        let got = asks.iter().map(|(m, p)| rpc.call(m, p.clone(), Duration::from_secs(20)).unwrap_or_default()).collect();
        rpc.close();
        Some(got)
    }

    fn list(&self) -> Vec<Model> {
        let key = format!("{:?}{}", self.program().map(|p| p.place), self.conf["profile"]);
        if let Some((_, _, l)) = SEEN.lock().iter().find(|(k, at, l)| *k == key && at.elapsed() < if l.is_empty() { NO_MODELS } else { MODELS }) {
            return l.clone();
        }
        let got = self.query(&[("model/list", json!({"limit": 50}))]).and_then(|l| l.into_iter().next()).unwrap_or_default();
        let model = |m: &Value| Model {
            id: st(&m["model"]).into(),
            name: st(&m["displayName"]).into(),
            efforts: m["supportedReasoningEfforts"].as_array().into_iter().flatten().map(|e| st(&e["reasoningEffort"]).to_string()).collect(),
        };
        let list: Vec<Model> = got["data"].as_array().into_iter().flatten().filter(|m| m["hidden"] != true && !st(&m["model"]).is_empty()).map(model).collect();
        let mut seen = SEEN.lock();
        seen.retain(|(k, ..)| *k != key);
        seen.push((key, Instant::now(), list.clone()));
        list
    }

    /// 쓸 모델. 정하지 않았고 Codex 설정의 모델을 이 계정이 못 쓰면(ChatGPT 앱이 적어 둔 것) 목록의 첫 모델.
    fn model(&self, req: &Req) -> Option<String> {
        let set = [req.model.as_str(), st(&self.conf["model"])].into_iter().find(|m| !m.is_empty());
        if let Some(m) = set {
            return Some(m.into());
        }
        let text = std::fs::read_to_string(self.home().join("config.toml")).ok()?;
        let line = text.lines().take_while(|l| !l.starts_with('[')).find_map(|l| l.trim().strip_prefix("model")?.trim_start().strip_prefix('='))?;
        let written = line.trim().trim_matches('"').to_string();
        let can = self.list();
        (!can.is_empty() && !can.iter().any(|m| m.id == written)).then(|| can[0].id.clone())
    }

    /// 대화를 열거나 이어 간다.
    fn thread(&self, req: &Req) -> (&'static str, Value) {
        let (sandbox, ask) = match req.tools {
            // Codex 의 울타리도 샌드박스라 일 샌드박스 안에서는 겹쳐 걸 수 없다. 쓸 자리는 바깥 상자가 막는다
            Tools::All if cage::on() || req.only.is_some() => ("danger-full-access", "untrusted"),
            // 안전한 읽기 말고는 하나씩 plop 에 묻는다: 작업 폴더 안의 지우기도 plop 의 규칙을 거치게
            Tools::All => ("workspace-write", "untrusted"),
            // 윈도우의 Codex 는 따로 세운 울타리가 없으면 읽는 명령까지 묻지도 않고 막는다. 묻게 하고 읽는 것만 들인다(permit)
            Tools::Read | Tools::Files if cfg!(windows) => ("read-only", "untrusted"),
            _ => ("read-only", "never"),
        };
        let mut p = json!({
            "cwd": req.cwd, "sandbox": sandbox, "approvalPolicy": ask, "approvalsReviewer": "user", "model": self.model(req),
            // Codex 는 터미널을 열지 않고 명령을 돌린다. 이 이름을 모르는 판은 그냥 넘긴다(명령줄로 주면 켜지지 않는다)
            "config": {"features.unified_exec_tty": false},
        });
        if let size @ 1.. = self.conf["compact_at"].as_i64().unwrap_or(COMPACT_AT) {
            p["config"]["model_auto_compact_token_limit"] = json!(size);
        }
        if let Some(via) = set::via(&self.conf) {
            let base = via.base.unwrap_or_else(|| "https://api.openai.com/v1".into());
            p["config"]["model_provider"] = json!(VIA);
            p["config"][format!("model_providers.{VIA}")] = json!({"name": "plop", "base_url": base, "env_key": VIA_KEY, "wire_api": "responses"});
        }
        // 열쇠가 든 설정이라 명령줄이 아니라 이 글로 준다
        for (name, server) in crate::extend::for_codex(&req.gear) {
            p["config"][name] = server;
        }
        if req.tools == Tools::Files {
            p["config"]["web_search"] = json!("disabled");
        } else if req.tools != Tools::None && permissions::web_open() {
            p["config"]["web_search"] = json!("live"); // 정하지 않으면 모아 둔 옛 글에서만 찾는다
        }
        if !req.system.is_empty() {
            p["developerInstructions"] = json!(req.system);
        }
        match &req.resume {
            Some(id) => {
                p["threadId"] = json!(id);
                p["excludeTurns"] = json!(true);
                (if req.fork { "thread/fork" } else { "thread/resume" }, p)
            }
            None => {
                if matches!(req.history, ThreadHistory::TemporaryReview) && req.role == Role::Work && !req.fork {
                    p["ephemeral"] = json!(true);
                }
                ("thread/start", p)
            }
        }
    }

    fn prompt(req: &Req) -> String {
        let mut text = req.prompt.clone();
        if req.tools == Tools::None {
            text = format!("도구를 쓰지 말고 글로만 답한다.\n\n{text}");
        }
        if let Some(s) = &req.schema {
            text.push_str(&shape::ask_for(s)); // 이 AI 의 답 모양 옵션은 빠질 수 있는 칸을 받지 않아 글로 부탁한다
        }
        text
    }

    /// 새 작업으로 열고 이름이 비어 있을 때만 붙인다.
    fn new_name<'a>(req: &'a Req, opened: &Value) -> Option<&'a str> {
        if req.role != Role::Work || req.resume.is_some() || req.fork || !st(&opened["thread"]["name"]).trim().is_empty() {
            return None;
        }
        match &req.history {
            ThreadHistory::Named(name) if !name.is_empty() => Some(name),
            _ => None,
        }
    }

    /// 한 차례를 끝까지 듣는다. 도중에 끊기면 까닭.
    fn play(&self, app: &A, req: &Req, rpc: &mut Rpc, read: &mut Reader, on: &mut dyn FnMut(Event), stop: &Stop) -> Result<(), (Fail, String)> {
        let lost = |why: String| (fault::classify(&why), why);
        let (method, mut params) = self.thread(req);
        if req.tools == Tools::Files {
            let set = rpc.call("config/read", json!({"includeLayers": false, "cwd": req.cwd}), START).map_err(lost)?;
            for name in linked(&set["config"]).map_err(|why| (Fail::Other, why))? {
                params["config"][name] = json!(false);
            }
        }
        let opened = rpc.call(method, params, START).map_err(lost)?;
        let id = st(&opened["thread"]["id"]).to_string();
        // 이름을 지원하지 않는 이전 Codex도 첫 차례는 그대로 실행한다. 이어 가거나 가져온 대화는 건드리지 않는다.
        if let Some(name) = Self::new_name(req, &opened).filter(|_| !id.is_empty()) {
            rpc.ask("thread/name/set", json!({"threadId":id,"name":name}));
        }
        let session = (opened["thread"]["ephemeral"] != true && !id.is_empty()).then_some(id.as_str());
        read.opened(session, st(&opened["model"]), on);
        let mine = rpc.ask("turn/start", first(req, &id));
        let start = Instant::now();
        let mut looked = start;
        loop {
            if looked.elapsed() > NEWS_EVERY {
                looked = Instant::now();
                pass_news(app, req, rpc, &id, read);
            }
            if stop.is() {
                return Err((Fail::Stopped, String::new()));
            }
            if req.left(app, start).is_none() {
                return Err((Fail::Timeout, format!("{}초 안에 끝나지 않았어요.", req.limit.as_secs())));
            }
            if let Some(end) = read.still_cut(if req.role == Role::Work { PATIENT } else { BRIEF }) {
                return Err(end);
            }
            match rpc.next(Duration::from_millis(500)) {
                Some(In::Answer(id, Err(why))) if id == mine => return Err(lost(why)),
                Some(In::Ask { id, method, params }) => {
                    let mut why = String::new();
                    let answer = permit(app, req, &method, &params, read, &mut why);
                    if !why.is_empty() {
                        // 답에는 까닭을 실을 칸이 없다. 거절보다 먼저 보내야 AI 가 거절과 함께 읽는다
                        let text = format!("방금 하려던 동작은 plop 이 허락하지 않았다. 까닭: {}", head(&why, 1500));
                        rpc.ask("turn/steer", steer(&params["threadId"], &params["turnId"], &text));
                    }
                    match answer {
                        Some(a) => rpc.answer(&id, a),
                        None => rpc.refuse(&id),
                    }
                }
                Some(In::Tell { method, params }) => {
                    if read.told(&method, &params, on) {
                        return Ok(());
                    }
                }
                Some(In::End) => return Err((Fail::Down, rpc.last_words().unwrap_or_else(|| "Codex 가 도중에 끝났어요.".into()))),
                _ => {}
            }
        }
    }
}

/// 이어 둔 서버(MCP)를 모두 끄는 설정의 이름들. 이 이름으로 끌 수 없는 것이 있으면 까닭.
fn linked(set: &Value) -> Result<Vec<String>, String> {
    let simple = |n: &str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let on = set["mcp_servers"].as_object().into_iter().flatten().filter(|(_, s)| s["enabled"] != false);
    on.map(|(n, _)| {
        if simple(n) {
            Ok(format!("mcp_servers.{n}.enabled"))
        } else {
            Err(format!("Codex 에 연결된 '{n}' 을 끌 수 없어 파일을 전달하지 않았어요."))
        }
    })
    .collect()
}

const LOOK_ONLY: &str = "묻고 답하는 중에는 읽고 찾기만 할 수 있다. 읽은 것만으로 답하고, 고치거나 돌려 봐야 하는 것은 그렇다고 말한다.";

/// 차례를 여는 말: 부탁과 붙인 사진.
fn first(req: &Req, thread: &str) -> Value {
    let text = json!({"type": "text", "text": Codex::prompt(req), "text_elements": []});
    let input: Vec<Value> = std::iter::once(text).chain(req.pics.iter().map(|p| json!({"type": "localImage", "path": p}))).collect();
    let mut turn = json!({"threadId": thread, "input": input});
    if !req.effort.is_empty() {
        turn["effort"] = json!(req.effort);
    }
    turn
}

/// 도는 차례에 덧붙이는 말.
fn steer(thread: &Value, turn: &Value, text: &str) -> Value {
    json!({"threadId": thread, "expectedTurnId": turn, "input": [{"type": "text", "text": text, "text_elements": []}]})
}

/// 함께 맞출 다른 스레드의 새 소식을 보는 사이
const NEWS_EVERY: Duration = Duration::from_secs(20);

fn pass_news(app: &A, req: &Req, rpc: &mut Rpc, thread: &str, read: &Reader) {
    let (Role::Work, Some(job), Some(turn)) = (req.role, req.job, read.turn()) else { return };
    if let Some(text) = crate::kin::news(app, job) {
        rpc.ask("turn/steer", steer(&json!(thread), &json!(turn), &text));
    }
}

/// Codex 가 하려는 것을 plop 의 허용 규칙에 묻는다. 모르는 부탁이면 None. 거절이면 까닭을 why 에 담는다.
fn permit(app: &A, req: &Req, method: &str, p: &Value, read: &Reader, why: &mut String) -> Option<Value> {
    let mut ask = |tool: &str, input: Value| {
        let call = Call { job: req.job, tool, input: &input, id: "" };
        let said = match req.tools {
            Tools::All => permissions::ask(app, &call),
            Tools::Read if permissions::only_reads(app, &call) => Ok(()),
            // 울타리 없이 돌 수도 있어, 파일을 보여 주기만 하는 것만 받는다
            Tools::Files if permissions::sits_still(app, &call) => Ok(()),
            Tools::Read | Tools::Files | Tools::Seek => Err(LOOK_ONLY.into()),
            Tools::None => Err(String::new()),
        };
        said.map_err(|e| *why = e).is_ok()
    };
    let decision = |yes: bool| Some(json!({"decision": if yes { "accept" } else { "decline" }}));
    match method {
        "item/commandExecution/requestApproval" => {
            if let Some(host) = p["networkApprovalContext"]["host"].as_str() {
                return decision(ask("WebFetch", json!({"url": format!("https://{host}/")})));
            }
            let (tool, command) = shell(st(&p["command"]));
            decision(ask(tool, json!({"command": command, "cwd": p["cwd"], "description": p["reason"]})))
        }
        "item/fileChange/requestApproval" => {
            let files = read.files(st(&p["itemId"]));
            decision(!files.is_empty() && files.into_iter().all(|(tool, path)| ask(tool, json!({"file_path": path}))))
        }
        // 폴더나 인터넷을 통째로 열어 달라는 것: 열어 주지 않고, 하나하나의 동작으로 묻게 한다
        "item/permissions/requestApproval" => Some(json!({"permissions": {}, "scope": "turn"})),
        "mcpServer/elicitation/request" => {
            let tool = read.mcp_tool(st(&p["serverName"]));
            let yes = tool.is_some_and(|(name, input)| ask(&name, input));
            Some(json!({"action": if yes { "accept" } else { "decline" }, "content": if yes { json!({}) } else { Value::Null }, "_meta": null}))
        }
        "item/tool/requestUserInput" => Some(json!({"answers": {}})), // 옆에 사람이 없다
        _ => None,
    }
}

/// 셸을 불러 돌리는 명령에서 안의 명령만 꺼낸다: powershell.exe -Command "…", bash -lc '…'
pub fn shell(raw: &str) -> (&'static str, String) {
    static WRAP: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"(?is)^\s*(?:"[^"]*?|'[^']*?|[^\s"']*?)(pwsh|powershell|cmd|bash|zsh|sh)(?:\.exe)?["']?\s+(?:-NoProfile\s+)?(?:-Command|-lc|-c|/c)\s+(.*)$"#,
        )
        .unwrap()
    });
    let Some(c) = WRAP.captures(raw) else { return (if cfg!(windows) { "PowerShell" } else { "Bash" }, raw.to_string()) };
    let tool = match c[1].to_lowercase().as_str() {
        "cmd" => "Cmd",
        "pwsh" | "powershell" => "PowerShell",
        _ => "Bash",
    };
    let inner = c[2].trim();
    if tool == "Bash" {
        return (tool, unquoted(inner));
    }
    let bare = ['\'', '"'].iter().find_map(|q| inner.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(inner);
    (tool, bare.replace(r#"\""#, "\""))
}

/// 따옴표로 싼 글을 셸이 푸는 대로 푼다: 'it'\''s', "\\( -name \"a\" \\)"
fn unquoted(text: &str) -> String {
    let (mut out, mut quote, mut rest) = (String::new(), None, text.chars().peekable());
    while let Some(c) = rest.next() {
        match (c, quote) {
            ('\'' | '"', None) => quote = Some(c),
            (_, Some(q)) if c == q => quote = None,
            ('\\', None) => out.extend(rest.next()),
            ('\\', Some('"')) => out.push(rest.next_if(|n| matches!(n, '$' | '`' | '"' | '\\')).unwrap_or(c)),
            _ => out.push(c),
        }
    }
    out
}

impl Engine for Codex {
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> &str {
        "codex"
    }
    fn label(&self) -> String {
        set::label_of(&self.conf, "Codex")
    }
    fn auth(&self) -> Auth {
        if truthy(&self.conf["use_api_key"]) {
            Auth::Key
        } else {
            Auth::Subscription
        }
    }
    fn cut_off(&self) -> bool {
        reach::cut("chatgpt.com", &self.conf)
    }
    fn available(&self) -> bool {
        self.program().is_some()
    }
    fn place(&self) -> Option<String> {
        self.program().map(|p| p.place.to_string_lossy().into_owned())
    }
    fn efforts(&self, model: &str) -> Option<Vec<String>> {
        Some(label(model).1).filter(|e| !e.is_empty())
    }
    fn models(&self) -> Vec<String> {
        set::models_of(&self.conf).unwrap_or_else(|| self.list().into_iter().map(|m| m.id).collect())
    }

    fn quota(&self) -> Option<Quota> {
        let got = self.query(&[("account/rateLimits/read", Value::Null), ("account/read", json!({}))])?;
        let limits = &got[0]["rateLimits"];
        if limits.is_null() {
            return None;
        }
        Some(Quota { plan: st(&limits["planType"]).into(), account: st(&got[1]["account"]["email"]).into(), windows: windows(limits) })
    }

    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let Some(p) = self.program() else { return Outcome::failed(Fail::Down, pc!("이 PC 에서 Codex 를 찾지 못했어요.")) };
        let started = Instant::now();
        let _ = std::fs::create_dir_all(&req.cwd);
        let mut cmd = self.command(&p, req.hand);
        cmd.current_dir(&req.cwd).envs(req.env.iter().map(|(k, v)| (k, v)));
        if req.tools == Tools::All {
            cmd = cage::wrap(cmd, req, &req.cwd);
        }
        let mut read = Reader::new(req);
        let end = match self.open(&mut cmd, stop) {
            Ok(mut rpc) => {
                let end = self.play(app, req, &mut rpc, &mut read, on, stop);
                rpc.close();
                end
            }
            Err(why) => Err((fault::classify(&why), why)),
        };
        stop.unwatch();
        let end = if stop.is() { Err((Fail::Stopped, String::new())) } else { end };
        read.finish(req, end, started.elapsed())
    }
}

/// 알려 준 한도(primary, secondary)를 창으로. 이름은 창의 길이로 짓는다.
pub fn windows(limits: &Value) -> Vec<Window> {
    let name = |mins: i64| match mins {
        10080 => "이번 주".to_string(),
        m if m >= 1440 => format!("{}일", m / 1440),
        m if m >= 60 => format!("{}시간", m / 60),
        m if m > 0 => format!("{m}분"),
        _ => "한도".to_string(),
    };
    let one = |w: &Value| {
        w["usedPercent"].as_f64().map(|pct| Window { name: name(int(&w["windowDurationMins"])), pct, reset: w["resetsAt"].as_f64(), ..Default::default() })
    };
    [&limits["primary"], &limits["secondary"]].into_iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_history_only_marks_new_automatic_reviews_and_keeps_the_normal_job() {
        let c = Codex::new("codex", json!({"model":"one"}));
        let mut r = Req::new(Role::Work, "이 글은 목록에 붙이지 않는다");
        r.cwd = PathBuf::from("plop-trial-example");
        let new = json!({"thread":{"id":"first","name":null}});
        let unchanged = c.thread(&r).1;
        assert_eq!(Codex::new_name(&r, &new), None);
        assert!(unchanged.get("ephemeral").is_none());
        r.history = ThreadHistory::TemporaryReview;
        let (method, mut p) = c.thread(&r);
        assert_eq!(method, "thread/start");
        assert_eq!(p.as_object_mut().unwrap().remove("ephemeral"), Some(json!(true)));
        assert_eq!(p, unchanged);
        assert_eq!(Codex::new_name(&r, &new), None);
        let mut reader = Reader::new(&r);
        let mut session = None;
        reader.opened(None, "one", &mut |ev| {
            if let Event::Session(id) = ev {
                session = Some(id)
            }
        });
        assert!(session.is_none());
        assert!(reader.finish(&r, Ok(()), Duration::ZERO).session.is_none());
        r.history = ThreadHistory::Named("플롭 · 버튼 진동".into());
        assert_eq!(c.thread(&r).1, unchanged);
        assert_eq!(Codex::new_name(&r, &new), Some("플롭 · 버튼 진동"));
        assert_eq!(Codex::new_name(&r, &json!({"thread":{"name":"직접 쓴 이름"}})), None);
        for fork in [false, true] {
            r.fork = fork;
            r.resume = Some("old".into());
            for h in [ThreadHistory::Named("새 이름".into()), ThreadHistory::TemporaryReview] {
                r.history = h;
                let (method, p) = c.thread(&r);
                assert_eq!(method, if fork { "thread/fork" } else { "thread/resume" });
                assert!(p.get("ephemeral").is_none() && p["threadId"] == "old");
                assert_eq!(Codex::new_name(&r, &new), None);
            }
        }
    }

    #[test]
    fn the_command_inside_a_shell_is_what_gets_judged() {
        assert_eq!(
            shell(r#""C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -Command "Remove-Item a.txt""#),
            ("PowerShell", "Remove-Item a.txt".into())
        );
        assert_eq!(shell("/bin/bash -lc 'rm -rf x'"), ("Bash", "rm -rf x".into()));
        assert_eq!(shell("pwsh -NoProfile -Command ls"), ("PowerShell", "ls".into()));
        assert_eq!(shell("cmd.exe /c del a.txt"), ("Cmd", "del a.txt".into()));
        assert_eq!(shell("git status").1, "git status");
        assert_eq!(shell(r#"/bin/zsh -lc "find . \\( -name \"a*\" \\) -exec echo \$HOME \\;""#).1, r#"find . \( -name "a*" \) -exec echo $HOME \;"#);
        assert_eq!(shell(r#"/bin/zsh -lc 'echo it'\''s "\$a"'"#).1, r#"echo it's "\$a""#);
    }

    #[test]
    fn looking_things_up_means_the_web_of_today() {
        let codex = Codex::new("codex", json!({"model": "one"}));
        let web = |tools| codex.thread(&Req { tools, ..Req::new(Role::Talk, "") }).1["config"]["web_search"].clone();
        assert_eq!((web(Tools::All), web(Tools::Read), web(Tools::None)), (json!("live"), json!("live"), Value::Null));
        assert_eq!(web(Tools::Files), "disabled", "정하지 않으면 모아 둔 글에서 찾는다");
        let files = codex.thread(&Req { tools: Tools::Files, ..Req::new(Role::Talk, "") }).1;
        assert_eq!((&files["sandbox"], &files["approvalPolicy"]), (&json!("read-only"), &json!(if cfg!(windows) { "untrusted" } else { "never" })));
        assert_eq!(files["config"]["features.unified_exec_tty"], false);
    }

    #[test]
    fn what_is_linked_to_codex_is_off_while_it_reads_files() {
        let set = |s: Value| linked(&json!({"mcp_servers": s}));
        assert_eq!(set(json!({"a-b": {"command": "x"}, "off": {"enabled": false}})), Ok(vec!["mcp_servers.a-b.enabled".to_string()]));
        assert_eq!(linked(&json!({})), Ok(vec![]));
        assert!(set(json!({"a.b": {"command": "x"}})).is_err(), "끌 수 없는 이름이면 맡기지 않는다");
    }

    #[test]
    fn a_talk_may_read_but_not_change() {
        let app = crate::engines::test_app();
        let ask = |tools: Tools, command: &str| {
            let req = Req { tools, ..Req::new(Role::Talk, "") };
            let mut why = String::new();
            let p = json!({"command": format!("powershell.exe -Command \"{command}\""), "cwd": conf::work_dir()});
            let said = permit(app, &req, "item/commandExecution/requestApproval", &p, &Reader::default(), &mut why).unwrap();
            (st(&said["decision"]).to_string(), why)
        };
        assert_eq!(ask(Tools::Read, "Get-Content '메모.txt'"), ("accept".into(), String::new()));
        for look in ["Get-Date", "git log --oneline", "git branch -a", "Get-Content package.json | ConvertFrom-Json", "rg '// TODO' src"] {
            assert_eq!(ask(Tools::Read, look).0, "accept", "{look}");
        }
        for file in ["Get-Content README.md | Select-Object -First 5", "rg -n token src", "Get-ChildItem -Recurse docs"] {
            assert_eq!(ask(Tools::Files, file).0, "accept", "{file}");
        }
        for away in
            ["ping a.example", "git log", "Get-Content //other/share/a.txt", "Get-Content a.txt > b.txt", ".\\cat a.txt", "sort -uo b.txt a.txt", "npm view x"]
        {
            assert_eq!(ask(Tools::Files, away).0, "decline", "{away}");
        }
        assert_eq!(ask(Tools::Read, "Get-Content a.txt; Remove-Item b.txt"), ("decline".into(), LOOK_ONLY.into()));
    }

    #[test]
    fn limit_windows_are_named_by_their_length() {
        let w = windows(
            &json!({"primary": {"usedPercent": 12, "windowDurationMins": 300, "resetsAt": 9}, "secondary": {"usedPercent": 40, "windowDurationMins": 10080}}),
        );
        assert_eq!((w[0].name.as_str(), w[0].reset, w[1].name.as_str(), w[1].pct), ("5시간", Some(9.0), "이번 주", 40.0));
    }
}

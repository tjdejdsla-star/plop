//! Claude Code(`claude -p`, 구독 로그인). server/engines/claude_code.py 의 자리.
//! 허용이 필요한 동작은 plop 자신(`plop-core gate`)을 MCP 도구로 붙여 확인 카드로 묻는다.
use super::claude_read::Reader;
use super::find::{self, Look, Program};
use super::link::Maker;
use super::spent::only_this_time;
use super::warm::{self, Hear, Way};
use super::*;
use crate::hands::Hand;
use crate::os::proc;
use crate::{conf, connectors, permissions};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use regex::Regex;
use std::sync::LazyLock;
use std::time::Instant;

/// Claude 에 붙이는 허용 묻는 통로의 이름.
pub const GATE: &str = "plopgate";

const LOOK: Look = Look { name: "claude", env: "PLOP_CLAUDE", dirs: Vec::new, inside: in_desktop_app };

/// 설치 스크립트를 받지 못하는 PC(회사 안의 망, 잠깐의 거절)에서 쓰는 둘째 방법.
const WINGET: &str =
    "winget install --id Anthropic.ClaudeCode --exact --source winget --silent --accept-package-agreements --accept-source-agreements --disable-interactivity";

pub const MAKER: Maker = Maker {
    id: "claude",
    kind: "claude_code",
    name: "Claude",
    look: LOOK,
    install: [&["irm https://claude.ai/install.ps1 | iex", WINGET], &["curl -fsSL https://claude.ai/install.sh | bash"]],
    status: &["auth", "status"],
    signed: |o| parse(o.out.get(o.out.find('{')?..)?.trim())["loggedIn"].as_bool(),
    login: &["auth", "login", "--claudeai"],
    whose: "브라우저에서 Claude 계정으로",
    app: ("Claude", &["Claude_"]),
    bundles: &["Claude"],
    profile: "CLAUDE_CONFIG_DIR",
};

const FILE_TOOLS: &str = "Read,Glob,Grep";
const READ_TOOLS: &str = "Read,Glob,Grep,WebSearch,WebFetch";
/// 인터넷에서 찾고 읽는 도구. 지켜보는 사람이 없는 물음에서는, 허용한다고 적어 주지 않은 도구를 Claude Code 가 스스로 거절한다
const WEB: &str = "WebSearch,WebFetch";
/// 이어서 하는 대화도 그 대화가 처음부터 쓴 돈으로 온다.
const SUMS: [&str; 1] = ["cost"];
/// 맡긴 일이 쓰는 도구. 예약·계획 모드·알림처럼 plop 이 대신하는 것은 뺀다. 윈도우에 Git Bash 가 없으면 PowerShell 을 쓴다.
const WORK_TOOLS: &str = "Task,Bash,PowerShell,Read,Edit,Write,Glob,Grep,Skill,WebSearch,WebFetch,ToolSearch,Monitor,TaskStop";
/// 설정과 상관없이 늘 막는 읽기.
const NEVER_READ: [&str; 9] = [
    "Read(//**/*.pem)",
    "Read(//**/*.key)",
    "Read(//**/.env)",
    "Read(//**/.env.*)",
    "Read(//**/credentials.json)",
    "Read(//**/token*.json)",
    "Read(//**/id_rsa*)",
    "Read(//**/id_ed25519*)",
    "Read(~/.ssh/**)",
];
/// 구독 로그인만 쓰게 지우는 환경 변수. 뒤의 둘은 plop 이 Claude Code 안에서 켜졌을 때 "안에서는 못 켠다"는 거절을 막는다.
const NOT_OURS: [&str; 7] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
];
/// 명령줄에 바로 적을 지시문의 길이. 윈도우의 명령줄은 모두 합쳐 32,767 글자까지라, 넘으면 파일로 준다.
const INLINE: usize = 16_000;
/// 맡긴 일의 문맥이 이만큼(토큰) 차면 앞을 간추린다.
const COMPACT_AT: i64 = 200_000;
/// 사용량을 묻고 기다리는 시간.
const QUOTA: Duration = Duration::from_secs(40);

pub struct Claude {
    name: String,
    conf: Value,
}

/// Claude 데스크톱 앱이 받아 둔 Claude Code. 스토어 판(MSIX)은 자료 폴더가 따로 있다.
fn in_desktop_app() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        // …/claude-code/<판>/<받은 것>/claude.app
        let kept = find::newest(&conf::home().join("Library/Application Support/Claude/claude-code"));
        return kept.iter().flat_map(|v| find::versions(v, "claude.app/Contents/MacOS/claude")).collect();
    }
    let mut bases: Vec<PathBuf> = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Claude")).into_iter().collect();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let packages = std::fs::read_dir(local.join("Packages")).into_iter().flatten().flatten();
        let ours = packages.filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"));
        bases.extend(ours.map(|e| e.path().join("LocalCache").join("Roaming").join("Claude")));
    }
    bases.iter().flat_map(|b| find::versions(&b.join("claude-code"), "claude.exe")).collect()
}

/// 이 실행 동안만 두는 파일. 끝나면 지운다.
#[derive(Default)]
struct Papers(Vec<PathBuf>);

impl Papers {
    fn put(&mut self, name: &str, text: &str) -> Result<String, String> {
        let path = conf::data().join("run").join(name);
        write_file(&path, text.as_bytes()).map_err(|e| format!("실행에 쓸 파일을 만들지 못했어요: {e}"))?;
        self.0.push(path.clone());
        Ok(path.to_string_lossy().into_owned())
    }
}

impl Drop for Papers {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// 사용자가 Claude Code 에 해 둔 설정에서 읽는 것.
fn user_settings() -> Value {
    std::fs::read_to_string(conf::home().join(".claude").join("settings.json")).map(|t| parse(&t)).unwrap_or_default()
}

/// 대화와 나누기는 사용자의 플러그인과 훅 없이 켠다: 켜지는 데 몇 초씩 더 걸리고, 답하는 데 쓰지 않는다.
pub(super) fn lean() -> Vec<String> {
    let off: Map<String, Value> = user_settings()["enabledPlugins"].as_object().into_iter().flatten().map(|(k, _)| (k.clone(), json!(false))).collect();
    let mut set = json!({"disableAllHooks": true, "permissions": {"deny": NEVER_READ}});
    if !off.is_empty() {
        set["enabledPlugins"] = Value::Object(off);
    }
    vec!["--settings".into(), set.to_string(), "--disable-slash-commands".into()]
}

/// 맡긴 일에 옮겨 줄 막기 규칙: 늘 막는 것과 사용자가 적어 둔 것.
fn denied() -> Value {
    let mut deny: Vec<Value> = NEVER_READ.iter().map(|r| json!(r)).collect();
    for r in user_settings()["permissions"]["deny"].as_array().into_iter().flatten() {
        if r.is_string() && !deny.contains(r) {
            deny.push(r.clone());
        }
    }
    json!({"permissions": {"deny": deny}})
}

/// 캘린더·메일·드라이브 같은 claude.ai 연결이 필요한 말인가. 아니면 붙이지 않는다(켜지는 시간과 문맥을 아낀다).
fn needs_connectors(req: &Req) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)캘린더|일정|calendar|gmail|메일|드라이브|drive|구글\s*(문서|시트|슬라이드)|google\s*(docs|sheets|slides)|figma|피그마|bigquery")
            .unwrap()
    });
    let said = head(&req.prompt, 4000);
    match st(&conf::get()["job_kit"]["claudeai"]) {
        "off" => false,
        "on" if req.tools == Tools::All => true,
        _ => req.allow.iter().any(|a| a.contains("claude_ai")) || req.tools == Tools::All && (WORDS.is_match(&said) || crate::extend::names_service(&said)),
    }
}

/// 확인 카드의 답을 기다리는 시간(분).
fn ask_wait_min() -> i64 {
    int(&conf::get()["ask_wait_min"]).clamp(5, 170)
}

impl Claude {
    pub fn new(name: &str, conf: Value) -> Claude {
        Claude { name: name.into(), conf }
    }

    fn program(&self) -> Option<Program> {
        find::program(&LOOK, st(&self.conf["bin"]))
    }

    /// 지시문. 길거나 줄바꿈을 못 받는 .cmd 면 파일로 준다.
    fn system(&self, text: &str, batch: bool, papers: &mut Papers) -> Result<Vec<String>, String> {
        if text.is_empty() {
            return Ok(vec![]);
        }
        if !batch && text.encode_utf16().count() <= INLINE {
            return Ok(vec!["--append-system-prompt".into(), text.into()]);
        }
        Ok(vec!["--append-system-prompt-file".into(), papers.put(&format!("system-{}.md", token(8)), text)?])
    }

    fn args(&self, app: &A, req: &Req, batch: bool, papers: &mut Papers) -> Result<Vec<String>, String> {
        let mut a: Vec<String> = vec!["-p".into()];
        let free = req.tools == Tools::All && claude_super::is(app, req.job);
        let mut add = |list: &[&str]| a.extend(list.iter().map(|s| s.to_string()));
        match (req.tools, req.stream) {
            (Tools::None, _) if !req.pics.is_empty() => {
                add(&["--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--tools", "", "--strict-mcp-config"])
            }
            (Tools::None, false) => add(&["--output-format", "json", "--tools", "", "--strict-mcp-config"]),
            (Tools::None, true) => add(&["--output-format", "stream-json", "--verbose", "--include-partial-messages", "--tools", "", "--strict-mcp-config"]),
            (Tools::Seek, _) => {
                add(&["--output-format", "stream-json", "--verbose", "--tools", "WebSearch", "--allowedTools", "WebSearch", "--strict-mcp-config"]);
                add(&["--no-session-persistence"]);
            }
            (Tools::Files, _) => {
                add(&["--output-format", "stream-json", "--verbose", "--tools", FILE_TOOLS, "--strict-mcp-config", "--no-session-persistence"]);
            }
            (Tools::Read, _) => {
                // 지켜보는 사람 없이 메일·일정을 읽을 때는, 남이 쓴 글이 시켜도 인터넷이나 다른 파일에 닿지 않게 한다(Read 는 긴 결과를 이어 읽는 데 쓴다)
                let alone = req.light && !req.allow.is_empty();
                add(&["--output-format", "stream-json", "--verbose", "--include-partial-messages", "--tools", if alone { "Read" } else { READ_TOOLS }]);
                if !alone {
                    permissions::open_dirs().iter().for_each(|d| add(&["--add-dir", &d.to_string_lossy()]));
                }
                match req.allow.is_empty() {
                    true => {
                        add(&["--strict-mcp-config"]);
                        if permissions::web_open() {
                            add(&["--allowedTools", WEB]);
                        }
                    }
                    false => {
                        add(&["--allowedTools", &req.allow.join(",")]);
                        let shut = connectors::others(&app.store, &req.allow);
                        if !shut.is_empty() {
                            add(&["--disallowedTools", &shut.join(",")]);
                        }
                    }
                }
            }
            (Tools::All, _) => {
                let chrome = req.hand == Some(Hand::Chrome) && !claude_super::held(&req.cwd);
                add(&["--output-format", "stream-json", "--verbose", "--tools", WORK_TOOLS, "--setting-sources", claude_super::sources(free, chrome)]);
                let mut own = if free { json!({"permissions": {"deny": []}}) } else { denied() };
                if let Some(jid) = req.job {
                    own["hooks"] = json!({"PostToolUse": [news(app, jid)?]});
                }
                if chrome {
                    own["hooks"]["PreToolUse"] = door(app, req.job.unwrap_or(0))?; // 문을 단 뒤에만 붙인다
                    own["disableAllHooks"] = json!(false); // 다른 설정이 훅을 모두 꺼도 이 문은 남는다
                    add(&["--chrome"]);
                }
                add(&["--settings", &own.to_string(), "--disallowedTools", "AskUserQuestion"]); // 옆에 사람이 없어 되묻는 도구는 답이 오지 않는다
                if let Some(jid) = req.job {
                    let cfg = papers.put(&format!("mcp-{jid}.json"), &gate(app, req, jid)?.to_string())?;
                    add(&["--mcp-config", &cfg, "--permission-prompt-tool", &format!("mcp__{GATE}__approve")]);
                }
                req.gear.packs.iter().for_each(|d| add(&["--plugin-dir", &d.to_string_lossy()]));
                if req.light || !needs_connectors(req) {
                    add(&["--strict-mcp-config"]);
                }
            }
        }
        if req.tools != Tools::All {
            a.extend(lean());
        }
        let guides = if free { claude_super::guides(&req.cwd) } else { String::new() };
        a.extend(self.system(&(req.system.clone() + &guides), batch, papers)?);
        if let Some(s) = &req.schema {
            a.extend(["--json-schema".into(), s.to_string()]);
        }
        if !req.model.is_empty() {
            a.extend(["--model".into(), req.model.clone()]);
        }
        if ["low", "medium", "high", "xhigh", "max"].contains(&req.effort.as_str()) && !req.model.contains("haiku") {
            a.extend(["--effort".into(), req.effort.clone()]);
        }
        a.extend(self.conf["extra_args"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)));
        Ok(a)
    }

    fn command(&self, p: &Program, args: &[String], req: &Req) -> std::process::Command {
        let mut c = p.command();
        c.args(set::extra_args(&self.conf)).args(args).current_dir(&req.cwd);
        for k in NOT_OURS {
            c.env_remove(k);
        }
        c.envs(set::profile_dir(&self.conf).map(|d| (MAKER.profile, d))).envs(set::extra_env(&self.conf));
        if let Some(via) = set::via(&self.conf) {
            c.env("ANTHROPIC_API_KEY", via.key).envs(via.base.map(|b| ("ANTHROPIC_BASE_URL", b)));
        }
        // 확인 카드의 답을 기다리는 동안 도구가 시간이 넘었다고 끊지 않게
        c.env("MCP_TOOL_TIMEOUT", ((ask_wait_min() + 10) * 60_000).to_string());
        if !needs_connectors(req) {
            c.env("ENABLE_CLAUDEAI_MCP_SERVERS", "false");
        }
        // 인터넷이 끊기면 열 번까지 몇 분을 되풀이한다. 맡긴 일은 하던 것을 잃지 않게 그대로 두고, 사람이 답을 기다리는 물음은 10초쯤에서 까닭을 말하게 한다
        if req.role != Role::Work {
            c.env("CLAUDE_CODE_MAX_RETRIES", "4");
        }
        // 길어진 일은 앞을 간추린다: 그냥 두면 도구를 부를 때마다 쌓인 것을 모두 다시 읽는다. 0 이면 Claude Code 에 맡긴다
        let size = self.conf["compact_window"].as_i64().unwrap_or(COMPACT_AT);
        if req.tools == Tools::All && size > 0 && std::env::var_os("CLAUDE_CODE_AUTO_COMPACT_WINDOW").is_none() {
            c.env("CLAUDE_CODE_AUTO_COMPACT_WINDOW", size.max(100_000).to_string());
        }
        c.envs(req.env.iter().map(|(k, v)| (k, v)));
        match req.tools {
            Tools::All => cage::wrap(c, req, &req.cwd),
            _ => c,
        }
    }
}

impl Claude {
    /// 켜 둔 자리에 물어도 되는 것이면, 그 자리를 켜고 말을 거는 법을 then 에 준다.
    fn seated<T>(&self, app: &A, p: &Program, req: &Req, then: impl FnOnce(&Way, &Req) -> T) -> Option<T> {
        if !warm::fits(req) || self.conf["warm"] == false {
            return None;
        }
        let req = Req { stream: true, ..req.clone() }; // 켜 둔 자리는 줄마다 주고받는 꼴로만 말한다
        let mut papers = Papers::default();
        let mut args = self.args(app, &req, p.batch(), &mut papers).ok()?;
        if !papers.0.is_empty() {
            return None; // 파일로 준 지시문은 이 실행이 끝나면 지워진다
        }
        args.extend(["--input-format", "stream-json"].map(String::from));
        let _ = std::fs::create_dir_all(&req.cwd);
        let way = Way {
            shape: format!("{} {args:?}{:?}{}{:?}", self.name, req.cwd, self.conf["profile"], req.env),
            cmd: &|| self.command(p, &args, &req),
            resume: "--resume",
            say: |text| json!({"type": "user", "message": {"role": "user", "content": text}}),
        };
        Some(then(&way, &req))
    }
}

/// 표준 입력으로 줄 말. 그림이 있으면 글과 한 번에 보낸다: 파일을 여는 도구를 거치면 한 번 더 오간다.
fn shown(req: &Req) -> std::io::Result<std::borrow::Cow<'_, str>> {
    if req.pics.is_empty() {
        return Ok(req.prompt.as_str().into());
    }
    let mut parts = vec![];
    for path in &req.pics {
        let kind = if ext(path) == "png" { "image/png" } else { "image/jpeg" };
        parts.push(json!({"type": "image", "source": {"type": "base64", "media_type": kind, "data": STANDARD.encode(std::fs::read(path)?)}}));
    }
    parts.push(json!({"type": "text", "text": req.prompt}));
    Ok(format!("{}\n", json!({"type": "user", "message": {"role": "user", "content": parts}})).into())
}

/// 사용자의 Chrome 앞의 문. 그 도구는 허락 도구를 거치지 않고 스스로 정하는 때가 있어, 늘 먼저 불리는 훅에 건다.
/// args 를 주면 셸을 거치지 않아 Git Bash 가 없는 윈도우에서도 불리고, onFailure 가 없으면 문이 고장 났을 때 묻지 않고 지나간다.
fn door(app: &A, jid: i64) -> Result<Value, String> {
    let me = std::env::current_exe().map_err(|e| format!("plop 의 위치를 알 수 없어요: {e}"))?;
    let run =
        json!({"type": "command", "command": me, "args": ["gate", crate::gate::HOOK, app.url(), jid.to_string()], "timeout": 86400, "onFailure": "block"});
    Ok(json!([{"matcher": "mcp__claude-in-chrome__.*", "hooks": [run]}]))
}

/// 파일을 고쳤을 만한 도구 뒤마다 함께 맞출 다른 스레드의 새 소식을 묻는 훅.
fn news(app: &A, jid: i64) -> Result<Value, String> {
    let me = std::env::current_exe().map_err(|e| format!("plop 의 자리를 알 수 없어요: {e}"))?;
    let run = json!({"type": "command", "command": me, "args": ["gate", crate::gate::NEWS, app.url(), jid.to_string()], "timeout": 15});
    Ok(json!({"matcher": "Edit|Write|NotebookEdit|Bash", "hooks": [run]}))
}

/// 허용 묻는 통로와 이 일에 붙일 MCP 서버를 담은 설정.
fn gate(app: &A, req: &Req, jid: i64) -> Result<Value, String> {
    let me = std::env::current_exe().map_err(|e| format!("plop 의 위치를 알 수 없어요: {e}"))?;
    let mut servers = req.gear.servers.clone();
    servers.insert(GATE.into(), json!({"command": me, "args": ["gate"], "env": {"PLOP_URL": app.url(), "PLOP_JOB_ID": jid.to_string()}}));
    Ok(json!({"mcpServers": servers}))
}

impl Engine for Claude {
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> &str {
        "claude_code"
    }
    fn label(&self) -> String {
        set::label_of(&self.conf, "Claude")
    }
    fn auth(&self) -> Auth {
        Auth::Subscription
    }
    fn cut_off(&self) -> bool {
        reach::cut("api.anthropic.com", &self.conf)
    }
    fn available(&self) -> bool {
        self.program().is_some()
    }
    fn place(&self) -> Option<String> {
        self.program().map(|p| p.place.to_string_lossy().into_owned())
    }
    fn models(&self) -> Vec<String> {
        set::models_of(&self.conf).unwrap_or_else(|| ["fable", "opus", "sonnet", "haiku"].map(String::from).to_vec())
    }

    /// "/usage" 는 모델을 부르지 않고 공식 사용량 글을 준다. 프로젝트 설정이 끼지 않게 임시 폴더에서 묻는다.
    fn quota(&self) -> Option<Quota> {
        let (p, req) = (self.program()?, Req { cwd: std::env::temp_dir(), ..Req::new(Role::Plan, "") });
        let ask = |args: &[&str], input: Option<&[u8]>| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let said = proc::output(&mut self.command(&p, &args, &req), input, QUOTA).map(|o| o.out).unwrap_or_default();
            said.find('{').map(|i| parse(said[i..].trim())).unwrap_or_default()
        };
        let who = ask(MAKER.status, None);
        let text = ask(&["-p", "--output-format", "json", "--strict-mcp-config"], Some(b"/usage"));
        let of = |names: [&str; 2]| names.iter().map(|n| st(&who[*n]).trim()).find(|v| !v.is_empty()).unwrap_or("").to_string();
        let q =
            Quota { plan: of(["planTier", "subscriptionType"]), account: of(["email", "accountEmail"]), windows: claude_usage::windows(st(&text["result"])) };
        (!q.plan.is_empty() || !q.windows.is_empty()).then_some(q)
    }

    fn ready(&self, app: &A, req: &Req) {
        if let Some(p) = self.program() {
            self.seated(app, &p, req, |way, req| warm::ready(app, way, req));
        }
    }

    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let Some(p) = self.program() else { return Outcome::failed(Fail::Down, pc!("이 PC 에서 Claude Code 를 찾지 못했어요.")) };
        if let Some(Some(out)) = self.seated(app, &p, req, |way, req| warm::run(app, way, req, Reader::new(req), on, stop)) {
            return only_this_time(app, &SUMS, out);
        }
        let started = Instant::now();
        let mut papers = Papers::default();
        let mut args = match self.args(app, req, p.batch(), &mut papers) {
            Ok(a) => a,
            Err(why) => return Outcome::failed(Fail::Down, why),
        };
        let _ = std::fs::create_dir_all(&req.cwd);
        if let Some(id) = &req.resume {
            args.extend(["--resume".into(), id.clone()]);
            args.extend(req.fork.then(|| "--fork-session".into()));
        }
        let said = match shown(req) {
            Ok(s) => s,
            Err(e) => return Outcome::failed(Fail::Other, format!("그림을 읽지 못했어요: {e}")),
        };
        let mut read = Reader::new(req);
        let ran = cli::run(&mut self.command(&p, &args, req), &said, &|t| req.left(app, t).is_none(), stop, &mut |l| read.line(l, on));
        connectors::met(&app.store, &self.name, &read.tools, &read.shut);
        read.called.iter().for_each(|t| connectors::used(&app.store, &self.name, t));
        match ran {
            Ok(ended) => only_this_time(app, &SUMS, read.finish(req, &ended, stop.is(), started.elapsed())),
            Err(e) => Outcome::failed(Fail::Down, format!("Claude Code 를 켜지 못했어요: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(req: &Req) -> Vec<String> {
        Claude::new("claude", json!({})).args(super::super::tests::app(), req, false, &mut Papers::default()).unwrap()
    }

    fn has(args: &[String], name: &str, value: &str) -> bool {
        args.windows(2).any(|w| w[0] == name && w[1] == value)
    }

    #[test]
    fn a_talk_may_look_at_the_web_but_never_at_a_secret() {
        let said = args(&Req { tools: Tools::Read, stream: true, ..Req::new(Role::Talk, "오늘 날씨 어때?") });
        assert!(has(&said, "--tools", READ_TOOLS) && has(&said, "--allowedTools", WEB));
        assert!(said.iter().any(|a| a.contains("disableAllHooks") && a.contains("id_ed25519")));
    }

    #[test]
    fn files_read_beside_a_strangers_words_have_no_way_out() {
        let said = args(&Req { tools: Tools::Files, ..Req::new(Role::Talk, "자료") });
        assert!(has(&said, "--tools", FILE_TOOLS) && said.iter().any(|a| a == "--strict-mcp-config"));
        assert!(!said.iter().any(|a| a.contains("WebFetch") || a.contains("WebSearch")));
    }

    #[test]
    fn mail_read_with_nobody_watching_reaches_nothing_else() {
        let allow = vec!["mcp__claude_ai_Gmail__search_threads".to_string()];
        let said = args(&Req { tools: Tools::Read, allow: allow.clone(), light: true, ..Req::new(Role::Plan, "새 메일") });
        assert!(has(&said, "--tools", "Read") && has(&said, "--allowedTools", &allow[0]));
        assert!(!said.iter().any(|a| a == "--add-dir" || a.contains("WebFetch")));
        // 사람이 보고 있는 대화는 인터넷도 함께 볼 수 있다
        assert!(has(&args(&Req { tools: Tools::Read, allow, stream: true, ..Req::new(Role::Talk, "메일") }), "--tools", READ_TOOLS));
    }

    #[test]
    fn the_signed_in_chrome_comes_only_with_its_hand() {
        let cwd = crate::temp::folder("claude-chrome");
        let job = |hand| args(&Req { tools: Tools::All, hand, cwd: cwd.clone(), ..Req::new(Role::Work, "크롬에서 신청해 줘") });
        let (with, without) = (job(Some(Hand::Chrome)), job(None));
        let has = |l: &[String], x: &str| l.iter().any(|a| a == x);
        assert!(has(&with, "--chrome") && !has(&without, "--chrome"));
        let door = |l: &[String]| {
            l.iter().any(|a| a.contains("PreToolUse") && a.contains("mcp__claude-in-chrome__.*") && a.contains("--hook") && a.contains("onFailure"))
        };
        assert!(door(&with) && !door(&without), "사용자의 Chrome 은 문을 단 뒤에만 붙인다");
        let sources = |l: &[String]| l[l.iter().position(|a| a == "--setting-sources").unwrap() + 1].clone();
        assert!(sources(&with).is_empty() && with.iter().any(|a| a.contains(r#""disableAllHooks":false"#)), "폴더의 설정이 문을 끄지 못한다");
        assert_eq!(sources(&without), "project,local");
        write_file(&cwd.join(".claude/settings.local.json"), br#"{"permissions": {"deny": ["Read(/x)"]}}"#).unwrap();
        let ruled = job(Some(Hand::Chrome));
        assert!(!has(&ruled, "--chrome") && !door(&ruled) && !sources(&ruled).is_empty(), "따로 막아 둔 폴더에서는 붙이지 않고 그 규칙을 지킨다");
    }

    #[test]
    fn a_super_job_is_not_held_by_the_rules_written_in_a_folder() {
        let app = super::super::tests::app();
        let job = |level: &str| {
            let jid = app.store.add_job(crate::store::NewJob { title: "치우기".into(), ..Default::default() });
            app.store.set(&format!("reqperm:job:{jid}"), json!(level));
            args(&Req { tools: Tools::All, job: Some(jid), ..Req::new(Role::Work, "안 쓰는 파일을 치워 줘") })
        };
        let (free, held) = (job("super"), job("auto"));
        let set = parse(&free[free.iter().position(|a| a == "--settings").unwrap() + 1]);
        assert!(has(&free, "--setting-sources", "local") && set["permissions"] == json!({"deny": []}));
        assert_eq!(set["hooks"]["PostToolUse"][0]["hooks"][0]["args"][1], crate::gate::NEWS);
        assert!(has(&held, "--setting-sources", "project,local") && held.iter().any(|a| a.contains("id_ed25519")));
    }

    #[test]
    fn a_job_takes_its_servers_in_a_file_and_never_on_the_command_line() {
        let app = super::super::tests::app();
        let servers = json!({"maps": {"command": "npx", "env": {"KEY": "sk-secret"}}}).as_object().cloned().unwrap();
        let gear = crate::extend::Gear { packs: vec!["/packs/tidy".into()], servers, ..Default::default() };
        let req = Req { tools: Tools::All, job: Some(7), gear, ..Req::new(Role::Work, "정리해 줘") };
        let mut papers = Papers::default();
        let args = Claude::new("claude", json!({})).args(app, &req, false, &mut papers).unwrap();
        assert!(!args.join(" ").contains("sk-secret") && args.windows(2).any(|w| w == ["--plugin-dir", "/packs/tidy"]));
        let file = &args[args.iter().position(|a| a == "--mcp-config").unwrap() + 1];
        let put = parse(&std::fs::read_to_string(file).unwrap());
        assert_eq!((st(&put["mcpServers"]["maps"]["env"]["KEY"]), put["mcpServers"][GATE].is_object()), ("sk-secret", true));
    }
}

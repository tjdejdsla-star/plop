//! Gemini(Antigravity CLI `agy`, Google 계정 로그인). server/engines/agy.py 의 자리.
//! 대화와 나누기는 켜 둔 자리(warm.rs)나 `--print` 로 묻고, 맡긴 일과 명령줄에 실을 수 없는 글은 `agy acp` 로 돌린다(acp.rs).
//! 대화에서 부탁한 그림도 그린다(draw).
//! 지시문을 따로 주는 옵션이 없어 글 앞에 붙인다. 대화에 남으므로 이어 말할 때는 다시 붙이지 않는다.
mod draw;

use super::cage;
use super::cli::{Ended, Next};
use super::find::{self, Look, Program};
use super::link::Maker;
use super::spent::only_this_time;
use super::warm::{self, Hear, Way};
use super::*;
use crate::{conf, permissions};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Instant;

const LOOK: Look = Look { name: "agy", env: "PLOP_AGY", dirs: installed, inside: Vec::new };

pub const MAKER: Maker = Maker {
    id: "gemini",
    kind: "agy",
    name: "Gemini",
    look: LOOK,
    install: [&["irm https://antigravity.google/cli/install.ps1 | iex"], &["curl -fsSL https://antigravity.google/cli/install.sh | bash"]],
    status: &["login", "--status"],
    signed: |o| match o.code {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    },
    login: &["login"],
    whose: "브라우저에서 Google 계정으로",
    app: ("Gemini", &["Google.Antigravity", "Google.Gemini"]),
    bundles: &["Antigravity", "Gemini"],
    profile: if cfg!(windows) { "USERPROFILE" } else { "HOME" },
};

/// 종량제 열쇠. 있으면 구독 대신 이것으로 값을 치른다.
const KEYS: [&str; 3] = ["GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI"];
/// 윈도우의 명령줄에 담을 수 있는 글자에서 옵션 몫을 뺀 것. `--print` 는 글을 명령줄로만 받는다.
const LINE: usize = 30_000;
const MODELS: Duration = Duration::from_secs(1800);
/// 목록을 받지 못했을 때(로그인 전). 고를 때마다 몇 초씩 다시 묻지 않게.
const NO_MODELS: Duration = Duration::from_secs(60);

/// 토큰 수는 그 대화를 연 때부터 더한 값으로 온다.
const SUMS: [&str; 3] = ["input_tokens", "output_tokens", "cache_read"];

/// 보통의 agy 는 코드를 고치는 도우미라, 한마디만 물어도 제 지시문과 도구 설명 1만 3천 토큰을 먼저 읽고 대화에 없어도 될 명령 실행까지 쥐고 있다.
/// 대화와 글로만 답하는 일은 짧은 우리 에이전트로 부른다. 도구 이름은 agy 가 아는 것이어야 한다. 모르는 이름이 하나라도 있으면 시작하지 못한다.
const TEXT: (&str, &str) = ("plop-text", "");
const READ: (&str, &str) = ("plop-read", "view_file, search_web");
const FILES: (&str, &str) = ("plop-files", "view_file");
const SEEK: (&str, &str) = ("plop-seek", "search_web");
const DRAW: (&str, &str) = ("plop-draw", "generate_image");
const ANSWER: &str = "너는 plop 이 부르는 AI 다. 글 앞에 [지시문]이 있으면 처음부터 끝까지 그대로 따른다.";
const PAINT: &str = "받은 글대로 generate_image 를 한 번만 불러 그림을 한 장 만든다. 실패해도 다시 부르지 않는다. 끝나면 \"끝\" 한 글자만 쓴다.";
/// 우리 에이전트를 모르는 agy 면 이만큼 보통의 길로만 간다.
const NO_AGENT: Duration = Duration::from_secs(6 * 3600);
/// 우리 에이전트를 몰랐던 때(AI 의 이름으로).
static AGENT_OFF: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// 우리 에이전트의 파일을 둔 폴더(--add-dir 로 알려 준다). 사용자의 agy 설정에는 손대지 않는다.
fn agents() -> std::io::Result<PathBuf> {
    let root = conf::data().join("run").join("agy");
    let whole = if cfg!(windows) { "드라이브 이름부터 적은" } else { "/ 로 시작하는" };
    let read = format!("{ANSWER} 파일을 읽을 때는 늘 {whole} 전체 경로를 쓴다.");
    for ((name, tools), body) in [(TEXT, ANSWER), (READ, &read), (FILES, &read), (SEEK, ANSWER), (DRAW, PAINT)] {
        let text = format!(
            "---\nname: {name}\ndescription: plop 이 묻는 글에 답하기\nexcludeDefaultComponents: true\nmainAgent: true\nsubagent: false\ntools: [{tools}]\n---\n{body}\n"
        );
        let path = root.join(".agents").join("agents").join(format!("{name}.md"));
        if std::fs::read_to_string(&path).is_ok_and(|was| was == text) {
            continue;
        }
        write_file(&path, text.as_bytes())?;
    }
    Ok(root)
}

/// 우리 에이전트를 부르지 못해 난 실패인가.
fn unknown_agent(out: &Outcome) -> bool {
    static SAYS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)unknown agent|failed to construct executor|unknown component|(unknown|undefined) (flag|option)|flag provided but not defined").unwrap()
    });
    !out.ok() && SAYS.is_match(&out.why)
}

fn installed() -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    local.map(|d| ["agy", "Antigravity"].map(|n| d.join(n).join("bin"))).into_iter().flatten().collect()
}

pub struct Agy {
    name: String,
    conf: Value,
}

/// 물어본 때와 모델 목록.
type Listed = Option<(Instant, Vec<String>)>;
static SEEN: LazyLock<Mutex<Listed>> = LazyLock::new(Mutex::default);

impl Agy {
    pub fn new(name: &str, conf: Value) -> Agy {
        Agy { name: name.into(), conf }
    }

    fn program(&self) -> Option<Program> {
        find::program(&LOOK, st(&self.conf["bin"]))
    }

    fn command(&self, p: &Program) -> std::process::Command {
        let mut c = p.command();
        c.args(set::extra_args(&self.conf));
        for k in KEYS {
            c.env_remove(k);
        }
        c.envs(set::profile_dir(&self.conf).map(|d| (MAKER.profile, d))).envs(set::extra_env(&self.conf));
        c
    }

    fn chosen(&self, req: &Req) -> Option<String> {
        [req.model.as_str(), st(&self.conf["model"])].into_iter().find(|m| !m.is_empty()).map(|m| {
            // 모델 이름 뒤에 노력이 붙는다: gemini-…-neon-high
            let plain = !["-low", "-medium", "-high"].iter().any(|e| m.ends_with(e));
            if plain && !req.effort.is_empty() && self.models().iter().any(|x| *x == format!("{m}-{}", req.effort)) {
                format!("{m}-{}", req.effort)
            } else {
                m.to_string()
            }
        })
    }

    /// 이 물음을 우리 에이전트로 부르는 옵션. 바깥 연결이나 명령 실행이 필요한 일이면 None.
    fn agent(&self, req: &Req) -> Option<[String; 4]> {
        let plain = req.role != Role::Work && req.tools != Tools::All && req.allow.is_empty();
        let seat = match req.tools {
            Tools::Read => READ,
            Tools::Files => FILES,
            Tools::Seek => SEEK,
            _ => TEXT,
        };
        plain.then(|| self.seat_of(seat)).flatten()
    }

    fn seat_of(&self, (name, _): (&str, &str)) -> Option<[String; 4]> {
        let dir = self.has_agent().then(agents)?.ok()?;
        Some(["--agent".into(), name.into(), "--add-dir".into(), dir.to_string_lossy().into_owned()])
    }

    /// 우리 에이전트로 부를 수 있나.
    fn has_agent(&self) -> bool {
        self.conf["agent"] != false && AGENT_OFF.lock().get(&self.name).is_none_or(|t| t.elapsed() >= NO_AGENT)
    }

    fn agent_off(&self) {
        AGENT_OFF.lock().insert(self.name.clone(), Instant::now());
    }

    /// 묻는 글과 그 길에 맞는 옵션들.
    fn asked(&self, req: &Req, agent: Option<&[String; 4]>) -> (String, Vec<String>) {
        let read = matches!(req.tools, Tools::Read | Tools::Files);
        let text = match agent {
            None => acp::text(req),
            Some(_) if read && req.resume.is_none() => format!("[파일 도구의 시작 폴더] {}\n\n{}", req.cwd.display(), acp::body(req)),
            Some(_) => acp::body(req), // 쓸 도구가 정해져 있어 따로 당부할 것이 없다
        };
        let mut args: Vec<String> = ["--output-format", "stream-json"].map(String::from).into();
        args.extend(agent.into_iter().flatten().cloned());
        args.extend(self.chosen(req).into_iter().flat_map(|m| ["--model".into(), m]));
        if read {
            args.extend(permissions::open_dirs().into_iter().flat_map(|d| ["--add-dir".into(), d.to_string_lossy().into_owned()]));
        }
        (text, args)
    }

    /// 켜 둔 자리에 물어도 되는 것이면, 그 자리를 켜고 말을 거는 법을 then 에 준다.
    fn seated<T>(&self, p: &Program, req: &Req, agent: Option<&[String; 4]>, then: impl FnOnce(&Way, &Req) -> T) -> Option<T> {
        // 나누기는 짧은 우리 에이전트일 때만 켜 둔다: 보통의 것은 켜 두어도 읽을 것이 많아 이득이 적다
        if !warm::fits(req) || self.conf["warm"] == false || (req.role == Role::Plan && agent.is_none()) {
            return None;
        }
        let (text, args) = self.asked(req, agent);
        let _ = std::fs::create_dir_all(&req.cwd);
        let way = Way {
            shape: format!("{} {args:?}{:?}{}{:?}", self.name, req.cwd, self.conf["profile"], req.env),
            cmd: &|| {
                let mut c = self.command(p);
                c.args(["--print=", "--input-format", "stream-json", "--disable-slash-commands"]).args(&args);
                c.current_dir(&req.cwd).envs(req.env.iter().map(|(k, v)| (k, v)));
                c
            },
            resume: "--conversation",
            say: |text| json!({"event": "user", "message": {"role": "user", "content": text}}),
        };
        Some(then(&way, &Req { prompt: text, ..req.clone() }))
    }

    /// 한 번 묻고 답을 받는다.
    fn print(&self, app: &A, p: &Program, req: &Req, agent: Option<&[String; 4]>, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let seated = self.seated(p, req, agent, |way, req| warm::run(app, way, req, Reader::new(req), on, stop)).flatten();
        let out = seated.map(|out| only_this_time(app, &SUMS, out)).unwrap_or_else(|| self.once(app, p, req, agent, on, stop));
        Outcome { model: self.chosen(req), ..out }
    }

    /// 켜서 묻고 끝낸다. 명령줄에 실을 수 없는 글이면(.cmd 를 거치면 줄바꿈과 따옴표도 깨진다) acp 로.
    fn once(&self, app: &A, p: &Program, req: &Req, agent: Option<&[String; 4]>, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let (text, args) = self.asked(req, agent);
        if p.batch() || text.encode_utf16().count() > LINE {
            return self.acp(app, p, req, on, stop);
        }
        let started = Instant::now();
        let mut cmd = self.command(p);
        // 글은 --print= 에 붙여야 한다. 띄어 쓰면 다음 옵션을 글로 읽는다
        cmd.arg(format!("--print={text}")).args(["--print-timeout", &format!("{}s", req.limit.as_secs())]).args(args);
        cmd.args(req.resume.iter().flat_map(|id| ["--conversation", id]));
        cmd.current_dir(&req.cwd).envs(req.env.iter().map(|(k, v)| (k, v)));
        let mut read = Reader::new(req);
        match cli::run(&mut cmd, "", &|t| req.left(app, t).is_none(), stop, &mut |l| read.line(l, on)) {
            Ok(ended) => only_this_time(app, &SUMS, read.finish(req, &ended, stop.is(), started.elapsed())),
            Err(e) => Outcome::failed(Fail::Down, format!("Gemini 를 켜지 못했어요: {e}")),
        }
    }

    fn acp(&self, app: &A, p: &Program, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let mut cmd = self.command(p);
        cmd.arg("acp").current_dir(&req.cwd);
        if req.only.is_some() {
            cmd = cage::wrap(cmd, req, &req.cwd);
        }
        acp::run(acp::Way { who: "Gemini".into(), cmd, model: self.chosen(req) }, app, req, on, stop)
    }
}

/// `--output-format stream-json` 의 줄을 읽는다.
#[derive(Default)]
struct Reader {
    stream: bool,
    session: Option<String>,
    step: Value,
    text: String,
    result: Value,
}

impl Hear for Reader {
    fn line(&mut self, line: &str, on: &mut dyn FnMut(Event)) -> Next {
        let m = parse(line);
        match st(&m["event"]) {
            "init" => {
                if let Some(id) = m["conversation_id"].as_str() {
                    self.session = Some(id.into());
                    on(Event::Session(id.into()));
                }
            }
            "step_update" => self.step(&m["step_update"], on),
            "result" => {
                self.result = m["result"].clone();
                return Next::Last;
            }
            _ => {}
        }
        Next::More
    }

    fn silent(&self) -> bool {
        self.text.is_empty()
    }

    fn finish(self, req: &Req, ended: &Ended, stopped: bool, took: Duration) -> Outcome {
        let (r, u) = (&self.result, &self.result["usage"]);
        let mut usage = empty_usage();
        for (to, from) in [("input_tokens", "input_tokens"), ("output_tokens", "output_tokens"), ("cache_read", "cache_read_tokens")] {
            usage[to] = json!(int(&u[from]));
        }
        usage["duration_ms"] = json!(took.as_millis() as i64);
        usage["turns"] = json!(int(&r["num_turns"]));
        let answer = st(&r["response"]).to_string();
        let mut out = Outcome { text: answer, session: self.session, usage, ..Default::default() };
        if stopped {
            out.fail = Some(Fail::Stopped);
        } else if ended.late {
            out.fail = Some(Fail::Timeout);
            out.why = format!("{}초 안에 끝나지 않았어요.", req.limit.as_secs());
        } else if !st(&r["status"]).eq_ignore_ascii_case("success") {
            out.why = [st(&r["error"]), &out.text, &ended.err]
                .into_iter()
                .find(|s| !s.is_empty())
                .map(|s| head(s, 600))
                .unwrap_or_else(|| format!("Gemini 가 답 없이 끝났어요(끝난 값 {}).", ended.code));
            out.fail = Some(if r.is_null() && ended.err.is_empty() { Fail::Down } else { fault::classify(&out.why) });
        }
        shaped(req, out)
    }
}

impl Reader {
    fn new(req: &Req) -> Reader {
        Reader { stream: req.stream, ..Default::default() }
    }

    fn step(&mut self, s: &Value, on: &mut dyn FnMut(Event)) {
        let (id, state) = (s["step_index"].to_string(), st(&s["state"]));
        match st(&s["step_type"]) {
            "agent_response" => {
                let piece = st(&s["text_delta"]);
                if !piece.is_empty() {
                    if self.step != s["step_index"] && !self.text.is_empty() {
                        on(Event::Gap);
                        self.text.clear();
                    }
                    self.step = s["step_index"].clone();
                    self.text.push_str(piece);
                    if self.stream {
                        on(Event::Delta(piece.into()));
                    }
                }
                if state == "DONE" && !self.text.is_empty() {
                    on(Event::Text(self.text.clone()));
                }
            }
            "tool" if state == "ACTIVE" => on(Event::Tool { id, name: st(&s["tool_name"]).into(), input: s["tool_info"]["parameters"].clone() }),
            "tool" if ["DONE", "FAILED", "ERROR"].contains(&state) => {
                let info = &s["tool_info"];
                let said = ["result", "output", "error"].iter().map(|k| &info[*k]).find(|v| !v.is_null()).cloned().unwrap_or_default();
                let text = said.as_str().map(String::from).unwrap_or_else(|| said.to_string());
                on(Event::ToolEnd { id, ok: state == "DONE" && info["error"].is_null(), text: head(&text, 2000) });
            }
            _ => {}
        }
    }
}

/// 모양을 정한 물음이면 답에서 JSON 을 꺼낸다. 스스로 모양을 지키지 못하는 AI 가 함께 쓴다.
pub fn shaped(req: &Req, mut out: Outcome) -> Outcome {
    if out.ok() && req.schema.is_some() {
        out.data = shape::find(&out.text);
        if out.data.is_none() {
            out.why = format!("정해진 형식으로 답하지 않았어요: {}", head(&out.text, 200));
            out.fail = Some(Fail::Other);
        }
    }
    fault::settle(out)
}

impl Engine for Agy {
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> &str {
        "agy"
    }
    fn label(&self) -> String {
        set::label_of(&self.conf, "Gemini")
    }
    fn auth(&self) -> Auth {
        Auth::Subscription
    }
    fn cut_off(&self) -> bool {
        reach::cut("www.googleapis.com", &self.conf)
    }
    fn available(&self) -> bool {
        self.program().is_some()
    }
    fn place(&self) -> Option<String> {
        self.program().map(|p| p.place.to_string_lossy().into_owned())
    }

    fn models(&self) -> Vec<String> {
        if let Some(set) = set::models_of(&self.conf) {
            return set;
        }
        if let Some((at, list)) = SEEN.lock().as_ref() {
            if at.elapsed() < if list.is_empty() { NO_MODELS } else { MODELS } {
                return list.clone();
            }
        }
        let Some(p) = self.program() else { return vec![] };
        let out = crate::os::proc::output(self.command(&p).arg("models").current_dir(conf::home()), None, Duration::from_secs(20));
        // 한 줄에 하나: 이름, 탭, 설명
        let list: Vec<String> = out
            .map(|o| o.out.lines().filter_map(|l| l.split_once('\t')).map(|(id, _)| id.trim().to_string()).filter(|id| !id.contains(' ')).collect())
            .unwrap_or_default();
        *SEEN.lock() = Some((Instant::now(), list.clone()));
        list
    }

    fn quota(&self) -> Option<Quota> {
        let out =
            crate::os::proc::output(self.command(&self.program()?).args(["usage", "--json"]).current_dir(conf::home()), None, Duration::from_secs(30)).ok()?;
        let windows = windows(&parse(&out.out));
        (!windows.is_empty()).then(|| Quota { windows, ..Default::default() })
    }

    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let Some(p) = self.program() else { return Outcome::failed(Fail::Down, pc!("이 PC 에서 Gemini(agy)를 찾지 못했어요.")) };
        let _ = std::fs::create_dir_all(&req.cwd);
        if req.tools == Tools::All {
            return self.acp(app, &p, req, on, stop);
        }
        let req = &opened(req);
        let agent = self.agent(req);
        // 도구를 좁혀 주는 우리 에이전트가 없으면, 파일만 보기는 하나씩 묻는 길로 간다
        let plain =
            |on: &mut dyn FnMut(Event)| if req.tools == Tools::Files { self.acp(app, &p, req, on, stop) } else { self.print(app, &p, req, None, on, stop) };
        if agent.is_none() {
            return plain(on);
        }
        let out = self.print(app, &p, req, agent.as_ref(), on, stop);
        if !unknown_agent(&out) {
            return out;
        }
        self.agent_off();
        plain(on)
    }

    fn draws(&self) -> bool {
        self.may_draw()
    }

    fn draw(&self, look: &str, model: &str, limit: Duration, stop: &Stop) -> Result<PathBuf, String> {
        self.paint(look, model, limit, stop)
    }

    fn ready(&self, app: &A, req: &Req) {
        if let Some(p) = self.program() {
            self.seated(&p, req, self.agent(req).as_ref(), |way, req| warm::ready(app, way, req));
        }
    }
}

/// 그림을 받는 옵션이 없어 파일을 열어 보게 한다.
pub(super) fn opened(req: &Req) -> std::borrow::Cow<'_, Req> {
    if req.pics.is_empty() {
        return std::borrow::Cow::Borrowed(req);
    }
    let pics = req.pics.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
    let prompt = format!("먼저 view_file 로 이 그림을 열어 본다. 다른 도구는 쓰지 않는다: {pics}\n\n{}", req.prompt);
    std::borrow::Cow::Owned(Req { tools: Tools::Read, prompt, ..req.clone() })
}

/// `agy usage --json` 의 남은 비율을 쓴 비율로. 구독에 딸린 다른 회사 모델은 쓴 적이 있을 때만 보인다.
fn windows(d: &Value) -> Vec<Window> {
    let mut out = vec![];
    for g in d["command"]["data"]["groups"].as_array().into_iter().flatten() {
        for b in g["buckets"].as_array().into_iter().flatten() {
            let name = match st(&b["window"]) {
                "5h" => "5시간",
                "weekly" => "이번 주",
                _ => continue,
            };
            let Some(left) = b["remaining_fraction"].as_f64() else { continue };
            let id = st(&b["id"]);
            if !id.starts_with("gemini") && left >= 1.0 {
                continue;
            }
            let group = match id {
                i if i.starts_with("gemini") => "",
                i if i.starts_with("3p") => "Claude·GPT",
                _ => st(&g["name"]),
            };
            let reset = chrono::DateTime::parse_from_rfc3339(st(&b["reset_time"])).ok().map(|t| t.timestamp() as f64).filter(|t| *t > 86400.0 * 365.0);
            out.push(Window { name: name.into(), group: group.into(), pct: 100.0 - left * 100.0, reset, ..Default::default() });
        }
    }
    out.sort_by(|a, b| (&a.group, a.name != "5시간").cmp(&(&b.group, b.name != "5시간")));
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fake, own_app, room};
    use super::*;

    #[test]
    fn a_gemini_that_does_not_know_our_agent_is_asked_the_plain_way() {
        for warm in [true, false] {
            let name = if warm { "gemini-old-warm" } else { "gemini-old" };
            let (app, cwd) = (own_app(), room(name));
            let e = Agy::new(name, json!({"bin": fake("agy_many.py"), "warm": warm, "env": {"AGY_OLD": "1"}}));
            let req = Req { tools: Tools::Read, stream: true, cwd, limit: Duration::from_secs(20), ..Req::new(Role::Talk, "하나") };
            assert!(e.agent(&req).is_some());
            let out = e.run(&app, &req, &mut |_| {}, &Stop::default());
            assert!(out.ok() && !out.text.is_empty(), "{out:?}");
            // 다음부터는 곧바로 보통의 길로 간다. 윈도우의 흉내는 .cmd 라 켜 둔 자리가 아니면 처음부터 에이전트가 없는 acp 로 간다
            assert_eq!(e.agent(&req).is_some(), cfg!(windows) && !warm);
            warm::close(&app);
        }
    }

    #[test]
    fn our_agent_is_not_told_what_it_can_not_do_anyway() {
        crate::temp::shared_data("engines"); // 에이전트 파일을 자료 폴더에 적는다
        let e = Agy::new("gemini-words", json!({}));
        let req = Req { tools: Tools::Read, system: "지시".into(), cwd: "/work".into(), ..Req::new(Role::Talk, "안녕") };
        let agent = e.agent(&req).unwrap();
        assert_eq!(agent[1], "plop-read");
        assert_eq!(e.asked(&req, Some(&agent)).0, "[파일 도구의 시작 폴더] /work\n\n[지시문]\n지시\n\n[받은 글]\n안녕");
        assert!(e.asked(&req, None).0.starts_with("파일을 만들거나 고치지 말고"));
        assert_eq!(e.agent(&Req { tools: Tools::Files, ..req.clone() }).unwrap()[1], "plop-files");
        // 이어 말할 때는 지시문도 시작 폴더도 이미 받았다
        assert_eq!(e.asked(&Req { resume: Some("g1".into()), ..req }, Some(&agent)).0, "안녕");
    }
}

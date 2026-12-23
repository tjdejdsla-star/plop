//! Gemini(Antigravity CLI `agy`, Google 계정 로그인). server/engines/agy.py 의 자리.
//! 대화와 나누기는 `--print` 로 한 번에 묻고, 맡긴 일과 명령줄에 실을 수 없는 글은 `agy acp` 로 돌린다(agy_work.rs).
//! 지시문을 따로 주는 옵션이 없어 글 앞에 붙인다. 대화에 남으므로 이어 말할 때는 다시 붙이지 않는다.
use super::cli::Next;
use super::find::{self, Look, Program};
use super::link::Maker;
use super::*;
use crate::conf;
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

    pub(super) fn command(&self, p: &Program) -> std::process::Command {
        let mut c = p.command();
        for k in KEYS {
            c.env_remove(k);
        }
        c.envs(set::profile_dir(&self.conf).map(|d| (MAKER.profile, d))).envs(set::extra_env(&self.conf));
        c
    }

    /// 앞에 지시문을 붙인 글.
    pub(super) fn text(req: &Req) -> String {
        let mut text = req.prompt.clone();
        if !req.system.is_empty() && req.resume.is_none() {
            text = format!("[지시문]\n{}\n\n[받은 글]\n{text}", req.system);
        }
        let lead = match req.tools {
            Tools::None => "도구를 쓰지 말고 글로만 답한다.\n\n",
            Tools::Read => "파일을 만들거나 고치지 말고, 읽기와 찾기만 해서 답한다.\n\n",
            Tools::All => "",
        };
        if let Some(s) = &req.schema {
            text.push_str(&shape::ask_for(s));
        }
        format!("{lead}{text}")
    }

    pub(super) fn chosen(&self, req: &Req) -> Option<String> {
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

    /// 글을 명령줄에 실을 수 있나. .cmd 를 거치면 줄바꿈과 따옴표도 깨진다.
    fn fits(p: &Program, req: &Req) -> bool {
        !p.batch() && Agy::text(req).encode_utf16().count() <= LINE
    }

    /// 한 번 묻고 답을 받는다.
    fn print(&self, p: &Program, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let text = Agy::text(req);
        let started = Instant::now();
        let mut cmd = self.command(p);
        // 글은 --print= 에 붙여야 한다. 띄어 쓰면 다음 옵션을 글로 읽는다
        cmd.arg(format!("--print={text}")).args(["--output-format", "stream-json", "--print-timeout", &format!("{}s", req.limit.as_secs())]);
        if let Some(m) = self.chosen(req) {
            cmd.args(["--model", &m]);
        }
        if let Some(id) = &req.resume {
            cmd.args(["--conversation", id]);
        }
        cmd.current_dir(&req.cwd).envs(req.env.iter().map(|(k, v)| (k, v)));
        let mut read = Reader { stream: req.stream, ..Default::default() };
        match cli::run(&mut cmd, "", req.limit, stop, &mut |l| read.line(&parse(l), on)) {
            Ok(ended) => Outcome { model: self.chosen(req), ..read.finish(req, &ended, stop.is(), started.elapsed()) },
            Err(e) => Outcome::failed(Fail::Down, format!("Gemini 를 켜지 못했어요: {e}")),
        }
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

impl Reader {
    fn line(&mut self, m: &Value, on: &mut dyn FnMut(Event)) -> Next {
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

    fn finish(self, req: &Req, ended: &cli::Ended, stopped: bool, took: Duration) -> Outcome {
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

/// 모양을 정한 물음이면 답에서 JSON 을 꺼낸다. 스스로 모양을 지키지 못하는 AI 가 함께 쓴다.
pub fn shaped(req: &Req, mut out: Outcome) -> Outcome {
    if out.ok() && req.schema.is_some() {
        out.data = shape::find(&out.text);
        if out.data.is_none() {
            out.why = format!("정한 모양으로 답하지 않았어요: {}", head(&out.text, 200));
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
        if req.tools == Tools::All || !Agy::fits(&p, req) {
            super::agy_work::run(self, &p, app, req, on, stop)
        } else {
            self.print(&p, req, on, stop)
        }
    }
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

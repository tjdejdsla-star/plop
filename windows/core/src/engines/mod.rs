//! AI 프로그램(엔진)과의 약속. plop 은 AI 에게 세 가지만 시킨다.
//!
//!   Plan  받은 글을 일 단위로 나누기      (도구 없음, 한 번에 답)
//!   Talk  물음에 바로 답하기              (읽기 도구만, 글자가 늘어나며 옴)
//!   Work  맡은 일을 끝까지 하기           (모든 도구, 허용이 필요하면 카드로 물음)
//!
//! 새 AI 붙이기: Engine 을 구현한 파일 하나를 만들고 `set.rs` 의 `make()` 에 한 줄 더한다.
//! 깔고 로그인하는 화면에도 나오게 하려면 그 파일의 `MAKER` 를 `link.rs` 의 `MAKERS` 에 더한다. 다른 곳은 고치지 않는다.
//!
//! 한도에 걸렸을 때(Fail::Limit): `limited(app, e, model, &out)` 를 부르면 풀릴 때까지 쉬게 해 두고, chain 을 다시 부르면 다음 AI 가 온다.
mod accounts;
mod acp;
mod agy;
mod alias;
#[cfg(target_os = "macos")]
pub mod cage;
#[cfg(not(target_os = "macos"))]
#[path = "cage_off.rs"]
pub mod cage;
mod choices;
mod claude;
mod claude_read;
pub mod claude_super;
mod claude_usage;
mod cli;
mod codex;
mod codex_read;
mod connect;
pub mod cool;
mod doctor;
mod fault;
mod find;
mod indoors;
pub use indoors::WHY as STRAYED;
mod link;
mod local;
mod menu;
mod more;
mod newer;
mod reach;
mod resume;
mod roles;
mod rpc;
mod set;
mod shape;
mod signin;
mod spent;
#[cfg(test)]
mod tests;
mod toolbox;
mod warm;
mod web;

pub use choices::when_ko;
pub use claude::GATE;
pub use claude_read::opens as claude_opens;
pub use codex::{label as codex_label, windows as codex_windows};
pub use cool::{answered, limited, rest, rest_model, resting, resting_models, waits, wake};
pub use doctor::at_least;
pub use fault::{classify, limit_notice, reset_in};
pub use link::{back_since, claude_command, connections, down_text, login_text, missing_text, none_ready, poke, signed_out};
pub use menu::own;
pub use resume::resume;
pub use set::{all, built_in, chain, confs, get, listed, name_of, overview};
#[cfg(test)]
pub use tests::{app as test_app, fake, model_server, own_app, room as test_room};
pub use warm::most as warm_seats;
pub use web::PIECE;

use crate::app::A;
use crate::os::proc::Killer;
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Role {
    Plan,
    Talk,
    Work,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Plan => "plan",
            Role::Talk => "talk",
            Role::Work => "work",
        }
    }
}

/// 쓸 수 있는 도구.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tools {
    #[default]
    None,
    /// 웹에서 찾기만. 남의 글을 읽는 AI 가 이 컴퓨터의 파일을 보지 않게
    Seek,
    /// 이 컴퓨터의 파일 읽기만. 남의 글을 함께 읽을 때, 그 글이 시켜도 본 것이 인터넷으로 나갈 길이 없게
    Files,
    /// 읽기와 찾기, 웹 보기
    Read,
    /// 모두. 허용이 필요하면 카드로 묻는다
    All,
}

/// 새 대화에만 쓰는 기록 방식. 작업 경로나 권한은 바꾸지 않는다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ThreadHistory {
    #[default]
    Default,
    TemporaryReview,
    Named(String),
}

/// 실행 하나의 주문서.
#[derive(Clone, Debug)]
pub struct Req {
    pub role: Role,
    pub prompt: String,
    /// 덧붙일 지시문
    pub system: String,
    /// 비면 그 AI 의 기본 모델
    pub model: String,
    /// 생각하는 노력(low, medium, high, xhigh, max). 비면 그대로
    pub effort: String,
    pub cwd: PathBuf,
    pub history: ThreadHistory,
    /// 이어 할 대화 번호
    pub resume: Option<String>,
    /// 이으려던 대화가 없으면 새로 시작하지 않고 알린다
    pub strict: bool,
    /// 그 대화는 두고 갈래를 내어 잇는다(밖에서 하던 대화)
    pub fork: bool,
    pub tools: Tools,
    /// 이 자리와 임시 폴더, 캐시에만 쓸 수 있게 가둔다(cage). 남의 결과를 직접 돌려 보는 검토
    pub only: Option<Vec<PathBuf>>,
    /// 답을 이 모양(JSON Schema)으로. 받지 못하는 AI 는 지시문에 적어 준다
    pub schema: Option<Value>,
    /// 도구 없이 글과 함께 보여 줄 그림
    pub pics: Vec<PathBuf>,
    /// 읽기 도구에 더해 열어 줄 도구 이름
    pub allow: Vec<String>,
    pub limit: Duration,
    /// 일 번호(허용 카드와 기록에 쓴다)
    pub job: Option<i64>,
    /// 쓴 양을 적을 때의 갈래. 비면 맡은 노릇의 이름
    pub kind: &'static str,
    /// 글자가 늘어나는 대로 받기
    pub stream: bool,
    /// 가벼운 일: 딸린 도구를 덜 읽고 빨리 시작한다
    pub light: bool,
    /// 더 줄 환경 변수
    pub env: Vec<(String, String)>,
    /// 일에 붙일 꾸러미와 MCP 서버
    pub gear: crate::extend::Gear,
    /// 이 일에만 쥐여 준 손(로그인된 Chrome, 화면, 이어 둔 앱)
    pub hand: Option<crate::hands::Hand>,
}

impl Req {
    /// 화면이 한국어가 아니면 그 말로 답하라는 한 단락이 글 끝에 붙는다.
    pub fn new(role: Role, prompt: impl Into<String>) -> Req {
        let (mut prompt, rule): (String, _) = (prompt.into(), crate::i18n::ai_rule());
        if !rule.is_empty() && !prompt.contains("[Language]") {
            prompt = format!("{}\n\n{rule}", prompt.trim_end());
        }
        Req {
            role,
            prompt,
            system: String::new(),
            model: String::new(),
            effort: String::new(),
            cwd: crate::conf::work_dir(),
            history: ThreadHistory::Default,
            resume: None,
            strict: false,
            fork: false,
            tools: Tools::None,
            only: None,
            schema: None,
            pics: vec![],
            allow: vec![],
            limit: Duration::from_secs(180),
            job: None,
            kind: "",
            stream: false,
            light: false,
            env: vec![],
            gear: Default::default(),
            hand: None,
        }
    }

    /// 남은 시간. 확인 카드의 답을 기다린 동안은 일한 시간이 아니라서 빼고 센다. 다 썼으면 None.
    pub fn left(&self, app: &A, start: Instant) -> Option<Duration> {
        let took = start.elapsed();
        let rest = |most: Duration| most.checked_sub(took).filter(|d| !d.is_zero());
        rest(self.limit).or_else(|| rest(self.limit + app.store.asked_for(self.job?, now() - took.as_secs_f64())))
    }
}

/// 도는 동안 하나씩 오는 것.
#[derive(Clone, Debug)]
pub enum Event {
    /// 이어 하기에 쓸 대화 번호
    Session(String),
    /// 답의 다음 조각(stream 일 때)
    Delta(String),
    /// 도구를 쓴 뒤 새 말이 시작됨
    Gap,
    /// 말 한 덩어리(진행 표시 [단계 N] 을 찾는 데 쓴다)
    Text(String),
    /// 도구를 부름
    Tool {
        id: String,
        name: String,
        input: Value,
    },
    ToolEnd {
        id: String,
        ok: bool,
        text: String,
    },
    /// 한도 안내(그 AI 가 준 그대로)
    Limit(Value),
    /// 진짜로 쓰인 모델
    Model(String),
    /// 아직 하는 중이라는 기척
    Beat,
}

/// 끝까지 못 한 까닭.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fail {
    /// 한도(다른 AI 로 넘긴다)
    Limit,
    /// 로그인이 풀림
    Login,
    Timeout,
    /// 켜지지 않거나 닿지 않음, 빈 답
    Down,
    /// 사용자가 멈춤
    Stopped,
    Other,
}

impl Fail {
    pub fn name(self) -> &'static str {
        match self {
            Fail::Limit => "limit",
            Fail::Login => "login",
            Fail::Timeout => "timeout",
            Fail::Down => "down",
            Fail::Stopped => "stopped",
            Fail::Other => "other",
        }
    }
}

/// 실행 하나의 끝.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub text: String,
    /// schema 를 준 때: 그 모양의 답
    pub data: Option<Value>,
    pub fail: Option<Fail>,
    /// 오류 글(기록과 까닭 찾기용)
    pub why: String,
    pub session: Option<String>,
    pub model: Option<String>,
    /// {"input_tokens","output_tokens","cache_read","cache_write","cost","duration_ms","turns"}
    pub usage: Value,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.fail.is_none()
    }

    pub fn failed(fail: Fail, why: impl Into<String>) -> Outcome {
        Outcome { fail: Some(fail), why: why.into(), usage: empty_usage(), ..Default::default() }
    }

    /// 실행 기록(runs)에 적을 쓴 양. 걸린 시간을 알려 주지 않는 AI 는 부른 때부터 잰다.
    pub fn spent(&self, started: f64) -> Value {
        let mut u = if self.usage.is_object() { self.usage.clone() } else { empty_usage() };
        u["ok"] = json!(self.ok());
        u["fail"] = json!(self.fail.map(Fail::name));
        if int(&u["duration_ms"]) == 0 {
            u["duration_ms"] = json!(((now() - started) * 1000.0) as i64);
        }
        u
    }

    /// AI 에게 닿지도 못했나(인터넷이 끊겼다).
    pub fn offline(&self) -> bool {
        self.fail == Some(Fail::Down) && fault::offline(&self.why)
    }

    /// 한도가 아니라 종량제 충전 잔액이 없어서 멈췄나(화면에 다르게 말해 준다).
    pub fn unpaid(&self) -> bool {
        self.fail == Some(Fail::Limit) && fault::billing(&self.why)
    }
}

/// 밖에서 멈추는 손잡이. 복사해 두고 `now()` 를 부르면 도는 프로그램까지 끝난다.
#[derive(Clone, Default)]
pub struct Stop(Arc<StopIn>);

#[derive(Default)]
struct StopIn {
    on: AtomicBool,
    kill: Mutex<Option<Killer>>,
}

impl Stop {
    pub fn now(&self) {
        self.0.on.store(true, Ordering::SeqCst);
        if let Some(k) = self.0.kill.lock().as_ref() {
            k.kill();
        }
    }

    pub fn is(&self) -> bool {
        self.0.on.load(Ordering::SeqCst)
    }

    /// 맡은 프로그램이 띄운 것 가운데 하나인가.
    pub fn holds(&self, pid: u32) -> bool {
        self.0.kill.lock().as_ref().is_some_and(|k| k.holds(pid))
    }

    /// 엔진이 띄운 프로그램을 맡긴다. 이미 멈추라고 했으면 바로 끝낸다.
    pub fn watch(&self, k: Killer) {
        let mut held = self.0.kill.lock(); // now() 는 눌렀다고 적고 나서 이 자리를 본다. 먼저 쥐어야 둘 사이로 새지 않는다
        if self.is() {
            k.kill();
        }
        *held = Some(k);
    }

    /// 프로그램이 스스로 끝났다. 손잡이를 놓아 남은 자식까지 정리되게 한다.
    pub fn unwatch(&self) {
        *self.0.kill.lock() = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Auth {
    /// 구독 로그인
    Subscription,
    /// 종량제 열쇠
    Key,
    /// 내 컴퓨터
    Local,
}

impl Auth {
    pub fn name(self) -> &'static str {
        match self {
            Auth::Subscription => "subscription",
            Auth::Key => "key",
            Auth::Local => "local",
        }
    }
}

/// 그 AI 가 스스로 알려 준 요금제와 한도.
#[derive(Clone, Debug, Default)]
pub struct Quota {
    pub plan: String,
    pub account: String,
    pub windows: Vec<Window>,
}

/// 한도 창 하나.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    /// Claude 의 창 종류(five, week, week_<모델>). 다른 AI 는 비운다
    pub kind: String,
    /// 화면에 보일 이름: 5시간, 이번 주
    pub name: String,
    /// 따로 세는 모델 묶음(없으면 빈 글)
    pub group: String,
    /// 쓴 비율(0~100)
    pub pct: f64,
    /// 새로 시작하는 때
    pub reset: Option<f64>,
}

pub trait Engine: Send + Sync {
    /// 설정에 적는 이름: claude, codex, gemini, local
    fn name(&self) -> &str;
    /// 종류: claude_code, codex, agy, openai
    fn kind(&self) -> &str;
    /// 화면에 보이는 이름
    fn label(&self) -> String;
    fn auth(&self) -> Auth;
    /// 이 PC 에서 지금 쓸 수 있나(깔려 있고 로그인됨)
    fn available(&self) -> bool;
    /// 실행 파일 자리나 주소
    fn place(&self) -> Option<String>;
    fn models(&self) -> Vec<String> {
        vec![]
    }
    /// 그 모델에서 고를 수 있는 노력. 모르면 None.
    fn efforts(&self, _model: &str) -> Option<Vec<String>> {
        None
    }
    /// 남은 한도를 그 AI 의 프로그램에게 묻는다(모델은 부르지 않는다). 물을 길이 없으면 None.
    fn quota(&self) -> Option<Quota> {
        None
    }
    /// 인터넷이 끊겨 닿을 수 없나. 살피느라 몇 초 걸리기도 한다. 이 PC 에서 도는 AI 와 알 수 없는 것은 아니라고 한다.
    fn cut_off(&self) -> bool {
        false
    }
    /// 길어진 대화를 스스로 간추리며 잇나. 그러면 이어 시킨 말이 쌓이거나 모델이 바뀌어도 앞 대화를 버리지 않는다.
    fn folds(&self) -> bool {
        self.kind() == "claude_code"
    }
    /// 곧 이런 물음이 온다: 켜지기를 기다리지 않게 미리 켜 둔다. 켜 둘 수 없는 AI 는 하지 않는다.
    fn ready(&self, _app: &A, _req: &Req) {}
    /// 대화에서 그림 한 장을 그릴 수 있나(구독 안에서만).
    fn draws(&self) -> bool {
        false
    }
    /// 한 장을 그린다 → AI 가 만든 그림 파일, 못 그렸으면 그 AI 의 오류 글.
    fn draw(&self, _look: &str, _model: &str, _limit: Duration, _stop: &Stop) -> Result<PathBuf, String> {
        Err(String::new())
    }
    /// 돌린다. 끝날 때까지 기다리며 on 으로 하나씩 알린다. stop 이 눌리면 Fail::Stopped.
    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome;
}

pub type E = Arc<dyn Engine>;

/// 다른 조각이 AI 에게 짧게 한 번 묻는다(제목 짓기, 때 알아듣기 …). schema 를 주면 그 모양의 JSON 이 온다.
/// 가볍고 빠른 AI 부터 묻고, 안 되면 다음 AI 로 넘어간다. 모두 안 되면 까닭.
pub fn once(app: &A, prompt: &str, system: &str, schema: Option<Value>, limit: Duration) -> Result<Outcome, String> {
    errand(app, None, prompt, system, schema, limit)
}

/// 이미 있는 일에 딸린 짧은 부탁(보고 다듬기 …). 쓴 양이 그 일의 몫으로 적힌다.
pub fn once_for(app: &A, job: i64, prompt: &str, schema: Value, limit: Duration) -> Result<Outcome, String> {
    errand(app, Some(job), prompt, "", Some(schema), limit)
}

fn errand(app: &A, job: Option<i64>, prompt: &str, system: &str, schema: Option<Value>, limit: Duration) -> Result<Outcome, String> {
    let mut why = "지금 쓸 수 있는 AI 가 없어요.".to_string();
    for (e, model) in crate::route::small(app, Role::Plan) {
        let req = Req { system: system.into(), model, schema: schema.clone(), limit, light: true, job, ..Req::new(Role::Plan, prompt) };
        let out = quiet(app, e.as_ref(), &req);
        if out.ok() {
            return Ok(out);
        }
        why = head(&out.why, 300);
    }
    Err(why)
}

/// 사건을 보여 줄 곳이 없는 부탁을 돌리고 쓴 양을 적는다. 한도 안내도 적어 두어야, 막혔을 때 언제까지 쉴지 안다.
pub fn quiet(app: &A, e: &dyn Engine, req: &Req) -> Outcome {
    heard(app, e, req, &mut |_| {})
}

/// quiet 와 같되, 도구를 부른 것과 그 결과를 on 이 듣는다.
pub fn heard(app: &A, e: &dyn Engine, req: &Req, on: &mut dyn FnMut(&Event)) -> Outcome {
    let started = now();
    let (stop, mut strayed) = (Stop::default(), false);
    let mut hear = |ev| {
        if let Event::Tool { name, input, .. } = &ev {
            if req.tools == Tools::Files && !strayed && indoors::strays(app, name, input) {
                strayed = true;
                stop.now();
            }
        }
        on(&ev);
        if let Event::Limit(v) = ev {
            crate::usage::heard(app, e.name(), &v);
        }
    };
    let mut out = e.run(app, req, &mut hear, &stop);
    if strayed {
        out = Outcome { text: String::new(), data: None, session: None, fail: Some(Fail::Other), why: indoors::WHY.into(), ..out };
    }
    let model = out.model.as_deref().unwrap_or(&req.model);
    let kind = match req.role {
        _ if !req.kind.is_empty() => req.kind,
        Role::Plan if req.job.is_some() => "gate", // 일이 이미 있으면 나누기가 아니라 그 일의 보고 다듬기
        role => role.name(),
    };
    app.store.add_run(req.job, kind, started, &out.spent(started), Some(e.name()), Some(model));
    if out.fail == Some(Fail::Limit) {
        limited(app, e, &req.model, &out);
    }
    out
}

/// 쓴 양의 빈 꼴.
pub fn empty_usage() -> Value {
    json!({"input_tokens": 0, "output_tokens": 0, "cache_read": 0, "cache_write": 0, "cost": 0, "duration_ms": 0, "turns": 0})
}

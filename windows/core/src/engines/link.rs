//! 이 PC 에서 AI 를 찾아 붙인다(server/detect.py). 켤 때와 한 시간마다, 연결 단추를 누른 뒤에 다시 본다.
//!
//! 상태 넷: ready(바로 씀) | login(로그인만 하면 됨) | install(회사 앱은 있고 도구를 깔면 씀) | none(없음).
//! 로그인은 그 회사 도구의 상태 명령으로만 확인한다. 로그인 정보 파일이나 열쇠 보관소는 열지 않는다.
use super::find::{self, Look, Program};
use super::{agy, alias, claude, codex, local, set, signin, Auth, Engine, Outcome};
use crate::app::{App, A};
use crate::conf;
use crate::os::proc::{self, Output};
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// 연결해 줄 수 있는 AI 하나. 엔진 파일마다 제 것을 내놓는다.
pub struct Maker {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub look: Look,
    /// 회사가 문서에 적은 설치 한 줄: PowerShell, 그 밖의 셸. 여럿이면 앞의 것이 안 될 때 다음 것을 해 본다
    pub install: [&'static [&'static str]; 2],
    /// 로그인했는지 묻는 명령과 그 답 읽기. 알 수 없으면 None(막지 않는다)
    pub status: &'static [&'static str],
    pub signed: fn(&Output) -> Option<bool>,
    pub login: &'static [&'static str],
    /// 로그인 안내: "브라우저에서 Claude 계정으로"
    pub whose: &'static str,
    /// 회사 앱 이름과, 윈도우에서 그 앱의 꾸러미 이름 앞부분
    pub app: (&'static str, &'static [&'static str]),
    /// macOS 에서 그 회사 앱의 이름(Applications 폴더의 것)
    pub bundles: &'static [&'static str],
    /// 로그인 자료 폴더를 바꾸는 환경 변수(계정을 여럿 둘 때)
    pub profile: &'static str,
}

pub const MAKERS: [Maker; 3] = [claude::MAKER, codex::MAKER, agy::MAKER];
const EVERY: Duration = Duration::from_secs(3600);

/// 마지막으로 찾은 것과, 지금 하고 있는 연결.
#[derive(Default)]
pub struct Links {
    seen: Mutex<Seen>,
    pub(super) busy: Mutex<HashMap<&'static str, Busy>>,
    /// 곧 찾으려는 스레드가 떠 있나
    soon: AtomicBool,
    /// 마지막으로 찾기 시작한 때
    looked: Mutex<Option<Instant>>,
}

#[derive(Default)]
struct Seen {
    at: String,
    tools: Vec<Value>,
    note: String,
}

/// 설치나 로그인 하나. done 뒤에는 못 끝낸 까닭만 남는다.
pub struct Busy {
    pub what: &'static str,
    pub done: bool,
    pub note: String,
}

/// 앞의 객체에 뒤의 칸을 얹는다.
fn join(mut base: Value, more: Value) -> Value {
    for (k, v) in more.as_object().into_iter().flatten() {
        base[k] = v.clone();
    }
    base
}

pub fn maker(id: &str) -> Option<&'static Maker> {
    static ALL: [Maker; 3] = MAKERS;
    ALL.iter().find(|m| m.id == id)
}

/// 사람이 쓰는 그대로의 Claude Code 에게 딸린 것을 묻는 명령. 깔려 있지 않으면 None.
pub fn claude_command(args: &[&str]) -> Option<std::process::Command> {
    let m = maker("claude")?;
    Some(m.command(&m.program()?, args, &set::conf_of("claude")))
}

impl Maker {
    pub fn program(&self) -> Option<Program> {
        find::program(&self.look, st(&set::conf_of(self.id)["bin"]))
    }

    /// 회사 앱 안에 든 것인가.
    pub fn bundled(&self, p: &Program) -> bool {
        (self.look.inside)().contains(&p.place)
    }

    /// 상태와 로그인 명령. 종량제 열쇠를 로그인으로 착각하지 않게 열쇠 환경은 지운다.
    pub fn command(&self, p: &Program, args: &[&str], conf: &Value) -> std::process::Command {
        let mut c = p.command();
        c.args(args).current_dir(conf::home());
        c.envs(set::profile_dir(conf).map(|d| (self.profile, d)));
        for k in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "OPENAI_API_KEY", "CODEX_API_KEY"] {
            c.env_remove(k);
        }
        c
    }

    fn has_app(&self) -> bool {
        if !find::bundles(self.bundles).is_empty() {
            return true;
        }
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return false };
        let packages = std::fs::read_dir(local.join("Packages")).into_iter().flatten().flatten();
        packages.map(|e| e.file_name().to_string_lossy().into_owned()).any(|n| self.app.1.iter().any(|a| n.starts_with(a)))
    }
}

/// AI 하나의 지금 상태.
pub fn check(m: &Maker) -> Value {
    let base = json!({"id": m.id, "name": m.name, "type": m.kind, "checked": fmt("%Y-%m-%dT%H:%M:%S", now()), "action": null});
    let Some(p) = m.program() else {
        let (state, lead) = if m.has_app() { ("install", format!("{} 앱은 있어요. ", m.app.0)) } else { ("none", String::new()) };
        let say = format!("{lead}설치를 누르면 plop 이 공식 도구를 설치하고 로그인 창을 열어요.");
        return join(base, json!({"state": state, "via": "", "say": say, "action": {"do": "install", "label": "설치"}}));
    };
    let inside = m.bundled(&p);
    let via = if inside { format!("{} 앱 안", m.app.0) } else { pc!("이 PC").into() };
    let answer = proc::output(&mut m.command(&p, m.status, &Value::Null), None, Duration::from_secs(20)).ok();
    if answer.as_ref().and_then(|o| (m.signed)(o)) == Some(false) {
        let say = format!("로그인만 하면 돼요. 로그인을 누르면 {} 로그인하는 창이 열려요.", m.whose);
        return join(base, json!({"state": "login", "via": via, "say": say, "action": {"do": "login", "label": "로그인"}}));
    }
    let say = if inside { format!("{via}에 든 것으로 바로 써요.") } else { "바로 써요.".into() };
    let ready = join(base, json!({"state": "ready", "via": via, "say": say}));
    match answer.and_then(|o| signin::ends(&o.out)) {
        Some(end) => join(ready, json!({"ends": end})),
        None => ready,
    }
}

fn check_local() -> Value {
    let base = json!({"id": "local", "name": "로컬", "type": "openai", "checked": fmt("%Y-%m-%dT%H:%M:%S", now()), "action": null});
    let Some(app) = local::app() else {
        return join(base, json!({"state": "none", "hide": true, "say": "내 컴퓨터에서 실행되는 AI는 없어요."}));
    };
    let say = if local::up() {
        "실행 중이에요. 구독 없이 사용할 수 있어요."
    } else {
        "필요할 때 plop 이 실행해요. 구독 없이 사용할 수 있어요."
    };
    join(base, json!({"state": "ready", "via": app, "say": say}))
}

/// 모두 다시 찾고, 새로 붙은 AI 를 맡을 일에 더한다. 상태 명령을 기다리므로 스레드에서 부른다.
pub fn scan(app: &A) -> Value {
    let checks: Vec<_> = MAKERS.iter().map(|m| m.id).map(|id| std::thread::spawn(move || maker(id).map(check))).collect();
    let mut tools: Vec<Value> = checks.into_iter().filter_map(|t| t.join().ok().flatten()).collect();
    tools.push(check_local());
    if tools.iter().any(|t| t["id"] == claude::MAKER.id && t["state"] == "ready") {
        alias::look(&claude::MAKER);
    }
    signin::tell(app, &tools);
    let note = super::roles::add_new(app, &tools);
    let links = app.of::<Links>();
    {
        let mut seen = links.seen.lock();
        seen.at = fmt("%Y-%m-%dT%H:%M:%S", now());
        seen.tools = tools;
        if let Some(n) = note {
            seen.note = n;
        }
    }
    app.store.changed();
    state(app)
}

/// 화면의 연결 칸: 마지막으로 찾은 것에 지금 하는 일을 얹는다.
pub fn state(app: &A) -> Value {
    let links = app.of::<Links>();
    let (seen, busy) = (links.seen.lock(), links.busy.lock());
    let tools: Vec<Value> = seen
        .tools
        .iter()
        .map(|t| {
            let mut t = t.clone();
            match busy.get(st(&t["id"])) {
                Some(b) if !b.done => {
                    t["busy"] = json!(b.what);
                    t["say"] = json!(match b.what {
                        "install" => "공식 도구를 까는 중이에요.",
                        _ => "로그인 창을 열었어요. 로그인하면 자동으로 연결돼요.",
                    });
                }
                Some(b) if !b.note.is_empty() => t["note"] = json!(b.note),
                _ => {}
            }
            t
        })
        .collect();
    let mut out = json!({"at": seen.at, "tools": tools});
    if !seen.note.is_empty() {
        out["note"] = json!(seen.note);
    }
    out
}

/// 처음 안내에 보일 줄: 이 PC 의 AI 마다 바로 쓰는지, 로그인이나 설치가 남았는지.
pub fn connections(app: &A) -> Vec<Value> {
    let row = |t: &Value| {
        let step = if ["ready", "login"].contains(&st(&t["state"])) { st(&t["state"]) } else { "install" };
        let mut d = json!({"id": t["id"], "name": t["name"], "state": step, "say": t["say"]});
        for k in ["via", "action", "busy", "note"].iter().filter(|k| truthy(&t[**k])) {
            d[*k] = t[*k].clone();
        }
        d
    };
    state(app)["tools"].as_array().into_iter().flatten().filter(|t| !truthy(&t["hide"])).map(row).collect()
}

/// 다 찾아봤는데 바로 쓸 AI 가 하나도 없나. 아직 찾기 전이면 없다고 하지 않는다(켜자마자 띠가 떴다 사라지지 않게).
pub fn none_ready(app: &A) -> bool {
    let links = app.of::<Links>();
    let seen = links.seen.lock();
    !seen.at.is_empty() && !seen.tools.iter().any(|t| t["state"] == "ready")
}

/// 엔진 줄에 붙일 연결 상태 한 칸.
pub fn of_engine(state: &Value, name: &str) -> Option<Value> {
    let tool = state["tools"].as_array()?.iter().find(|t| engine_name(st(&t["id"])) == name)?;
    let keep = ["state", "say", "action", "via", "busy", "note"];
    Some(Value::Object(keep.iter().filter(|k| !tool[**k].is_null()).map(|k| (k.to_string(), tool[*k].clone())).collect::<Map<_, _>>()))
}

/// 이 AI 를 맡는 엔진 이름. 설정에서 다른 이름을 붙였으면 그 이름.
pub fn engine_name(id: &str) -> String {
    let confs = set::confs();
    let kind = maker(id).map(|m| m.kind).unwrap_or("openai");
    let ours = |c: &Value| st(&c["type"]) == kind && !truthy(&c["off"]);
    if confs.get(id).is_some_and(ours) {
        return id.into();
    }
    let plain = |c: &Value| ours(c) && !truthy(&c["use_api_key"]) && !truthy(&c["profile"]);
    confs.iter().find(|(_, c)| plain(c)).map(|(n, _)| n.clone()).unwrap_or_else(|| id.into())
}

/// 로그인이 풀린 것으로 보인 AI 인가. 모르면 아니라고 본다.
pub fn signed_out(app: &A, name: &str) -> bool {
    of_engine(&state(app), name).is_some_and(|l| l["state"] == "login")
}

/// 그때 뒤로 다시 찾아보니 이 AI 가 로그인되어 있나.
pub fn back_since(app: &A, name: &str, at: f64) -> bool {
    let state = state(app);
    st(&state["at"]) > fmt("%Y-%m-%dT%H:%M:%S", at).as_str() && of_engine(&state, name).is_some_and(|l| l["state"] == "ready")
}

/// 맡을 일과 대화의 AI 가 하나도 바로 쓸 수 없을 때, 작성칸 위에 보일 한 줄과 단추.
pub fn compose_block(app: &A) -> Option<Value> {
    let state = state(app);
    if st(&state["at"]).is_empty() {
        return None; // 아직 찾기 전에는 막지 않는다(켜자마자 잠겼다 풀리지 않게)
    }
    let c = conf::get();
    let names: Vec<&str> = ["work", "talk"].iter().flat_map(|r| c["roles"][*r].as_array().into_iter().flatten()).map(|r| st(&r["engine"])).collect();
    if names.is_empty() {
        return Some(json!({"say": "맡을 AI 가 정해지지 않았어요", "action": {"do": "settings", "label": "AI 고르기"}}));
    }
    let tools = state["tools"].as_array()?;
    let mut bad: Vec<&Value> = vec![];
    for name in names.iter().filter(|n| super::get(n).is_some()) {
        match tools.iter().find(|t| engine_name(st(&t["id"])) == **name) {
            Some(t) if t["state"] != "ready" => bad.push(t),
            _ => return None, // 찾기가 모르는 AI(열쇠로 쓰는 것)는 쓸 수 있다고 본다
        }
    }
    let worst = |t: &&Value| match st(&t["state"]) {
        "login" => 0,
        "install" => 1,
        _ => 2,
    };
    let t = bad.into_iter().min_by_key(worst)?;
    Some(if t["state"] == "login" {
        json!({"say": format!("지금 쓸 수 있는 AI 가 없어요 · {} 로그인이 풀렸어요", st(&t["name"])), "action": {"do": "login", "id": t["id"], "label": "로그인하기"}})
    } else {
        json!({"say": "지금 쓸 수 있는 AI 가 없어요", "action": {"do": "install", "id": t["id"], "label": "AI 연결하기"}})
    })
}

/// 로그인이 풀렸다는 답이 왔을 때 부른다: 곧 다시 찾고, 사용자에게 보일 말을 준다.
pub fn login_text(app: &A, e: &dyn Engine) -> String {
    poke(app);
    let hint = match e.kind() {
        "claude_code" => "설정 > AI 연결에서 Claude 로그인을 누르면 로그인 창이 열려요.",
        "codex" => "설정 > AI 연결에서 Codex 로그인을 누르면 로그인 창이 열려요.",
        "agy" => "설정 > AI 연결에서 Gemini 로그인을 누르면 로그인 창이 열려요.",
        _ => "",
    };
    format!("{} 의 {} 로그인이 풀렸어요. {hint}", pc!("PC"), e.label()).trim_end().into()
}

/// 닿지 못했을 때 사용자에게 보일 말. 구독 AI 는 인터넷 너머에, 로컬 AI 는 이 PC 에 있다.
pub fn down_text(e: &dyn Engine, out: &Outcome) -> String {
    if out.is_cut() {
        format!("인터넷이 끊겨 {} 에 연결하지 못했어요. 인터넷을 확인하고 다시 해 주세요.", e.label())
    } else if e.auth() == Auth::Local {
        format!("{} 에 연결하지 못했어요. 켜져 있는지 확인해 주세요.", e.label())
    } else {
        format!("{} 에 연결하지 못했어요. 인터넷 연결을 확인해 주세요.", e.label())
    }
}

/// 맡길 AI 를 찾지 못했을 때 사용자에게 보일 말.
pub fn missing_text() -> String {
    if super::all().iter().any(|e| e.available()) {
        "쓸 수 있는 AI 를 찾지 못했어요.".into()
    } else {
        "아직 연결된 AI 가 없어요. 설정 > AI 에서 하나를 설치하고 로그인한 뒤 다시 보내 주세요.".into()
    }
}

/// 곧 다시 찾는다. 한꺼번에 여러 번 찔려도 한 번만.
pub fn poke(app: &A) {
    look(app, Duration::from_secs(5));
}

/// 켤 때 한 번. 그 뒤로는 때가 되거나(hourly) 찔리면(poke) 찾는다.
pub fn start(app: &A) {
    look(app, Duration::ZERO);
}

/// 찾은 지 오래됐으면 다시 찾는다. 조각의 tick 이 부른다.
pub fn hourly(app: &A) {
    let minutes = int(&conf::get()["detect"]["every_min"]);
    let every = if minutes > 0 { Duration::from_secs(minutes as u64 * 60) } else { EVERY };
    if app.of::<Links>().looked.lock().is_none_or(|t| t.elapsed() >= every) {
        look(app, Duration::ZERO);
    }
}

/// 찾는 동안만 떠 있는 스레드에서 찾는다. 이미 찾으려는 것이 있으면 그것이 대신한다.
fn look(app: &A, after: Duration) {
    if app.of::<Links>().soon.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    App::thread("AI 찾기", move || {
        std::thread::sleep(after);
        let links = app.of::<Links>();
        links.soon.store(false, Ordering::Release);
        *links.looked.lock() = Some(Instant::now());
        if !after.is_zero() {
            find::forget();
        }
        crate::pieces::safely("engines", "AI 찾기", || {
            scan(&app);
        });
    });
}

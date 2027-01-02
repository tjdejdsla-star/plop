//! AI 더 붙이기(server/aimore.py): 이 PC 에 깔린 다른 AI 도구와, 주소로 부르는 모델 서버.
//! 도구는 모두 Agent Client Protocol 로 말해 acp.rs 하나로 돌린다. plop 이 깔지는 않고, 붙이기 전에 인사만 한 번 해 본다.
use super::find::{self, Look, Program};
use super::*;
use crate::conf;
use crate::prelude::{bad, Bad, Map, Res, Router, Rq};
use std::process::Command;

const GREET: Duration = Duration::from_secs(20);

/// 아는 도구 하나. acp 는 규약을 켜는 인자이고, None 이면 아직 규약을 모르는 도구다.
struct Kind {
    id: &'static str,
    name: &'static str,
    programs: &'static [&'static str],
    acp: Option<&'static [&'static str]>,
}

const fn kind(id: &'static str, name: &'static str, programs: &'static [&'static str], acp: Option<&'static [&'static str]>) -> Kind {
    Kind { id, name, programs, acp }
}

const KINDS: [Kind; 22] = [
    kind("gemini_cli", "Gemini CLI", &["gemini"], Some(&["--acp"])),
    kind("opencode", "OpenCode", &["opencode"], Some(&["acp"])),
    kind("copilot", "GitHub Copilot", &["copilot"], Some(&["--acp", "--stdio"])),
    kind("cursor", "Cursor", &["cursor-agent"], Some(&["acp"])),
    kind("goose", "goose", &["goose"], Some(&["acp"])),
    kind("qwen", "Qwen Code", &["qwen"], Some(&["--acp"])),
    kind("kimi", "Kimi", &["kimi"], Some(&["acp"])),
    kind("kiro", "Kiro", &["kiro-cli-chat"], Some(&["acp"])),
    kind("droid", "Droid", &["droid"], Some(&["exec", "--output-format", "acp"])),
    kind("kilocode", "Kilo Code", &["kilocode"], Some(&["acp"])),
    kind("qoder", "Qoder", &["qodercli"], Some(&["--acp"])),
    kind("iflow", "iFlow", &["iflow"], Some(&["--experimental-acp"])),
    kind("trae", "Trae", &["traecli"], Some(&["acp", "serve"])),
    kind("openclaw", "OpenClaw", &["openclaw"], Some(&["acp"])),
    kind("claude_acp", "Claude(ACP 어댑터)", &["claude-agent-acp", "claude-code-acp"], Some(&[])),
    kind("codex_acp", "Codex(ACP 어댑터)", &["codex-acp"], Some(&[])),
    kind("aider", "Aider", &["aider"], None),
    kind("cline", "Cline", &["cline"], None),
    kind("amp", "Amp", &["amp"], None),
    kind("crush", "Crush", &["crush"], None),
    kind("auggie", "Auggie", &["auggie"], None),
    kind("plandex", "Plandex", &["plandex"], None),
];

const ATTACHED: &str = "붙어 있어요. 맡을 일에 써요.";

fn program(name: &'static str, set: &str) -> Option<Program> {
    find::program(&Look { name, env: "", dirs: Vec::new, inside: Vec::new }, set)
}

impl Kind {
    fn of(id: &str) -> Option<&'static Kind> {
        KINDS.iter().find(|k| k.id == id)
    }

    fn find(&self) -> Option<Program> {
        self.programs.iter().find_map(|p| program(p, ""))
    }
}

// ---------------------------------------------------------------- 붙인 AI
/// 규약을 아는 도구 하나. 설정: {"type": "acp", "cmd": ["자리", "인자"…], "label"}
pub struct Acp {
    name: String,
    conf: Value,
}

impl Acp {
    pub fn new(name: &str, conf: Value) -> Acp {
        Acp { name: name.into(), conf }
    }

    fn words(&self) -> Vec<&str> {
        self.conf["cmd"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    }

    /// 적어 둔 자리에서 사라졌으면(판을 올리면 폴더가 바뀌기도 한다) 이름으로 다시 찾는다.
    fn program(&self) -> Option<Program> {
        let set = [st(&self.conf["bin"]), self.words().first().copied().unwrap_or("")].into_iter().find(|s| !s.is_empty())?;
        program("acp", set).or_else(|| Kind::of(&self.name)?.find())
    }

    fn command(&self, p: &Program) -> Command {
        let mut c = p.command();
        c.args(set::extra_args(&self.conf)).args(self.words().iter().skip(1)).envs(set::extra_env(&self.conf));
        c
    }
}

impl Engine for Acp {
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> &str {
        "acp"
    }
    fn label(&self) -> String {
        set::label_of(&self.conf, &self.name)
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
        set::models_of(&self.conf).unwrap_or_default()
    }

    fn run(&self, app: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        let Some(p) = self.program() else { return Outcome::failed(Fail::Down, format!("{} 에서 {} 를 찾지 못했어요.", pc!("이 PC"), self.label())) };
        let _ = std::fs::create_dir_all(&req.cwd);
        let model = [req.model.as_str(), st(&self.conf["model"])].into_iter().find(|m| !m.is_empty()).map(String::from);
        acp::run(acp::Way { who: self.label(), cmd: self.command(&p), model }, app, req, on, stop)
    }
}

// ---------------------------------------------------------------- 찾기
fn row(id: &str, name: &str, state: &str, say: &str) -> Value {
    json!({"id": id, "name": name, "state": state, "say": say})
}

/// 붙어 있는가: 설정에 있고 끄지 않았다.
fn attached(c: &Value) -> bool {
    ["acp", "openai"].contains(&st(&c["type"])) && !truthy(&c["off"])
}

/// 이 PC 에 깔린 것과, 주소로 붙인 서버.
fn list() -> Vec<Value> {
    let confs = set::confs();
    let one = |k: &Kind| {
        if confs.get(k.id).is_some_and(attached) {
            return Some(row(k.id, k.name, "attached", ATTACHED));
        }
        k.find()?;
        Some(match k.acp {
            Some(_) => row(k.id, k.name, "can", "설치돼 있어요. 연결하면 plop 이 일을 맡길 수 있어요."),
            None => row(k.id, k.name, "found", "설치되어 있어요. 아직 plop 이 직접 일을 맡기지는 못해요."),
        })
    };
    // 열쇠로 쓰는 Gemini 는 계정 목록에 있다
    let served = |(n, c): &(&String, &Value)| !set::built_in(n) && Kind::of(n).is_none() && attached(c) && !super::accounts::by_key(c);
    let servers = confs.iter().filter(served).map(|(n, c)| row(n, &set::name_of(n, c), "attached", ATTACHED));
    KINDS.iter().filter_map(one).chain(servers).collect()
}

fn listing() -> Value {
    json!({"at": now() as i64, "items": list()})
}

// ---------------------------------------------------------------- 붙이고 떼기
/// 맡을 일의 맨 뒤에 더하거나(뺄 때는 모든 역할에서) 뺀 역할들. 맡을 AI 가 하나도 남지 않는 역할이 생기면 뺄 수 없다.
fn roles_with(name: &str, add: bool) -> Result<Value, Bad> {
    let mut roles = conf::get()["roles"].clone();
    for (_, refs) in roles.as_object_mut().into_iter().flatten().filter(|(r, _)| !add || *r == "work") {
        let mut rows: Vec<Value> = refs.as_array().into_iter().flatten().filter(|r| r["engine"] != name).cloned().collect();
        rows.extend(add.then(|| json!({"engine": name, "model": ""})));
        if rows.is_empty() && refs.as_array().is_some_and(|r| !r.is_empty()) {
            return bad(400, "이 AI 만 맡는 일이 있어요. 다른 AI 를 먼저 추가해 주세요.");
        }
        *refs = json!(rows);
    }
    Ok(roles)
}

fn keep(app: &A, name: &str, roles: Value, change: impl FnOnce(&mut Value)) -> Result<(), Bad> {
    let mut engines = conf::get()["engines"].clone();
    if !engines[name].is_object() {
        engines[name] = json!({});
    }
    change(&mut engines[name]);
    conf::save(json!({"engines": engines, "roles": roles})).map_err(|e| Bad::new(400, e))?;
    app.store.changed();
    Ok(())
}

fn tool(app: &A, k: &Kind) -> Result<Value, Bad> {
    let Some(args) = k.acp else { return bad(400, "연결할 수 없는 AI예요.") };
    find::forget();
    let Some(p) = k.find() else { return bad(400, pc!("이 PC 에 설치되어 있지 않아요.")) };
    let mut cmd = p.command();
    cmd.args(args).current_dir(conf::home());
    if let Err(why) = acp::greet(cmd, GREET) {
        return bad(400, format!("{} 테스트에서 {}. 그 AI에 먼저 로그인했는지 확인해 주세요.", k.name, head(why.trim_end_matches('.'), 120)));
    }
    let words: Vec<String> = [p.place.to_string_lossy().into_owned()].into_iter().chain(args.iter().map(|a| a.to_string())).collect();
    keep(app, k.id, roles_with(k.id, true)?, |e| *e = json!({"type": "acp", "cmd": words, "label": k.name, "added": today()}))?;
    Ok(row(k.id, k.name, "attached", ATTACHED))
}

/// 보낼 열쇠가 새지 않게: 바깥은 https 만, http 는 이 PC 와 집 안의 주소만(집 안이면 열쇠 없이).
pub fn fits(base: &str, keyed: bool) -> bool {
    let Ok(u) = url::Url::parse(base) else { return false };
    let here = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let near = match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_private(),
        Some(url::Host::Domain(d)) => d.ends_with(".local"),
        _ => false,
    };
    u.username().is_empty() && u.password().is_none() && (u.scheme() == "https" || u.scheme() == "http" && (here || near && !keyed))
}

/// OpenAI 와 같은 말을 쓰는 서버: {base_url, name?, key?(키 보관소의 이름), model?}
fn server(app: &A, d: &Value) -> Result<Value, Bad> {
    let (base, key) = (st(&d["base_url"]).trim().trim_end_matches('/'), st(&d["key"]).trim());
    if !fits(base, !key.is_empty()) {
        return bad(400, pc!("base_url 은 https:// 주소(또는 이 PC 안의 http://127.0.0.1)여야 해요."));
    }
    if !key.is_empty() && crate::keybox::value(key).is_none() {
        return bad(400, "키 보관소에 그 이름의 키가 없어요.");
    }
    let host = url::Url::parse(base).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    let label = Some(head(&one_line(st(&d["name"])), 30)).filter(|n| !n.is_empty()).unwrap_or(host);
    let mut c = json!({"type": "openai", "base_url": base, "label": label, "added": today()});
    for (k, v) in [("key", key), ("model", st(&d["model"]).trim())].into_iter().filter(|(_, v)| !v.is_empty()) {
        c[k] = json!(v);
    }
    if !local::Local::new("new", c.clone()).answers() {
        return bad(400, "그 주소에서 모델 목록을 받지 못했어요. 주소와 키를 확인해 주세요.");
    }
    let taken = set::confs();
    let same = taken.iter().find(|(n, had)| !set::built_in(n) && st(&had["base_url"]).trim_end_matches('/') == base).map(|(n, _)| n.clone());
    let name = same.or_else(|| (1..).map(|i| format!("server-{i}")).find(|n| !taken.contains_key(n))).unwrap_or_default();
    keep(app, &name, roles_with(&name, true)?, |e| *e = c)?;
    Ok(row(&name, &label, "attached", ATTACHED))
}

fn attach(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let item = match Kind::of(st(&d["id"])) {
        Some(k) => tool(app, k)?,
        None if d["base_url"].is_string() => server(app, &d)?,
        None => return bad(400, "연결할 수 없는 AI예요."),
    };
    let say = format!("{} 를 연결했어요. AI 순서의 맨 뒤에 추가했어요.", st(&item["name"]));
    Ok(json!({"ok": true, "item": item, "say": say}).into())
}

fn detach(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let id = st(&d["id"]);
    let ours: Map<String, Value> = set::confs().into_iter().filter(|(n, c)| !set::built_in(n) && attached(c)).collect();
    if !ours.contains_key(id) {
        return bad(404, "붙어 있지 않아요.");
    }
    keep(app, id, roles_with(id, false)?, |e| e["off"] = json!(true))?;
    Ok(json!({"ok": true, "id": id}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/engines/more", |_, _| Ok(listing().into()));
    r.post("/engines/more/scan", |_, _| {
        find::forget();
        Ok(listing().into())
    });
    r.post("/engines/attach", attach);
    r.post("/engines/detach", detach);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::tests::{fake, model_server};
    use crate::testing::Plop;

    #[test]
    fn a_key_is_never_sent_in_the_open() {
        for (base, keyed, ok) in [
            ("https://api.example/v1", true, true),
            ("http://127.0.0.1:1234/v1", true, true),
            ("http://192.168.0.7:11434/v1", false, true),
            ("http://192.168.0.7:11434/v1", true, false),
            ("http://api.example/v1", false, false),
            ("https://name:pw@api.example/v1", false, false),
            ("file:///etc", false, false),
            ("", false, false),
        ] {
            assert_eq!(fits(base, keyed), ok, "{base} {keyed}");
        }
    }

    #[test]
    fn a_server_by_address_joins_the_work_and_leaves_it() {
        let p = Plop::new();
        crate::temp::data("more");
        let (base, _) = model_server(vec![]);
        let out = p.call("POST", "/engines/attach", json!({"base_url": base, "name": "집 서버"})).unwrap();
        assert_eq!((st(&out["item"]["id"]), st(&out["item"]["name"]), st(&out["item"]["state"])), ("server-1", "집 서버", "attached"));
        let work = || conf::get()["roles"]["work"].as_array().unwrap().iter().any(|r| r["engine"] == "server-1");
        assert!(work() && list().iter().any(|i| i["id"] == "server-1"));
        // 같은 주소를 다시 붙이면 늘지 않고 바뀐다
        assert_eq!(p.call("POST", "/engines/attach", json!({"base_url": base, "name": "새 이름"})).unwrap()["item"]["id"], "server-1");
        p.call("POST", "/engines/detach", json!({"id": "server-1"})).unwrap();
        assert!(!work() && set::get("server-1").is_none());
        assert_eq!(p.call("POST", "/engines/detach", json!({"id": "server-1"})), Err(404));
        for bad in [json!({"id": "none"}), json!({"id": "aider"}), json!({"base_url": "http://api.example"}), json!({"base_url": base, "key": "none"})] {
            assert_eq!(p.call("POST", "/engines/attach", bad.clone()), Err(400), "{bad}");
        }
    }

    #[test]
    fn the_only_ai_of_a_role_can_not_be_taken_away() {
        let p = Plop::new();
        crate::temp::data("more");
        let only = json!([{"engine": "mine", "model": ""}]);
        conf::save(json!({"engines": {"mine": {"type": "acp", "cmd": ["x"]}}, "roles": {"plan": only, "talk": only, "work": only}})).unwrap();
        assert_eq!(p.call("POST", "/engines/detach", json!({"id": "mine"})), Err(400));
    }

    #[test]
    fn a_tool_that_knows_the_protocol_answers_and_asks_before_it_writes() {
        let app = own_app();
        let fake = fake("fake_agy.py");
        let e = Acp::new("opencode", json!({"type": "acp", "cmd": [fake, "acp"], "label": "OpenCode"}));
        assert!(acp::greet(e.command(&e.program().unwrap()), GREET).is_ok());
        let req = Req { tools: Tools::Read, cwd: test_room("acp"), limit: Duration::from_secs(20), ..Req::new(Role::Talk, "안녕") };
        let out = e.run(&app, &req, &mut |_| {}, &Stop::default());
        assert!(out.ok() && out.text.contains("쓰기를 거절당함") && out.session.is_some(), "{out:?}");
    }
}

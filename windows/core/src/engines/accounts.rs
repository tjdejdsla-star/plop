//! 같은 AI 의 계정 여럿(server/aiaccounts.py). 계정마다 로그인 자료 폴더를 따로 두어 서로 섞이지 않는다.
//! 로그인은 그 회사 창에서 사용자가 한다. plop 은 상태만 묻는다.
use super::link::{self, Maker, MAKERS};
use super::set;
use crate::os::proc;
use crate::prelude::*;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 상태 명령의 답을 다시 쓰는 시간.
const KEEP: Duration = Duration::from_secs(45);

#[derive(Default)]
struct Seen {
    state: Mutex<HashMap<String, (Instant, &'static str)>>,
    /// 로그인 창이 열려 있는 계정
    open: Mutex<HashSet<String>>,
}

struct Account {
    name: String,
    maker: &'static Maker,
    conf: Value,
}

fn accounts() -> Vec<Account> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,40}$").unwrap());
    let of = |name: String, conf: Value| {
        let maker = MAKERS.iter().find(|m| st(&conf["type"]) == m.kind).and_then(|m| link::maker(m.id))?;
        let ours = NAME.is_match(&name) && !truthy(&conf["off"]) && !truthy(&conf["use_api_key"]);
        (ours && (name == maker.id || truthy(&conf["profile"]))).then_some(Account { name, maker, conf })
    };
    set::confs().into_iter().filter_map(|(n, c)| of(n, c)).collect()
}

fn find(name: &str) -> Result<Account, Bad> {
    accounts().into_iter().find(|a| a.name == name).ok_or_else(|| Bad::new(404, "그런 계정이 없어요."))
}

impl Account {
    fn label(&self) -> String {
        set::label_of(&self.conf, if self.name == self.maker.id { self.maker.name } else { &self.name })
    }

    fn state(&self) -> &'static str {
        let Some(p) = self.maker.program() else { return "unknown" };
        let answer = proc::output(&mut self.maker.command(&p, self.maker.status, &self.conf), None, Duration::from_secs(8)).ok();
        match answer.and_then(|o| (self.maker.signed)(&o)) {
            Some(true) => "ready",
            Some(false) => "login",
            None => "unknown",
        }
    }
}

/// 계정마다의 로그인 상태. 상태 명령이 몇 초 걸려 한꺼번에 묻는다.
fn states(app: &A, all: &[Account], fresh: bool) -> HashMap<String, &'static str> {
    let seen = app.of::<Seen>();
    if fresh {
        seen.state.lock().clear();
    }
    let known: HashMap<String, &'static str> = seen.state.lock().iter().filter(|(_, (at, _))| at.elapsed() < KEEP).map(|(n, (_, s))| (n.clone(), *s)).collect();
    let asked: Vec<(String, &'static str)> = std::thread::scope(|s| {
        let asks: Vec<_> = all.iter().filter(|a| !known.contains_key(&a.name)).map(|a| s.spawn(|| (a.name.clone(), a.state()))).collect();
        asks.into_iter().filter_map(|t| t.join().ok()).collect()
    });
    seen.state.lock().extend(asked.iter().map(|(n, s)| (n.clone(), (Instant::now(), *s))));
    known.into_iter().chain(asked).collect()
}

fn list(app: &A, rq: &Rq) -> Res {
    let want = rq.q("provider").unwrap_or("claude");
    if want != "all" && link::maker(want).is_none() {
        return bad(400, "지원하는 AI를 골라 주세요.");
    }
    let all: Vec<Account> = accounts().into_iter().filter(|a| want == "all" || a.maker.id == want).collect();
    let state = states(app, &all, rq.q_on("fresh"));
    let c = conf::get();
    let order: Vec<&str> =
        c["roles"].as_object().into_iter().flatten().flat_map(|(_, r)| r.as_array().into_iter().flatten()).map(|r| st(&r["engine"])).collect();
    let first = |id: &str| order.iter().find(|n| all.iter().any(|a| a.name == **n && a.maker.id == id));
    let items: Vec<Value> = all
        .iter()
        .map(|a| {
            json!({
                "name": a.name, "provider": a.maker.id, "label": a.label(), "main": a.name == a.maker.id || !truthy(&a.conf["profile"]),
                "state": state.get(&a.name), "auth": "login", "preferred": first(a.maker.id).is_some_and(|n| *n == a.name),
                "enabled": order.contains(&a.name.as_str()),
            })
        })
        .collect();
    let say = if want == "claude" && items.len() > 1 { "한도를 다 쓰면 다음 계정으로 넘겨요." } else { "" };
    Ok(json!({"items": items, "say": say}).into())
}

fn create(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(m) = link::maker(d["provider"].as_str().unwrap_or("claude")) else { return bad(400, "지원하는 AI를 골라 주세요.") };
    if !d["api_key"].is_null() || !matches!(d["auth"].as_str(), None | Some("login")) {
        return bad(400, pc!("키로 쓰는 계정은 이 PC 에서 아직 받지 않아요. 로그인으로 더해 주세요."));
    }
    let taken = set::confs();
    let n = (2..).find(|n| !taken.contains_key(&format!("{}-{n}", m.id))).unwrap_or(2);
    let name = format!("{}-{n}", m.id);
    let label = match head(&one_line(st(&d["label"])), 20) {
        l if l.is_empty() => format!("{} {n}", m.name),
        l => l,
    };
    if accounts().iter().any(|a| a.maker.id == m.id && a.label() == label) {
        return bad(400, "같은 이름의 계정이 있어요. 다른 이름을 적어 주세요.");
    }
    conf::patch("engines", json!({&name: {"type": m.kind, "profile": name, "label": label, "account_pending": true}})).map_err(|e| Bad::new(400, e))?;
    app.store.changed();
    let say = match open_login(app, &find(&name)?) {
        Ok(say) | Err(say) => say,
    };
    Ok(json!({"ok": true, "name": name, "label": label, "say": say}).into())
}

fn login(app: &A, rq: &Rq) -> Res {
    let a = find(rq.s(0))?;
    let say = open_login(app, &a).map_err(|e| Bad::new(400, e))?;
    Ok(json!({"ok": true, "name": a.name, "say": say}).into())
}

/// 로그인 창을 연다. 창이 닫히거나 15분이 지나면 상태를 다시 본다.
fn open_login(app: &A, a: &Account) -> Result<String, String> {
    let p = a.maker.program().ok_or_else(|| format!("설정에서 {} 설치를 먼저 마쳐 주세요.", a.maker.name))?;
    let seen = app.of::<Seen>();
    if !seen.open.lock().insert(a.name.clone()) {
        return Err(pc!("PC에서 열린 로그인 창을 확인해 주세요.").into());
    }
    let mut cmd = a.maker.command(&p, a.maker.login, &a.conf);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut window) = proc::spawn(&mut cmd) else {
        seen.open.lock().remove(&a.name);
        return Err(pc!("PC에서 로그인 창을 열지 못했어요. 설치 상태를 확인해 주세요.").into());
    };
    seen.state.lock().remove(&a.name);
    let name = a.name.clone();
    App::thread("계정 로그인", move || {
        window.wait(Duration::from_secs(15 * 60));
        seen.open.lock().remove(&name);
        seen.state.lock().remove(&name);
    });
    Ok(pc!("PC에서 로그인한 뒤 새로고침을 눌러 주세요.").into())
}

/// 이 AI 의 일을 이 계정으로 맡긴다: 역할에 적힌 같은 AI 의 다른 계정을 이 계정으로 바꾼다.
fn select(app: &A, rq: &Rq) -> Res {
    let a = find(rq.s(0))?;
    if a.state() != "ready" {
        return bad(400, pc!("아직 연결을 확인하지 못했어요. PC에서 로그인한 뒤 다시 눌러 주세요."));
    }
    let family: Vec<String> = accounts().into_iter().filter(|x| x.maker.id == a.maker.id).map(|x| x.name).collect();
    let c = conf::get();
    let mut roles = c["roles"].clone();
    for (_, refs) in roles.as_object_mut().into_iter().flatten() {
        let mut had = HashSet::new();
        let rows = refs.as_array().into_iter().flatten().filter_map(|r| {
            if !family.iter().any(|f| r["engine"] == **f) {
                return Some(r.clone());
            }
            had.insert(r["model"].to_string()).then(|| json!({"engine": a.name, "model": r["model"]}))
        });
        *refs = rows.collect();
    }
    if !roles.as_object().into_iter().flatten().any(|(_, r)| r.as_array().into_iter().flatten().any(|x| x["engine"] == a.name)) {
        return bad(400, "쓸 AI에서 이 서비스를 먼저 켜 주세요.");
    }
    let mut engines = c["engines"].clone();
    if let Some(mine) = engines.get_mut(&a.name).and_then(Value::as_object_mut) {
        mine.shift_remove("account_pending");
    }
    keep(app, roles, engines)?;
    Ok(json!({"ok": true, "name": a.name, "say": "다음 일부터 이 계정으로 맡겨요."}).into())
}

/// 목록에서 뺀다. 로그인 자료는 지우지 않는다(다시 넣을 때 쓴다).
fn remove(app: &A, rq: &Rq) -> Res {
    let a = find(rq.s(0))?;
    if a.name == a.maker.id {
        return bad(404, "그런 계정이 없어요.");
    }
    let c = conf::get();
    let mut roles = c["roles"].clone();
    for (_, refs) in roles.as_object_mut().into_iter().flatten() {
        let rows: Vec<Value> = refs.as_array().into_iter().flatten().filter(|r| r["engine"] != a.name).cloned().collect();
        if rows.is_empty() {
            return bad(400, "이 역할을 맡을 다른 계정으로 먼저 전환해 주세요.");
        }
        *refs = json!(rows);
    }
    let mut engines = c["engines"].clone();
    engines[&a.name]["off"] = json!(true);
    keep(app, roles, engines)?;
    Ok(json!({"ok": true, "name": a.name, "say": pc!("목록에서 뺐어요. PC의 로그인 자료는 남아 있어요.")}).into())
}

fn keep(app: &A, roles: Value, engines: Value) -> Result<(), Bad> {
    conf::save(json!({"roles": roles, "engines": engines})).map_err(|e| Bad::new(400, e))?;
    super::warm::close(app); // 앞 계정으로 켜 둔 것
    app.store.changed();
    Ok(())
}

pub fn routes(r: &mut Router) {
    r.get("/engines/accounts", list);
    r.post("/engines/accounts", create);
    r.post("/engines/accounts/{s}/select", select);
    r.post("/engines/accounts/{s}/login", login);
    r.post("/engines/accounts/{s}/remove", remove);
}

//! 설정에 있는 AI 를 만들고, 역할마다 부를 차례를 정한다(server/engines/__init__.py).
use super::agy::Agy;
use super::claude::Claude;
use super::codex::Codex;
use super::local::Local;
use super::more::Acp;
use super::{cool, link, Role, E};
use crate::app::A;
use crate::conf;
use crate::util::*;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// 설정에 적지 않아도 있는 AI. 같은 이름을 적으면 그 값으로 바뀌고, 새 이름을 적으면 늘어난다.
const BUILTIN: [(&str, &str); 4] = [("claude", "claude_code"), ("gemini", "agy"), ("codex", "codex"), ("local", "openai")];

/// 이름 → 설정.
pub fn confs() -> Map<String, Value> {
    let mut out: Map<String, Value> = BUILTIN.iter().map(|(n, kind)| (n.to_string(), json!({"type": kind}))).collect();
    for (name, c) in conf::get()["engines"].as_object().into_iter().flatten().filter(|(_, c)| c.is_object()) {
        let mine = out.entry(name.clone()).or_insert_with(|| json!({}));
        for (k, v) in c.as_object().into_iter().flatten() {
            mine[k] = v.clone();
        }
    }
    out
}

/// 한 AI 의 설정. 없으면 Null.
pub fn conf_of(name: &str) -> Value {
    confs().remove(name).unwrap_or_default()
}

/// 계정을 따로 두는 AI 의 자료 폴더. 없으면 그 AI 가 늘 쓰던 자리를 쓴다.
pub fn profile_dir(c: &Value) -> Option<PathBuf> {
    let name = st(&c["profile"]).trim();
    if name.is_empty() || !name.chars().all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '-') {
        return None;
    }
    let dir = conf::data().join("secrets").join("profiles").join(name);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// 설정에 적은 환경 변수(회사의 중계 서버 주소 등). 글과 숫자만.
pub fn extra_env(c: &Value) -> Vec<(String, String)> {
    let word = |v: &Value| v.as_str().map(String::from).or_else(|| v.is_number().then(|| v.to_string()));
    c["env"].as_object().into_iter().flatten().filter(|(k, _)| !k.is_empty()).filter_map(|(k, v)| Some((k.clone(), word(v)?))).collect()
}

/// 사용자가 더해 둔 실행 인자. 프로그램 이름 바로 뒤에 붙인다.
pub fn extra_args(c: &Value) -> Vec<String> {
    c["args_extra"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect()
}

/// 구독 대신 쓸 열쇠와 주소. 값은 프로그램을 켤 때 환경 변수로만 건넨다.
pub struct Via {
    pub key: String,
    pub base: Option<String>,
}

pub fn via(c: &Value) -> Option<Via> {
    let key = crate::keybox::value(st(&c["via"]["key"]))?;
    Some(Via { key, base: c["via"]["base_url"].as_str().filter(|b| !b.is_empty()).map(String::from) })
}

fn make(name: &str, c: Value) -> Option<E> {
    if truthy(&c["off"]) {
        return None;
    }
    match st(&c["type"]) {
        "claude_code" => Some(Arc::new(Claude::new(name, c))),
        "codex" => Some(Arc::new(Codex::new(name, c))),
        "agy" => Some(Arc::new(Agy::new(name, c))),
        "openai" => Some(Arc::new(Local::new(name, c))),
        "acp" => Some(Arc::new(Acp::new(name, c))),
        _ => None,
    }
}

/// 설정에 있는 AI 모두(깔리지 않은 것도).
pub fn all() -> Vec<E> {
    confs().into_iter().filter_map(|(n, c)| make(&n, c)).collect()
}

pub fn get(name: &str) -> Option<E> {
    confs().remove(name).and_then(|c| make(name, c))
}

/// plop 이 늘 아는 AI 인가.
pub fn built_in(name: &str) -> bool {
    BUILTIN.iter().any(|(n, _)| *n == name)
}

/// 화면에 보일 이름. 꺼 둔 AI 도 켰을 때의 이름으로.
pub fn name_of(name: &str, c: &Value) -> String {
    let mut c = c.clone();
    if let Some(c) = c.as_object_mut() {
        c.shift_remove("off");
    }
    make(name, c).map_or_else(|| name.into(), |e| e.label())
}

/// 설정에 적은 이름, 없으면 처음 이름.
pub fn label_of(c: &Value, default: &str) -> String {
    match st(&c["label"]) {
        "" => default.into(),
        l => l.into(),
    }
}

/// 설정에 적은 모델 목록.
pub fn models_of(c: &Value) -> Option<Vec<String>> {
    let list: Vec<String> = c["models"].as_array()?.iter().filter_map(|m| m.as_str().map(String::from)).collect();
    (!list.is_empty()).then_some(list)
}

/// 역할에 쓸 (AI, 모델) 차례. want("codex" 또는 "claude:opus")가 있으면 그것을 맨 앞에 둔다. 지금 쓸 수 없거나 쉬는 것은 뺀다.
pub fn chain(app: &A, role: Role, want: Option<&str>) -> Vec<(E, String)> {
    let mut out: Vec<(E, String)> = vec![];
    for (name, model) in listed(role, want) {
        let Some(e) = get(&name).filter(|e| e.available() && cool::resting(app, &name).is_none()) else { continue };
        let Some(model) = awake(app, &e, &model) else { continue };
        if !out.iter().any(|(o, m)| o.name() == name && *m == model) {
            out.push((e, model));
        }
    }
    // 로그인이 풀린 것으로 보인 AI 는 뒤로 보낸다. 상태 명령이 틀렸을 수 있어 빼지는 않는다
    out.sort_by_key(|(e, _)| link::signed_out(app, e.name()));
    out
}

/// 설정에 적힌 차례. want 에 모델이 없으면 그 AI 에 적어 둔 모델을 쓴다.
pub fn listed(role: Role, want: Option<&str>) -> Vec<(String, String)> {
    let c = conf::get();
    let refs: Vec<(String, String)> =
        c["roles"][role.name()].as_array().into_iter().flatten().map(|r| (st(&r["engine"]).to_string(), st(&r["model"]).to_string())).collect();
    let Some(want) = want.filter(|w| !w.is_empty()) else { return refs };
    let (name, model) = want.split_once(':').unwrap_or((want, ""));
    let (own, rest): (Vec<_>, Vec<_>) = refs.into_iter().partition(|(e, _)| e == name);
    let first = if model.is_empty() && !own.is_empty() { own } else { vec![(name.to_string(), model.to_string())] };
    first.into_iter().chain(rest).collect()
}

/// 그 모델이 한도로 쉬는 중이면 같은 AI 의 다른 모델. 모두 쉬면 None.
fn awake(app: &A, e: &E, model: &str) -> Option<String> {
    let rest = cool::resting_models(app, e.name());
    let tired = |m: &str| rest.iter().any(|(r, _)| m.contains(r.as_str()));
    if rest.is_empty() || !model.is_empty() && !tired(model) {
        return Some(model.into());
    }
    e.models().into_iter().find(|m| !tired(m))
}

/// 화면의 state.engines: AI 마다 지금 쓸 수 있는지, 쉬는 중이면 언제 풀리는지.
pub fn overview(app: &A) -> Vec<Value> {
    let roles = conf::get()["roles"].clone();
    let used = |name: &str| -> Vec<&String> {
        let has = |list: &Value| list.as_array().into_iter().flatten().any(|r| r["engine"] == name);
        roles.as_object().into_iter().flatten().filter(|(_, l)| has(l)).map(|(r, _)| r).collect()
    };
    let when = |at: f64| fmt("%Y-%m-%dT%H:%M", at);
    all()
        .iter()
        .map(|e| {
            let mut d = json!({"name": e.name(), "type": e.kind(), "label": e.label(), "auth": e.auth().name(), "ok": e.available(), "where": e.place(), "roles": used(e.name())});
            if let Some(until) = cool::resting(app, e.name()) {
                d["cool"] = json!(when(until));
            }
            let models: Map<String, Value> = cool::resting_models(app, e.name()).into_iter().map(|(m, at)| (m, json!(when(at)))).collect();
            if !models.is_empty() {
                d["models_cool"] = Value::Object(models);
            }
            d
        })
        .collect()
}

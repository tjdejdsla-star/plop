//! 설정. 자료 폴더의 config.json 하나에서 읽는다(PLOP_CONFIG 로 자리를 바꿀 수 있음).
//!
//! - 파일이 없으면 기본값으로 돈다. 파일을 고치면 다시 켜지 않아도 몇 초 안에 반영된다(work_dir 만은 다시 켜야).
//! - 파일이 깨져 있으면 마지막으로 읽힌 설정을 그대로 쓰고 error() 에 까닭을 남긴다.
//! - 열쇠(API 키)는 여기에 적지 않는다. 키 보관소(vault)의 이름만 적는다.
use crate::util::*;
use parking_lot::RwLock;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Instant, SystemTime};

pub const ROLES: [&str; 3] = ["plan", "talk", "work"];

struct Kept {
    value: Arc<Value>,
    stamp: Option<SystemTime>,
    looked: Instant,
    error: Option<String>,
    /// 처음부터 깨져 있었나(그렇다면 자동 허용을 끈다)
    broken: bool,
}

static KEPT: LazyLock<RwLock<Option<Kept>>> = LazyLock::new(|| RwLock::new(None));
static DATA: LazyLock<RwLock<PathBuf>> = LazyLock::new(|| RwLock::new(default_data()));

fn default_data() -> PathBuf {
    if let Some(p) = std::env::var_os("PLOP_DATA") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    base.join("plop").join("data")
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// 자료 폴더.
pub fn data() -> PathBuf {
    DATA.read().clone()
}

/// 자료 폴더는 프로그램에 하나뿐이다. 바꿔 쓰는 시험은 이것을 쥐고 차례로 돈다.
#[cfg(test)]
pub static ONE_BY_ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// 시험에서만: 자료 폴더를 바꾼다.
pub fn use_data(p: &Path) {
    *DATA.write() = p.to_path_buf();
    *KEPT.write() = None;
}

fn path() -> PathBuf {
    std::env::var_os("PLOP_CONFIG").map(PathBuf::from).unwrap_or_else(|| data().join("config.json"))
}

/// 기본값. 이름과 뜻은 Mac 판(docs/설정.md)과 같다.
fn defaults() -> Value {
    json!({
        "owner": {"name": "사용자", "about": ""},
        "work_dir": std::env::var("PLOP_WORK_DIR").unwrap_or_else(|_| home().join("plop").to_string_lossy().into_owned()),
        "workshop": "작업실",
        "drafts": "",
        "trash": "_정리대기",
        "guide_file": "CLAUDE.md",
        "cats": [],
        "default_cat": "작업실",
        "blocked_dirs": [],
        "deny_commands": [r"\brm\b", r"\brmdir\b", r"\bdel\b", r"\bRemove-Item\b", r"\bformat\b"],
        "engines": {},
        "roles": {
            "plan": [{"engine": "claude", "model": "sonnet"}],
            "talk": [{"engine": "claude", "model": "sonnet"}],
            "work": [{"engine": "claude", "model": ""}],
        },
        "route": {"mode": "best", "save": "balance", "learn": true, "missions": "big", "council": "big"},
        "parallel": 10,
        "parallel_save_at": 85,
        "ram_gate": true,
        "ram_need_gb": 0,
        "ram_check_sec": 10,
        "ram_max_wait_min": 30,
        "context_slim": true,
        "ext_box": true,
        "baton": true,
        "baton_split": true,
        "baton_split_after": 3,
        "permissions": {},
        "ask_wait_min": 60,
        "status_file": "플롭-현황.md",
        "feedback_file": "플롭-피드백.md",
        "feedback_mode": "note",
        "talk_front": true,
        "talk_parallel": 3,
        "self_restart": false,
        "live_services": [],
        "services": [],
        "live_words": [],
        "tidy_dir": "",
        "timeouts": {"plan": 90, "talk": 180, "work": 10800},
        "agents": {},
        "agents_local_open": true,
        "channels": {},
        "controls": [],
    })
}

/// 이 칸들은 안쪽까지 합치지 않고 통째로 바꾼다.
const WHOLE: [&str; 4] = ["engines", "channels", "agents", "permissions"];

fn merge(base: &mut Value, over: &Map<String, Value>) {
    for (k, v) in over {
        match (v.as_object(), base.get_mut(k)) {
            (Some(o), Some(b)) if b.is_object() && !WHOLE.contains(&k.as_str()) => merge(b, o),
            _ => base[k] = v.clone(),
        }
    }
}

/// "claude:sonnet" 또는 {"engine", "model"} → {"engine", "model"}
fn role_ref(x: &Value) -> Result<Value, String> {
    if let Some(s) = x.as_str() {
        let (name, model) = s.split_once(':').unwrap_or((s, ""));
        return Ok(json!({"engine": name.trim(), "model": model.trim()}));
    }
    match x["engine"].as_str() {
        Some(e) => Ok(json!({"engine": e, "model": st(&x["model"])})),
        None => Err("roles 의 항목은 \"엔진이름\" 또는 \"엔진이름:모델\" 이어야 해요".into()),
    }
}

fn check(cfg: &mut Value) -> Result<(), String> {
    if !cfg["roles"].is_object() {
        return Err("roles 는 { } 여야 해요".into());
    }
    let base = defaults();
    for r in ROLES {
        let list = match &cfg["roles"][r] {
            Value::Array(a) => a.clone(),
            Value::Null => vec![],
            v => vec![v.clone()],
        };
        let list = list.iter().map(role_ref).collect::<Result<Vec<_>, _>>()?;
        cfg["roles"][r] = if list.is_empty() { base["roles"][r].clone() } else { json!(list) };
    }
    for k in ["engines", "channels", "agents", "permissions", "route"] {
        if !cfg[k].is_object() {
            return Err(format!("{k} 는 {{ }} 여야 해요"));
        }
    }
    for k in ["cats", "controls", "blocked_dirs", "deny_commands"] {
        if !cfg[k].is_array() {
            return Err(format!("{k} 는 [ ] 여야 해요"));
        }
    }
    Ok(())
}

fn build(user: &Map<String, Value>) -> Result<Value, String> {
    let mut cfg = defaults();
    merge(&mut cfg, user);
    check(&mut cfg)?;
    Ok(cfg)
}

fn read_user() -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(path()) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(e.to_string()),
    };
    match serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())? {
        Value::Object(m) => Ok(m),
        _ => Err("맨 바깥이 { } 가 아니에요".into()),
    }
}

/// 지금 설정. 고치지 말고 읽기만 한다.
pub fn get() -> Arc<Value> {
    if let Some(k) = KEPT.read().as_ref() {
        if k.looked.elapsed().as_secs() < 2 {
            return k.value.clone();
        }
    }
    let mut g = KEPT.write();
    let stamp = std::fs::metadata(path()).and_then(|m| m.modified()).ok();
    if let Some(k) = g.as_mut() {
        k.looked = Instant::now();
        if k.stamp == stamp {
            return k.value.clone();
        }
    }
    let was = g.take();
    let next = match read_user().and_then(|u| build(&u)) {
        Ok(v) => Kept { value: Arc::new(v), stamp, looked: Instant::now(), error: None, broken: false },
        Err(e) => {
            let error = Some(format!("설정 파일을 읽지 못했어요: {}", head(&e, 200)));
            let broken = was.as_ref().is_none_or(|k| k.broken);
            let value = was.map(|k| k.value).unwrap_or_else(|| Arc::new(build(&Map::new()).unwrap()));
            Kept { value, stamp, looked: Instant::now(), error, broken }
        }
    };
    let v = next.value.clone();
    *g = Some(next);
    v
}

pub fn error() -> Option<String> {
    get();
    KEPT.read().as_ref().and_then(|k| k.error.clone())
}

/// 설정 파일이 처음부터 깨져 있었나.
pub fn broken() -> bool {
    get();
    KEPT.read().as_ref().is_some_and(|k| k.broken)
}

/// 설정 파일의 일부 항목만 바꿔 쓴다. 값이 틀리면 까닭을 돌려주고 쓰지 않는다.
pub fn save(patch: Value) -> Result<(), String> {
    let mut user = read_user().unwrap_or_default();
    for (k, v) in patch.as_object().into_iter().flatten() {
        if v.is_null() {
            user.shift_remove(k);
        } else {
            user.insert(k.clone(), v.clone());
        }
    }
    build(&user)?;
    let text = serde_json::to_string_pretty(&user).map_err(|e| e.to_string())?;
    write_file(&path(), text.as_bytes()).map_err(|e| format!("설정을 적지 못했어요: {e}"))?;
    *KEPT.write() = None;
    Ok(())
}

/// 사용자가 이 칸을 적어 두었나(기본값이 아니라).
pub fn written(key: &str) -> bool {
    read_user().is_ok_and(|u| u.contains_key(key))
}

/// 한 칸 안쪽만 고친다: patch("notify", json!({"push": true}))
pub fn patch(key: &str, part: Value) -> Result<(), String> {
    let mut whole = read_user().unwrap_or_default().get(key).cloned().unwrap_or(json!({}));
    if !whole.is_object() {
        whole = json!({});
    }
    for (k, v) in part.as_object().into_iter().flatten() {
        whole[k] = v.clone();
    }
    save(json!({ key: whole }))
}

// ---- 자주 쓰는 값
/// 설정에 적힌 자리. "~" 는 사용자 폴더다.
pub fn expand(s: &str) -> PathBuf {
    match s.strip_prefix('~') {
        Some(rest) => home().join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(s),
    }
}

pub fn work_dir() -> PathBuf {
    static DIR: LazyLock<PathBuf> = LazyLock::new(|| expand(st(&get()["work_dir"])));
    if cfg!(test) {
        return expand(st(&get()["work_dir"]));
    }
    DIR.clone()
}

/// plop 이 마음대로 써도 되는 구역(work_dir/workshop).
pub fn workshop_dir() -> PathBuf {
    work_dir().join(st(&get()["workshop"]))
}

/// 결과물을 둘 자리(work_dir 기준 이름).
pub fn drafts() -> String {
    let c = get();
    match st(&c["drafts"]) {
        "" => format!("{}/drafts", st(&c["workshop"])),
        s => s.to_string(),
    }
}

pub fn drafts_dir() -> PathBuf {
    work_dir().join(drafts())
}

/// 받은 사진·파일을 두는 자리.
pub fn attach_dir() -> PathBuf {
    workshop_dir().join("첨부")
}

pub fn owner_name() -> String {
    match st(&get()["owner"]["name"]) {
        "" => "사용자".into(),
        s => s.into(),
    }
}

/// AI 에게 알려 줄 사용자: 이름(하는 일)
pub fn owner_text() -> String {
    let c = get();
    let about = st(&c["owner"]["about"]);
    if about.is_empty() {
        owner_name()
    } else {
        format!("{}({about})", owner_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_values_sit_on_the_defaults() {
        let user = json!({"route": {"save": "quality"}, "roles": {"talk": "gemini:flash"}, "engines": {"local": {"type": "openai"}}});
        let c = build(user.as_object().unwrap()).unwrap();
        assert_eq!((&c["route"]["save"], &c["route"]["mode"]), (&json!("quality"), &json!("best")));
        assert_eq!(c["roles"]["talk"], json!([{"engine": "gemini", "model": "flash"}]));
        assert_eq!(c["roles"]["plan"][0]["engine"], "claude");
        assert!(build(json!({"cats": 3}).as_object().unwrap()).is_err());
    }
}

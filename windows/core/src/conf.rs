//! 설정. 자료 폴더의 config.json 하나에서 읽는다(PLOP_CONFIG 로 자리를 바꿀 수 있음).
//!
//! - 파일이 없으면 기본값으로 돈다. 파일을 고치면 다시 켜지 않아도 몇 초 안에 반영된다(work_dir 만은 다시 켜야).
//! - 파일이 깨져 있으면 마지막으로 읽힌 설정을 그대로 쓰고 error() 에 까닭을 남긴다.
//! - 열쇠(API 키)는 여기에 적지 않는다. 키 보관소(vault)의 이름만 적는다.
use crate::util::*;
use parking_lot::RwLock;
use serde_json::{json, Map, Value};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Instant, SystemTime};

pub const ROLES: [&str; 3] = ["plan", "talk", "work"];

struct Kept {
    value: Arc<Value>,
    /// 사용자가 적은 것 가운데 마지막으로 읽힌 것
    user: Map<String, Value>,
    stamp: Option<SystemTime>,
    looked: Instant,
    error: Option<String>,
    /// 처음부터 깨져 있었나(그렇다면 자동 허용을 끈다)
    broken: bool,
}

static KEPT: LazyLock<RwLock<Option<Kept>>> = LazyLock::new(|| RwLock::new(None));
static DATA: LazyLock<RwLock<PathBuf>> = LazyLock::new(|| RwLock::new(default_data()));

#[cfg(not(test))]
fn default_data() -> PathBuf {
    std::env::var_os("PLOP_DATA").map_or_else(usual_data, PathBuf::from)
}

/// 자료 폴더를 잘못 정하고 켜려 하면 그 까닭. plop 이 맡긴 일(PLOP_INSIDE)이 시험 삼아 켠 것은 진짜 자료 폴더에 붙지 않는다.
pub fn misplaced(given: Option<&OsStr>, inside: bool) -> Option<&'static str> {
    match given {
        Some(dir) if dir.is_empty() => Some("PLOP_DATA 가 비어 있어요. 자료를 둘 폴더를 적어 다시 켜 주세요."),
        given if inside && given.is_none_or(|dir| usual_data() == Path::new(dir)) => {
            Some("plop 이 맡긴 일 안에서는 PLOP_DATA 에 새 폴더를 주고 켜요. 그대로 켜면 진짜 자료에 붙어요.")
        }
        _ => None,
    }
}

/// 자료 폴더를 따로 정해 켠 사본인가. 사본은 진짜 작업실에 글을 적지 않는다.
pub fn is_copy() -> bool {
    data() != usual_data()
}

/// 시험은 자리를 정하지 않고 불러도 이 컴퓨터의 진짜 자료 폴더에 닿지 않는다.
#[cfg(test)]
fn default_data() -> PathBuf {
    crate::temp::late()
}

/// 따로 정하지 않았을 때의 자료 폴더.
pub fn usual_data() -> PathBuf {
    if cfg!(target_os = "macos") {
        return home().join("Library/Application Support/plop");
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    base.join("plop").join("data")
}

pub fn home() -> PathBuf {
    // 시험이 진짜 문서나 바탕 화면을 둘러보면 macOS 가 허용 창을 띄우고, 이 컴퓨터에 무엇이 있느냐에 따라 결과도 달라진다
    #[cfg(test)]
    return crate::temp::home();
    #[cfg(not(test))]
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// AI 프로그램들이 제 설정과 기록을 두는 사용자 폴더. 시험에서는 이 PC 의 것을 읽지 않게 자료 폴더 안이다.
pub fn ai_home() -> PathBuf {
    if cfg!(test) {
        data().join("home")
    } else {
        home()
    }
}

/// 자료 폴더.
pub fn data() -> PathBuf {
    DATA.read().clone()
}

/// 기록 파일. macOS 에서는 콘솔 앱이 찾는 자리에 둔다. 따로 켠 사본(PLOP_DATA)은 제 자료 폴더에 둬 섞이지 않는다.
pub fn log() -> PathBuf {
    let data = data();
    let dir = if cfg!(target_os = "macos") && data == usual_data() { home().join("Library/Logs/plop") } else { data };
    dir.join("plop.log")
}

/// 시험에서만: 자료 폴더를 바꾼다. 이 조각의 시험은 temp::data 로 차례를 지켜 부른다.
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
        "work_dir": own_work(),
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
        _ => Err("전체가 { } 로 감싸여 있지 않아요".into()),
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
    let next = match read_user().and_then(|u| build(&u).map(|v| (u, v))) {
        Ok((user, v)) => Kept { value: Arc::new(v), user, stamp, looked: Instant::now(), error: None, broken: false },
        Err(e) => {
            let error = Some(format!("설정 파일을 읽지 못했어요: {}", head(&e, 200)));
            let broken = was.as_ref().is_none_or(|k| k.broken);
            let (value, user) = was.map(|k| (k.value, k.user)).unwrap_or_else(|| (Arc::new(build(&Map::new()).unwrap()), Map::new()));
            Kept { value, user, stamp, looked: Instant::now(), error, broken }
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
    change(|user| {
        for (k, v) in patch.as_object().into_iter().flatten() {
            if v.is_null() {
                user.shift_remove(k);
            } else {
                user.insert(k.clone(), v.clone());
            }
        }
    })
}

/// 읽고 고쳐 적는 동안 다른 고침이 끼어들지 못하게 한 번에 하나씩 한다.
fn change(edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    static PEN: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _one = PEN.lock();
    let mut user = read_user().or_else(|_| set_aside())?;
    edit(&mut user);
    build(&user)?;
    let text = serde_json::to_string_pretty(&user).map_err(|e| e.to_string())?;
    write_file(&path(), text.as_bytes()).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
    *KEPT.write() = None;
    Ok(())
}

/// 깨진 파일은 옆에 남겨 두고, 마지막으로 읽힌 설정에서 잇는다. 그대로 덮으면 적어 둔 것을 모두 잃는다.
fn set_aside() -> Result<Map<String, Value>, String> {
    get();
    std::fs::copy(path(), path().with_extension("broken.json")).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
    Ok(KEPT.read().as_ref().map(|k| k.user.clone()).unwrap_or_default())
}

/// 사용자가 이 칸을 적어 두었나(기본값이 아니라).
pub fn written(key: &str) -> bool {
    given(key).is_some()
}

/// 사용자가 이 칸에 적어 둔 값.
pub fn given(key: &str) -> Option<Value> {
    read_user().ok()?.shift_remove(key)
}

/// 한 칸 안쪽만 고친다: patch("notify", json!({"push": true}))
pub fn patch(key: &str, part: Value) -> Result<(), String> {
    change(|user| {
        let whole = user.entry(key).or_insert_with(|| json!({}));
        if !whole.is_object() {
            *whole = json!({});
        }
        for (k, v) in part.as_object().into_iter().flatten() {
            whole[k] = v.clone();
        }
    })
}

// ---- 자주 쓰는 값
/// 설정에 적힌 자리. "~" 는 사용자 폴더다.
pub fn expand(s: &str) -> PathBuf {
    match s.strip_prefix('~') {
        Some(rest) => home().join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(s),
    }
}

/// 정해 주지 않았을 때의 작업 폴더. 시험은 사람의 폴더에 쓰지 않는다.
fn own_work() -> String {
    #[cfg(test)]
    let home = crate::temp::late();
    #[cfg(not(test))]
    let home = home();
    std::env::var("PLOP_WORK_DIR").unwrap_or_else(|_| home.join("plop").to_string_lossy().into_owned())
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

    #[test]
    fn a_broken_file_is_kept_aside_and_nothing_is_lost() {
        let at = crate::temp::data("conf");
        save(json!({"lang": "ko", "parallel": 3})).unwrap();
        assert_eq!(get()["parallel"], 3);
        std::fs::write(at.join("config.json"), "{\"lang\": \"ko\", \"parallel\": ").unwrap();
        KEPT.write().as_mut().unwrap().looked -= std::time::Duration::from_secs(5);
        assert!(error().is_some() && !broken() && get()["parallel"] == 3);
        patch("notify", json!({"push": true})).unwrap();
        assert_eq!((error(), &get()["parallel"], &get()["notify"]["push"]), (None, &json!(3), &json!(true)));
        assert!(std::fs::read_to_string(at.join("config.broken.json")).unwrap().ends_with("\"parallel\": "));
    }

    #[test]
    fn two_changes_at_once_both_stay() {
        crate::temp::data("conf");
        std::thread::scope(|s| {
            for i in 0..8 {
                s.spawn(move || patch("notify", json!({ format!("k{i}"): i })).unwrap());
            }
        });
        assert_eq!(get()["notify"].as_object().unwrap().len(), 8);
    }
}

//! 설정 화면의 권한 칸: 지금 값을 한 번에 보여 주고(GET /permissions), 바꿀 값을 설정 조각으로 만든다(POST).
use super::kinds::{Kind, Mode, CATS, EASY, PRESETS};
use super::levels::{picked, stored, table, Level, LEVELS};
use crate::app::A;
use crate::store::Row;
use crate::util::cut;
use crate::work;
use serde_json::{json, Map, Value};

const KEEPS: &[&str] = &["지우기(정리대기로 옮겨요)", "비밀 파일", "운영 서버 고치기", "Claude·plop·바깥 연결 끄기"];
const SUPER_KEEPS: &[&str] = &["원본 삭제·인증 정보", "운영 서버·보안 설정 변경", "결제·외부 전송", pc!("PC 접근 권한")];
const MODE_WORDS: &[(&str, &str)] = &[("allow", "허용"), ("remember", "처음만 묻기"), ("ask", "늘 묻기"), ("block", "허용 안 함")];
const GROUPS: &[(&str, &[&str])] = &[
    ("읽기·찾기", &["read_out", "web", "tools"]),
    ("파일 고치기", &["write_work", "write_shop", "write_out"]),
    ("실행·앱", &["command", "apps", "press", "install", "tweak"]),
    ("바깥으로", &["send"]),
    (pc!("plop·PC·서버"), &["system", "hub", "servers"]),
    ("비밀·지우기", &["secret", "delete"]),
];
/// 옛 화면의 자동 허용 단계(이름, 설명, 경고).
const ALLOW_LEVELS: &[(&str, &str, &str, &str)] = &[
    ("off", "끔", "아래 종류별 설정대로 물어요.", ""),
    ("all", "일반 작업", "파일 읽기와 고치기, 프로그램 실행, 인터넷 검색은 묻지 않아요. 나머지는 아래 설정대로 물어요.", ""),
    ("most", "대부분", pc!("설치, 바깥으로 보내기, PC 깊은 설정만 묻고 나머지는 묻지 않아요. 지우기는 정리대기로 옮기고 비밀 파일과 운영 서버는 고치지 않아요."), pc!("대부분을 켜면 plop 의 AI 가 파일 고치기, 프로그램 실행, plop 자신 고치기, 화면 누르기까지 묻지 않고 해요. 설치, 바깥으로 보내기, PC 깊은 설정만 여쭤봐요.")),
    ("every", "전부", pc!("묻지 않고 끝까지 해요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 묻지 않고 하지 않아요. PC 앞에서 직접 하셔야 하는 것만 알려요."), pc!("전부를 켜면 plop 의 AI 가 프로그램 설치, 바깥으로 보내기(git push, 메일), PC 설정 바꾸기, plop 밖 Claude 세션의 허락까지 묻지 않고 바로 해요. 되돌리기 어려운 일도 있어요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요. 믿고 맡길 때만 켜 주세요.")),
];

pub fn wait_min(c: &Value) -> i64 {
    c["ask_wait_min"].as_i64().or_else(|| c["ask_wait_min"].as_f64().map(|f| f as i64)).unwrap_or(60).clamp(5, 170)
}

/// 이 일의 카드를 몇 분 기다릴까. 바깥 신호로 시작한 일은 앞에 사람이 없을 때가 많아 짧게 기다리고 다른 길로 이어 간다.
/// 결과를 확인하는 AI 의 카드는 확인할 시간을 다 쓰지 않게 더 짧다.
pub fn wait_for(app: &A, c: &Value, job: Option<&Row>) -> i64 {
    const SHORT: i64 = 2;
    let Some(j) = job else { return wait_min(c) };
    let id = j.i("id");
    if work::checking(app, id) {
        return wait_min(c).min(SHORT);
    }
    if !super::levels::facts(&app.store, Some(j)).outside {
        return wait_min(c);
    }
    let missed = app.store.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='expired'", [id]) > 0;
    let short = if missed { SHORT } else { c["ask_wait_outside_min"].as_f64().map_or(10, |f| f as i64).max(1) };
    wait_min(c).min(short)
}

/// 고르는 것 하나. 조심할 말은 있을 때만 싣는다
fn choice(id: &str, label: &str, desc: &str, warn: &str) -> Value {
    let mut v = json!({"id": id, "label": label, "desc": desc});
    if !warn.is_empty() {
        v["warn"] = json!(warn);
    }
    v
}

/// 화면의 설정 칸이 그대로 그릴 수 있는 목록.
pub fn overview(c: &Value) -> Value {
    let level = stored(c);
    let tab = table(c);
    let mode = |k: Kind| tab.iter().find(|x| x.0 == k).map_or(Mode::Ask, |x| x.1);
    let items: Vec<Value> = CATS
        .iter()
        .map(|x| json!({"id": x.kind.id(), "label": x.label, "desc": x.desc, "mode": mode(x.kind).id(), "default": x.default.id(), "modes": x.modes.iter().map(|m| m.id()).collect::<Vec<_>>()}))
        .collect();
    let same = |id: &str| PRESETS.iter().find(|p| p.id == id).is_some_and(|p| CATS.iter().zip(p.modes).all(|(x, m)| mode(x.kind) == *m));
    let wide = level >= Level::Auto;
    let preset = if wide { Some("none") } else { PRESETS.iter().map(|p| p.id).find(|id| same(id)) };
    let presets: Vec<Value> = PRESETS.iter().map(|p| choice(p.id, p.label, p.desc, p.warn)).collect();
    let keeps: Vec<&str> = if wide { KEEPS.to_vec() } else { CATS.iter().filter(|x| !EASY.contains(&x.kind)).map(|x| x.label).collect() };
    let allow: Vec<Value> = ALLOW_LEVELS.iter().map(|(id, label, desc, warn)| choice(id, label, desc, warn)).collect();
    let scope =
        |k: &str| -> Map<String, Value> { c[k].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), json!(picked(v)?.id())))).collect() };
    let supers = |k: &str| -> Vec<i64> {
        let mut ids: Vec<i64> = scope(k).iter().filter(|(_, v)| *v == "super").filter_map(|(k, _)| k.parse().ok()).collect();
        ids.sort_unstable();
        ids
    };
    json!({
        "items": items,
        "level": level.id(),
        "levels": LEVELS.iter().map(|l| l.card()).collect::<Vec<_>>(),
        "level_read": Level::Read.card(),
        "level_outside": picked(&c["perm_outside"]).unwrap_or(Level::Basic).id(),
        "manual_groups": GROUPS.iter().map(|(t, i)| json!({"title": t, "items": i})).collect::<Vec<_>>(),
        "mode_labels": MODE_WORDS.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<Map<_, _>>(),
        "level_projects": scope("perm_projects"),
        "level_threads": scope("perm_threads"),
        "level_engines": scope("perm_engines"),
        "level_jobs": scope("perm_jobs"),
        "level_entries": scope("perm_entries"),
        "supermode": {"on": level == Level::Super, "threads": supers("perm_threads"), "jobs": supers("perm_jobs"), "keeps": SUPER_KEEPS},
        "custom": !same(if wide { "none" } else { "normal" }),
        "super": {"on": level == Level::Super, "label": "Super", "desc": "하는 동안 묻지 않고 끝까지 해요. 원본에 넣기, 원본 삭제, 외부 전송은 다 한 뒤 한 번에 여쭤봐요.",
            "warn": "다른 폴더의 파일도 수정하고 프로그램을 실행할 수 있어요. 모든 변경을 되돌릴 수 있는 건 아니에요.",
            "keeps": SUPER_KEEPS},
        "modes": [{"id": "allow", "label": "항상 허용"}, {"id": "remember", "label": "처음 한 번만 묻기"}, {"id": "ask", "label": "매번 묻기"}, {"id": "block", "label": "금지"}],
        "presets": presets,
        "preset": preset,
        "fixed": [{"label": "작업 폴더 안 읽기", "mode": "allow", "desc": "작업 폴더 안의 파일을 읽는 것은 묻지 않아요."}],
        "ask_wait_min": wait_min(c),
        "allow_all": wide,
        "allow_every": wide,
        "allow_most": false,
        "allow_level": if wide { "every" } else { "off" },
        "allow_levels": allow,
        "allow_all_keeps": keeps,
    })
}

/// 범위마다의 칸: 부르는 이름, 설정 칸, 무엇의 번호나 이름인지, 몇 개까지 둘지.
const SCOPES: &[(&str, &str, &str, usize)] = &[
    ("job_level", "perm_jobs", "job", 300),
    ("entry_level", "perm_entries", "entry", 300),
    ("thread_level", "perm_threads", "thread", 300),
    ("project_level", "perm_projects", "project", usize::MAX),
    ("engine_level", "perm_engines", "engine", usize::MAX),
];

/// 바꿀 단계. 옛 화면이 보내는 값(preset, allow_level, allow_*, super_mode)도 받는다.
fn new_level(d: &Map<String, Value>, was: Level) -> Result<Option<Level>, String> {
    let get = |k: &str| d.get(k).filter(|v| !v.is_null());
    let on = |k: &str| d.get(k) == Some(&json!(true));
    let wide = if was == Level::Super { Level::Super } else { Level::Auto };
    if let Some(v) = get("level").or_else(|| get("perm_level")) {
        return picked(v).map(Some).ok_or("level 은 read, basic, manual, auto, super(Read only·Basic·Manual·Auto·Super) 가운데 하나여야 해요.".into());
    }
    if on("super_mode") {
        return Ok(Some(Level::Super));
    }
    if let Some(v) = get("allow_level") {
        return match v.as_str() {
            Some("off") => Ok(Some(Level::Basic)),
            Some("all" | "most" | "every") => Ok(Some(wide)),
            _ => Err("allow_level 은 off, all, most, every 가운데 하나여야 해요.".into()),
        };
    }
    if let Some(v) = get("preset") {
        return Ok(Some(match v.as_str() {
            Some("careful") => Level::Manual,
            Some("normal") => Level::Basic,
            _ => Level::Auto,
        }));
    }
    const OLD: [&str; 3] = ["allow_all", "allow_most", "allow_every"];
    if OLD.iter().any(|k| d.get(*k).is_some_and(Value::is_boolean)) {
        let off = if was >= Level::Auto { Level::Basic } else { was };
        return Ok(Some(if OLD.iter().any(|k| on(k)) { wide } else { off }));
    }
    if d.get("super_mode") == Some(&json!(false)) {
        return Ok(Some(if was == Level::Super { Level::Auto } else { was }));
    }
    let picks = d.get("modes").and_then(Value::as_object).is_some_and(|m| !m.is_empty());
    Ok((picks && was != Level::Manual).then_some(Level::Manual)) // 항목을 직접 정하면 Manual
}

/// 한 스레드나 일에만 따로 준 단계를 적은 표에 넣는다. 'base' 면 위 범위를 따르게 지우고, cap 보다 많아지면 오래된 것부터 버린다
fn narrow(v: &Value, key: &str, name: &str, cap: usize, mut t: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let id = match &v[name] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    if id.is_empty() {
        return Err(format!("{key} 는 {{\"{name}\": …, \"level\": …}} 꼴이어야 해요."));
    }
    let id = cut(&id, 120);
    match v["level"].as_str().unwrap_or("") {
        "" | "base" => {
            t.remove(&id);
        }
        l => {
            let l = Level::from(l).ok_or("level 이 틀렸어요. basic, manual, auto, super, read 가운데 하나예요.")?;
            t.insert(id, json!(l.id()));
        }
    }
    let mut old: Vec<i64> = t.keys().filter_map(|k| k.parse().ok()).collect();
    old.sort_unstable();
    for k in old.iter().take(t.len().saturating_sub(cap)) {
        t.remove(&k.to_string());
    }
    Ok(t)
}

/// 화면에서 온 바꿀 값 → 설정에 넣을 조각.
pub fn patch(d: &Map<String, Value>, c: &Value) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    let mut cur = c["permissions"].as_object().cloned().unwrap_or_default();
    let preset = d.get("preset").filter(|v| !v.is_null());
    if let Some(v) = preset {
        let p = PRESETS.iter().find(|p| v == p.id).ok_or("preset 은 careful, normal, free, none 가운데 하나여야 해요.")?;
        cur = CATS.iter().zip(p.modes).map(|(x, m)| (x.kind.id().to_string(), json!(m.id()))).collect();
    }
    let modes = d.get("modes").and_then(Value::as_object).cloned().unwrap_or_default();
    for (k, m) in &modes {
        let ok = Kind::from(k).and_then(Kind::cat).is_some_and(|x| m.as_str().and_then(Mode::from).is_some_and(|m| x.modes.contains(&m)));
        if !ok {
            return Err(format!("{k} 에는 {} 를 쓸 수 없어요.", crate::util::st(m)));
        }
        cur.insert(k.clone(), m.clone());
    }
    if preset.is_some() || !modes.is_empty() {
        out.insert("permissions".into(), Value::Object(cur));
    }
    for k in ["allow_all", "allow_every", "allow_most", "super_mode"] {
        if d.get(k).is_some_and(|v| !v.is_null() && !v.is_boolean()) {
            let josa = if k == "super_mode" || k == "allow_every" { "는" } else { "은" };
            return Err(format!("{k} {josa} true 또는 false 여야 해요."));
        }
    }
    if let Some(v) = d.get("ask_wait_min").filter(|v| !v.is_null()) {
        let n = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).ok_or("ask_wait_min 은 분 단위 숫자여야 해요.")?;
        out.insert("ask_wait_min".into(), json!((n as i64).clamp(5, 170)));
    }
    if let Some(l) = new_level(d, stored(c))? {
        out.insert("perm_level".into(), json!(l.id()));
        out.extend(l.flags());
    }
    for (key, field, name, cap) in SCOPES {
        if let Some(v) = d.get(*key).filter(|v| !v.is_null()) {
            let old = c[*field].as_object().cloned().unwrap_or_default();
            out.insert(field.to_string(), Value::Object(narrow(v, key, name, *cap, old)?));
        }
    }
    Ok(out)
}

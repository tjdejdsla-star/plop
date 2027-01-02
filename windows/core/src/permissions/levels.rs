//! 권한 단계(Read only, Basic, Manual, Auto, Super)와, 단계를 반영한 종류마다의 방식.
//! 좁은 범위가 이긴다: 이어서 시킨 말 > 일 > 부탁 > 줄 > 프로젝트 > AI > 기본.
use super::kinds::{Cat, Kind, Mode, CATS};
use super::round::{self, Round};
use crate::store::{Row, Store};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Level {
    Read,
    Basic,
    Manual,
    Auto,
    Super,
}

pub const LEVELS: &[Level] = &[Level::Basic, Level::Manual, Level::Auto, Level::Super];

impl Level {
    pub fn id(self) -> &'static str {
        match self {
            Level::Read => "read",
            Level::Basic => "basic",
            Level::Manual => "manual",
            Level::Auto => "auto",
            Level::Super => "super",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Level::Read => "Read only",
            Level::Basic => "Basic",
            Level::Manual => "Manual",
            Level::Auto => "Auto",
            Level::Super => "Super",
        }
    }
    /// 이름(옛 이름, 화면 이름 포함) → 단계.
    pub fn from(s: &str) -> Option<Level> {
        Some(match s.trim().to_lowercase().as_str() {
            "read" | "readonly" | "read only" | "view" | "plan" | "보기만" => Level::Read,
            "basic" | "ask" | "default" | "normal" | "기본" | "베이직" => Level::Basic,
            "manual" | "custom" | "매뉴얼" | "메뉴얼" => Level::Manual,
            "auto" | "yolo" | "all" | "every" | "most" | "work" | "오토" | "욜로" => Level::Auto,
            "super" | "ultra" | "supermode" | "슈퍼모드" | "슈퍼" | "울트라" => Level::Super,
            _ => return None,
        })
    }
    /// 화면에 보일 칸.
    pub fn card(self) -> Value {
        let (hint, desc, warn) = match self {
            Level::Read => ("읽기만", "읽고 찾기만 하고 아무것도 바꾸지 않아요.", ""),
            Level::Basic => ("처음만 묻기", pc!("plop 이 정한 기본값이에요. 처음 한 번 묻고, 허용한 건 기억해요. 설치, PC 시스템 설정 변경, plop 고치기는 매번 물어요."), ""),
            Level::Manual => ("내가 정하기", "종류마다 허용, 처음만 묻기, 항상 묻기, 허용 안 함을 직접 정해요. 정한 대로만 해요.", ""),
            Level::Auto => ("알아서 끝까지", "묻지 않고 끝까지 해요. 설치나 외부 전송처럼 주의가 필요한 작업은 검토 AI가 먼저 확인하고 정해요. 지울 파일은 지우는 대신 정리대기 폴더로 옮기고, 비밀 파일은 건너뛰고, 운영 서버는 읽기만 해요. plop 의 권한 설정을 바꿀 때만 물어요.", "설치와 외부 전송은 AI가 먼저 검토해요."),
            Level::Super => ("마지막에 한 번만 확인", pc!("묻지 않고 끝까지 진행해요. 원본 삭제, 인증 정보 접근, 결제, 다른 사람에게 보내는 메일과 메시지, 중요한 외부 전송, 운영 서버와 보안 설정 변경은 마지막에 한 번에 확인해요. PC 접근은 직접 켜 주세요."), "다른 폴더의 파일도 수정할 수 있어요. 모든 변경을 되돌릴 수 있는 건 아니에요."),
        };
        let mut v = json!({"id": self.id(), "label": self.label(), "tag": hint});
        if self == Level::Super {
            v["icon"] = json!("super");
        }
        v["desc"] = json!(desc);
        if !warn.is_empty() {
            v["warn"] = json!(warn);
        }
        v["hint"] = json!(hint);
        v
    }
    /// 옛 스위치 넷(allow_all, allow_most, allow_every, super_mode)의 값.
    pub fn flags(self) -> Map<String, Value> {
        let wide = self >= Level::Auto;
        json!({"allow_all": wide, "allow_most": false, "allow_every": wide, "super_mode": self == Level::Super}).as_object().cloned().unwrap_or_default()
    }
}

pub fn picked(v: &Value) -> Option<Level> {
    v.as_str().and_then(Level::from)
}

/// 설정에 적힌 기본 단계. 새 칸(perm_level)이 없으면 옛 값에서 읽는다.
pub fn stored(c: &Value) -> Level {
    if let Some(l) = picked(&c["perm_level"]) {
        return l;
    }
    if c["super_mode"] == true {
        return Level::Super;
    }
    if ["allow_every", "allow_most", "allow_all"].iter().any(|k| c[*k] == true) {
        return Level::Auto;
    }
    let mine = c["permissions"].as_object();
    let custom = CATS.iter().any(|x| mine.and_then(|m| m.get(x.kind.id())).and_then(Value::as_str).is_some_and(|m| m != x.default.id()));
    if custom {
        Level::Manual
    } else {
        Level::Basic
    }
}

/// 일이 어느 부탁, 줄, 프로젝트, AI 인지와, 바깥 통로로 들어왔는지.
#[derive(Default, Clone, Debug)]
pub struct Facts {
    pub job: Option<i64>,
    pub entry: Option<i64>,
    pub thread: Option<i64>,
    pub project: String,
    pub engine: String,
    pub outside: bool,
    /// 부탁에 붙은 상한(더 넓은 단계를 주지 않는다)
    pub capped: bool,
    /// 이어서 시킨 차례. 이때는 처음 맡긴 부탁의 단계와 상한을 보지 않는다
    pub round: Option<Round>,
}

const OUTSIDE: &[&str] = &["signal", "bot", "telegram", "slack", "mail", "webhook"];

pub fn facts(store: &Store, job: Option<&Row>) -> Facts {
    let Some(j) = job else { return Facts::default() };
    let entry = j.oi("entry_id");
    let src = entry.and_then(|e| store.one("SELECT src FROM entries WHERE id=?", [e])).map(|r| r.s("src").to_string()).unwrap_or_default();
    let thread = crate::threads::of(store, "job", j.i("id"));
    let first = |a: String, b: String| if a.is_empty() { b } else { a };
    let round = round::of(store, j.i("id"));
    Facts {
        job: Some(j.i("id")),
        entry,
        thread,
        project: first(j.s("project").into(), j.s("topic").into()),
        engine: first(j.s("engine").into(), j.v("pick")["engine"].as_str().unwrap_or("").into()),
        outside: OUTSIDE.contains(&src.as_str()),
        capped: round.is_none() && entry.is_some_and(|e| crate::util::truthy(&store.get(&format!("reqcap:entry:{e}")))),
        round,
    }
}

/// 일이 아니라 스레드 하나를 두고 볼 때.
pub fn thread_facts(store: &Store, thread: i64) -> Facts {
    let project = store.one("SELECT project FROM threads WHERE id=?", [thread]).map(|r| r.s("project").to_string()).unwrap_or_default();
    Facts { thread: Some(thread), project, ..Facts::default() }
}

/// 이 일이 Super 로 도나.
pub fn is_super(s: &Store, j: &Row) -> bool {
    of(s, j) == Level::Super
}

/// 화면을 누르기 전에 묻지 않고 도는 일인가(Auto 와 Super).
pub fn unasked(s: &Store, j: &Row) -> bool {
    of(s, j) >= Level::Auto
}

fn of(s: &Store, j: &Row) -> Level {
    effective(&crate::conf::get(), s, &facts(s, Some(j))).0
}

/// 정해진 단계와, 어디에서 정했는지(entry, job, thread, project, engine, base, outside).
pub fn effective(c: &Value, store: &Store, f: &Facts) -> (Level, &'static str) {
    let base = stored(c);
    let num = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
    let get = |key: &str, id: String| if id.is_empty() { None } else { picked(&c[key][id.as_str()]) };
    if let Some(l) = f.round.and_then(|r| r.0) {
        return (l, "entry");
    }
    // 뒤의 것은 처음 맡길 때 고른 단계다(talk/tasks.rs)
    let first = |j: i64| picked(&store.get(&format!("reqperm:job:{j}")));
    if let Some(l) = get("perm_jobs", num(f.job)).or_else(|| f.job.filter(|_| f.round.is_none()).and_then(first)) {
        return (l, "job");
    }
    let asked = f.entry.filter(|_| f.round.is_none());
    if let Some(l) = get("perm_entries", num(asked)).or_else(|| asked.and_then(|e| picked(&store.get(&format!("reqperm:entry:{e}"))))) {
        return (l, "entry");
    }
    let wide = [("perm_threads", num(f.thread), "thread"), ("perm_projects", f.project.clone(), "project"), ("perm_engines", f.engine.clone(), "engine")];
    let (level, from) = wide.into_iter().find_map(|(key, id, from)| get(key, id).map(|l| (l, from))).unwrap_or((base, "base"));
    // 바깥 통로로 온 부탁은 넓은 단계를 줄인다. 줄에 사람이 직접 정한 단계는 그대로 따른다
    let roof = picked(&c["perm_outside"]).unwrap_or(Level::Basic);
    if from != "thread" && f.outside && level > roof {
        return (roof, "outside");
    }
    if from != "base" && f.capped && level > base {
        return (base, "outside");
    }
    (level, from)
}

/// 종류마다의 방식.
pub struct Policy {
    pub level: Level,
    modes: Vec<(Kind, Mode)>,
}

/// Auto 와 Super 에서도 사람이 봐야 하는 종류.
const CONFIRM: &[Kind] = &[Kind::Secret, Kind::System, Kind::Send, Kind::Outbox, Kind::Servers, Kind::Delete];
const READ_BLOCK: &[Kind] = &[
    Kind::WriteShop,
    Kind::WriteWork,
    Kind::WriteOut,
    Kind::Command,
    Kind::Unclear,
    Kind::Install,
    Kind::Tweak,
    Kind::System,
    Kind::Hub,
    Kind::Send,
    Kind::Outbox,
    Kind::Press,
    Kind::Delete,
    Kind::Tools,
];

/// 설정에 적힌 표(단계를 덮어씌우기 전).
pub fn table(c: &Value) -> Vec<(Kind, Mode)> {
    let mine =
        |x: &Cat| c["permissions"][x.kind.id()].as_str().and_then(Mode::from).filter(|m| x.modes.contains(m) || *m == Mode::Allow && x.kind == Kind::Hub);
    CATS.iter().map(|x| (x.kind, mine(x).unwrap_or(x.default))).collect()
}

impl Policy {
    pub fn new(c: &Value, level: Level) -> Policy {
        let mut modes = table(c);
        let every = level >= Level::Auto;
        for (k, m) in modes.iter_mut() {
            // Basic 과 보기만은 plop 기본값으로 본다(직접 정한 표는 Manual 의 것). "허용 안 함" 은 남긴다
            if level <= Level::Basic && *m != Mode::Block {
                *m = k.cat().map_or(Mode::Ask, |x| x.default);
            }
            if every && *k != Kind::Delete && *m != Mode::Block {
                *m = Mode::Allow;
            }
        }
        let of = |modes: &[(Kind, Mode)], k: Kind| modes.iter().find(|x| x.0 == k).map_or(Mode::Ask, |x| x.1);
        let shut = |k: Kind, or: Mode| if of(&modes, k) == Mode::Block { Mode::Block } else { or };
        let wide = if every { Mode::Allow } else { Mode::Ask };
        let mut more = vec![
            (Kind::ReadWork, Mode::Allow),
            (Kind::Unclear, shut(Kind::Command, wide)),
            (Kind::Outbox, shut(Kind::Send, wide)),
            (Kind::ToolsRead, shut(Kind::Tools, Mode::Allow)),
        ];
        modes.append(&mut more);
        for (k, m) in modes.iter_mut() {
            if *k == Kind::System && *m == Mode::Allow {
                *m = Mode::Ask; // 스스로 권한을 올리는 길을 막는다
            }
            match level {
                Level::Read if READ_BLOCK.contains(k) => *m = Mode::Block,
                Level::Read if matches!(k, Kind::Servers | Kind::ReadOut) && *m != Mode::Block => *m = Mode::Allow,
                Level::Super => *m = if CONFIRM.contains(k) { Mode::Ask } else { Mode::Allow },
                _ => {}
            }
        }
        Policy { level, modes }
    }

    pub fn mode(&self, k: Kind) -> Mode {
        if matches!(k, Kind::Lifeline | Kind::Keybox) {
            return Mode::Block;
        }
        self.modes.iter().find(|x| x.0 == k).map_or(Mode::Ask, |x| x.1)
    }
}

/// 안전선: 묻지 않고 지나갈 요청이 비밀 파일이거나 운영 서버를 고치는 것이면 AI 에게 줄 말. Super 는 따로 확인한다.
pub fn stop_line(c: &Value, level: Level, k: Kind, only_reads: bool) -> Option<String> {
    if !matches!(level, Level::Auto | Level::Read) {
        return None;
    }
    if k == Kind::Secret {
        return Some("모두 맡기기에서도 비밀 파일(키·토큰·비밀번호가 든 파일)은 다루지 않아요. 그 파일은 읽거나 고치지 말고 없이 할 수 있는 길로 이어 가세요. 사용자에게 묻지 말고, 건너뛴 것이 있으면 결과 글에 한 줄 적어 두세요.".into());
    }
    if k != Kind::Servers || only_reads {
        return None;
    }
    let names: Vec<&str> = c["blocked_dirs"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).take(6).collect();
    let names = if names.is_empty() { "설정의 운영 서버 폴더".to_string() } else { names.join(", ") };
    Some(format!("모두 맡기기에서도 운영 중인 서버({names})의 폴더는 읽기만 해요. 고치거나 다시 켜지 말고, 고쳐야 할 것이 있으면 결과 글에 무엇을 어떻게 고치면 되는지 적어 두고 이어 가세요. 사용자에게 묻지 마세요."))
}

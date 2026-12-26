//! 사용자가 터미널에서 켠 Claude Code·Codex 의 물음을 plop 의 권한대로 대신 답하고, 끝남과 기다림을 알린다(server/tools/ai_hook.py).
//!
//! 여기서는 그 AI 의 설정 파일에 훅을 걸고 푼다. 훅이 부르는 것은 hook.rs(`plop hook <AI> <때>`).
//! Antigravity 는 둘러보는 명령 몇 개만 받던 것이라 옮기지 않았다.
pub mod hook;

use crate::engines::{self, at_least};
use crate::prelude::*;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const PIECE: Piece = Piece { name: "terminal-ai", routes, ..Piece::NONE };

/// args 로 부르는 훅을 아는 Claude Code. 모르는 옛것은 인자 없이 불러 plop 창을 연다
const KNOWS_ARGS: [u32; 3] = [2, 1, 295];
/// 화면이 자주 물으므로 이만큼은 읽어 둔 것을 준다
const FRESH: Duration = Duration::from_secs(30);

struct Tool {
    id: &'static str,
    name: &'static str,
    /// (그 AI 의 훅 이름, plop 이 아는 때)
    events: &'static [(&'static str, &'static str)],
}

/// Codex 에는 기다림을 알리는 훅이 없어 거둘 것도 없다.
const TOOLS: [Tool; 2] = [
    Tool {
        id: "claude",
        name: "Claude Code",
        events: &[("PermissionRequest", "ask"), ("Stop", "stop"), ("Notification", "wait"), ("UserPromptSubmit", "settle"), ("SessionEnd", "settle")],
    },
    Tool { id: "codex", name: "Codex", events: &[("PermissionRequest", "ask"), ("Stop", "stop")] },
];

impl Tool {
    fn file(&self) -> PathBuf {
        let (moved, usual, file) = if self.id == "claude" { ("CLAUDE_CONFIG_DIR", ".claude", "settings.json") } else { ("CODEX_HOME", ".codex", "hooks.json") };
        std::env::var_os(moved).filter(|d| !d.is_empty() && !cfg!(test)).map_or_else(|| conf::ai_home().join(usual), PathBuf::from).join(file)
    }

    fn handler(&self, me: &Path, when: &str) -> Value {
        let limit = if when == "ask" { 60 } else { 10 };
        if self.id == "claude" {
            return json!({"type": "command", "command": me, "args": ["hook", self.id, when], "timeout": limit});
        }
        let me = me.to_string_lossy();
        let unix = format!("'{}' hook {} {when}", me.replace('\'', r"'\''"), self.id);
        json!({"type": "command", "command": unix, "commandWindows": format!("\"{me}\" hook {} {when}", self.id), "timeout": limit})
    }
}

// ---------------------------------------------------------------- 설정 파일
/// plop 이 건 것인가. 지금 plop(파이썬)이 걸어 둔 것도 우리 것이다.
fn ours(handler: &Value) -> bool {
    let line = st(&handler["command"]);
    let ends = |id: &str, when: &str| line.ends_with(&format!(" hook {id} {when}")) || handler["args"] == json!(["hook", id, when]);
    line.contains("ai_hook.py") || TOOLS.iter().any(|t| t.events.iter().any(|(_, when)| ends(t.id, when)))
}

fn load(file: &Path) -> Result<Value, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let fits = v.is_object() && (v["hooks"].is_null() || v["hooks"].as_object().is_some_and(|h| h.values().all(Value::is_array)));
    if fits {
        Ok(v)
    } else {
        Err("설정 파일의 모양이 달라요".into())
    }
}

fn hooked(v: &Value) -> bool {
    let asks = v["hooks"]["PermissionRequest"].as_array();
    asks.into_iter().flatten().any(|e| e["hooks"].as_array().is_some_and(|l| l.iter().any(ours)))
}

/// 우리 것만 뺀다. 사용자가 걸어 둔 것은 차례까지 그대로다.
fn unhook(v: &mut Value) {
    let Some(events) = v["hooks"].as_object_mut() else { return };
    for entries in events.values_mut().filter_map(Value::as_array_mut) {
        entries.retain_mut(|e| {
            let Some(l) = e["hooks"].as_array_mut() else { return true };
            let had = l.len();
            l.retain(|h| !ours(h));
            had == l.len() || !l.is_empty()
        });
    }
    events.retain(|_, l| l.as_array().is_none_or(|l| !l.is_empty()));
    if events.is_empty() {
        v.as_object_mut().map(|v| v.shift_remove("hooks"));
    }
}

fn put(t: &Tool, on: bool, me: &Path) -> Result<(), String> {
    let file = t.file();
    let was = load(&file)?;
    let mut v = was.clone();
    unhook(&mut v);
    if on {
        for (event, when) in t.events {
            let mut entry = json!({"hooks": [t.handler(me, when)]});
            if *when == "ask" {
                entry["matcher"] = json!("*");
            }
            match v["hooks"][*event].as_array_mut() {
                Some(l) => l.push(entry),
                None => v["hooks"][*event] = json!([entry]),
            }
        }
    }
    if v == was {
        return Ok(());
    }
    if file.exists() {
        let copy = file.with_extension(format!("json.bak-plop-{}", now() as i64));
        std::fs::copy(&file, copy).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
    write_file(&file, text.as_bytes()).map_err(|e| e.to_string())
}

fn ours_in() -> impl Iterator<Item = &'static Tool> {
    TOOLS.iter().filter(|t| load(&t.file()).is_ok_and(|v| hooked(&v)))
}

/// plop 을 지울 때 건 것을 모두 푼다. 남겨 두면 그 AI 가 없는 프로그램을 거듭 찾는다. 풀어 준 AI 를 돌려준다.
pub fn let_go() -> Vec<&'static str> {
    let off = |t: &&Tool| put(t, false, Path::new("")).inspect_err(|e| eprintln!("{} 의 설정에서 plop 을 빼지 못했어요: {e}", t.name)).is_ok();
    ours_in().filter(off).map(|t| t.id).collect()
}

fn knows(t: &Tool) -> bool {
    t.id != "claude" || engines::get(t.id).is_some_and(|e| at_least(e.as_ref(), KNOWS_ARGS))
}

/// 앞 판의 plop 이 걸어 둔 것이 이 plop 을 부르게 고친다. 부르는 법을 모르는 AI 면 푼다.
pub fn renew() {
    let Ok(me) = std::env::current_exe() else { return };
    for t in ours_in() {
        if let Err(e) = put(t, knows(t), &me) {
            eprintln!("{} 의 설정을 고치지 못했어요: {e}", t.name);
        }
    }
}

// ---------------------------------------------------------------- 화면
#[derive(Default)]
struct Read(Mutex<Option<(Instant, Value)>>);

/// {claude: {on, name}, …}. 이 컴퓨터에 있는 AI 만. 늘 켜진 것으로 두기로 한 사람(ai_hook_fixed)에게는 보이지 않는다.
pub fn state(app: &A) -> Value {
    if truthy(&conf::get()["ai_hook_fixed"]) {
        return json!({});
    }
    let kept = app.of::<Read>();
    let mut kept = kept.0.lock();
    if let Some((_, v)) = kept.as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
        return v.clone();
    }
    let here = TOOLS.iter().filter(|t| engines::get(t.id).is_some_and(|e| e.place().is_some()));
    let v: Map<String, Value> = here.map(|t| (t.id.into(), json!({"on": load(&t.file()).is_ok_and(|v| hooked(&v)), "name": t.name}))).collect();
    kept.insert((Instant::now(), Value::Object(v))).1.clone()
}

fn turn(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(on) = d["on"].as_bool() else { return bad(400, "on 은 true 나 false 여야 해요.") };
    let Some(t) = TOOLS.iter().find(|t| d["app"] == t.id) else { return bad(400, "지원하지 않는 CLI예요.") };
    if on && !knows(t) {
        return bad(409, "Claude Code 를 새 판으로 바꾼 뒤 켜 주세요.");
    }
    let me = std::env::current_exe().map_err(|e| Bad::new(500, e.to_string()))?;
    if let Err(e) = put(t, on, &me) {
        note!("{} 의 설정을 고치지 못했어요: {e}", t.name);
        return bad(500, "그 AI 의 설정 파일을 고치지 못했어요.");
    }
    *app.of::<Read>().0.lock() = None;
    app.store.changed();
    Ok(crate::notice::now_state(app).into())
}

fn routes(r: &mut Router) {
    r.post("/notify/ai_hook", turn);
}

#[cfg(test)]
mod tests;

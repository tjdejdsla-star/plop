//! 이 PC 에 열려 있는 AI 세션 현황(server/sessions.py). AI 를 쓰지 않고 이미 있는 기록만 읽는다.
//!
//! Claude Code 가 세션마다 남기는 `~/.claude/sessions/<번호>.json` 만 본다. 같은 폴더의 `.key` 파일은 비밀이라 열지 않는다.
use crate::os;
use crate::prelude::*;
use std::path::{Path, PathBuf};

const MOST: usize = 200;
const SHOWN: usize = 30;
const BIG: u64 = 64 * 1024;

fn folder() -> PathBuf {
    let set = conf::get()["sessions"]["dir"].as_str().map(String::from).or_else(|| std::env::var("PLOP_SESSIONS_DIR").ok());
    set.filter(|s| !s.is_empty()).map(|s| conf::expand(&s)).unwrap_or_else(|| conf::home().join(".claude").join("sessions"))
}

/// 일하던 폴더를 사람이 알아볼 짧은 이름으로. 작업용 갈래(worktrees)는 원래 프로젝트 이름으로.
fn place(cwd: &str) -> String {
    let cwd = cwd.replace('\\', "/");
    let cwd = cwd.trim_end_matches('/');
    if let Some((project, _)) = cwd.split_once("/.claude/worktrees/") {
        return project.rsplit('/').next().unwrap_or("").into();
    }
    if cwd.contains("/scratch-") {
        return "임시 작업 자리".into();
    }
    if !cwd.is_empty() && Path::new(cwd) == Path::new(&conf::home().to_string_lossy().replace('\\', "/")) {
        return "홈 폴더".into();
    }
    cwd.rsplit('/').next().unwrap_or("").into()
}

/// 기록 하나를 화면의 줄로. 끝난 세션이 남긴 기록이면 None.
fn row(s: &Value, at: f64) -> Option<Value> {
    let pid = s["pid"].as_u64().and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0 && os::started(*p).is_some())?;
    let ago = |ms: f64| (ms > 0.0).then(|| (at - ms / 1000.0).max(0.0) as i64);
    let moved = ["statusUpdatedAt", "updatedAt", "startedAt"].iter().map(|k| num(&s[*k])).find(|t| *t > 0.0).unwrap_or(0.0);
    let state = match st(&s["status"]).to_lowercase().as_str() {
        "busy" | "running" | "working" => "busy",
        "waiting" | "blocked" | "needs_input" => "wait",
        _ => "idle",
    };
    let app = match st(&s["entrypoint"]) {
        "claude-desktop" => "Claude 앱",
        "cli" | "sdk-cli" => "터미널",
        _ => "Claude Code",
    };
    let at_place = place(st(&s["cwd"]));
    let name = [st(&s["name"]), &at_place, "이름 없는 세션"].into_iter().find(|n| !n.is_empty()).map(|n| head(n, 80));
    let id = s["sessionId"].as_str().map(|i| head(i, 8)).unwrap_or_else(|| pid.to_string());
    Some(
        json!({"id": id, "name": name, "where": at_place, "state": state, "moved": ago(moved), "started": ago(num(&s["startedAt"])), "app": app, "engine": "claude"}),
    )
}

fn items(dir: &Path, at: f64) -> Vec<Value> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")).take(MOST);
    let small = files.filter(|f| f.metadata().is_ok_and(|m| m.len() <= BIG));
    let mut out: Vec<Value> = small.filter_map(|f| row(&parse(&std::fs::read_to_string(f.path()).ok()?), at)).collect();
    let order = |x: &Value| ["wait", "busy", "idle"].iter().position(|s| x["state"] == *s);
    out.sort_by_key(|x| (order(x), x["moved"].as_i64().unwrap_or(i64::MAX)));
    out
}

fn ago(moved: &Value) -> String {
    match moved.as_i64() {
        None => String::new(),
        Some(s) if s < 90 => "방금".into(),
        Some(s) if s < 3600 => format!("{}분 전", s / 60),
        Some(s) if s < 86400 => format!("{}시간 전", s / 3600),
        Some(s) => format!("{}일 전", s / 86400),
    }
}

/// 글로 읽는 현황.
fn text(all: &[Value], count: impl Fn(&str) -> usize) -> String {
    if all.is_empty() {
        return "열려 있는 세션 없음".into();
    }
    let turn = if count("wait") > 0 { format!(", 내 차례 {}개", count("wait")) } else { String::new() };
    let mut lines = vec![format!("열려 있는 세션 {}개 (일하는 중 {}개{turn}, 쉬는 중 {}개)", all.len(), count("busy"), count("idle"))];
    lines.extend(all.iter().take(12).map(|x| {
        let word = [("busy", "일하는 중"), ("wait", "내 차례"), ("idle", "쉬는 중")].iter().find(|(s, _)| x["state"] == *s).map_or("", |(_, w)| w);
        format!("- {} [{}] {word} · {}", st(&x["name"]), st(&x["where"]), ago(&x["moved"]))
    }));
    if all.len() > 12 {
        lines.push(format!("- 그 밖에 {}개", all.len() - 12));
    }
    lines.join("\n")
}

fn count<'a>(all: &'a [Value]) -> impl Fn(&str) -> usize + 'a {
    |s| all.iter().filter(|x| x["state"] == s).count()
}

fn hidden() -> bool {
    conf::get()["sessions"]["show"] == false
}

/// 현황 글에 넣을 몇 줄. 보지 않기로 했으면 None.
pub fn told() -> Option<String> {
    let all = (!hidden()).then(|| items(&folder(), now()))?;
    Some(text(&all, count(&all)))
}

fn list(_: &A, _: &Rq) -> Res {
    if hidden() {
        return Ok(json!({"ok": true, "off": true, "total": 0, "items": []}).into());
    }
    let all = items(&folder(), now());
    let count = count(&all);
    let mut line = if all.is_empty() { "열려 있는 세션 없음".to_string() } else { format!("세션 {}개", all.len()) };
    for (state, word) in [("busy", "일하는 중"), ("wait", "내 차례")] {
        if count(state) > 0 {
            line += &format!(" · {word} {}개", count(state));
        }
    }
    let said = text(&all, &count);
    let (total, busy, wait, idle) = (all.len(), count("busy"), count("wait"), count("idle"));
    Ok(json!({"ok": true, "total": total, "busy": busy, "wait": wait, "idle": idle, "line": line, "text": said, "items": &all[..total.min(SHOWN)]}).into())
}

pub const PIECE: Piece = Piece { name: "sessions", routes: |r| r.get("/sessions", list), ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sessions_that_are_still_running_are_listed() {
        let dir = crate::temp::folder("sessions");
        let write = |name: &str, v: Value| std::fs::write(dir.join(name), v.to_string()).unwrap();
        let (me, at) = (std::process::id(), now());
        write(
            "1.json",
            json!({"pid": me, "sessionId": "abcdefgh-1", "cwd": "C:\\work\\blog\\.claude\\worktrees\\x", "status": "busy", "updatedAt": (at - 120.0) * 1000.0}),
        );
        write("2.json", json!({"pid": me, "name": "묻는 세션", "cwd": "/work/shop/", "status": "waiting", "entrypoint": "cli"}));
        write("3.json", json!({"pid": 4_000_000_000u32, "status": "busy"}));
        write("4.key", json!({"pid": me}));
        std::fs::write(dir.join("5.json"), "{").unwrap();
        let got = items(&dir, at);
        let seen: Vec<_> = got.iter().map(|x| (st(&x["name"]), st(&x["where"]), st(&x["state"]), st(&x["app"]))).collect();
        assert_eq!(seen, [("묻는 세션", "shop", "wait", "터미널"), ("blog", "blog", "busy", "Claude Code")]);
        assert_eq!(st(&got[1]["id"]), "abcdefgh");
        assert!((119..=120).contains(&int(&got[1]["moved"])), "소수 끝자리만큼은 덜 셀 수 있다");
        assert_eq!(
            text(&got, |s| got.iter().filter(|x| x["state"] == s).count()).lines().next(),
            Some("열려 있는 세션 2개 (일하는 중 1개, 내 차례 1개, 쉬는 중 0개)")
        );
    }
}

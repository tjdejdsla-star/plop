//! agent-desktop 이 화면을 읽을 때 스스로 적어 둔 표. @s1abc:e5 가 어느 앱의 무슨 단추인지 여기에 있다.
//! 표의 단추가 그사이 달라졌으면 agent-desktop 이 누르지 않는다.
use super::super::glob::glob;
use super::name::Button;
use crate::conf;
use serde_json::Value;
use std::path::PathBuf;

/// 한 번에 훑어볼 자리 수
const MOST: usize = 2000;

/// 표가 있는 폴더.
pub fn at() -> PathBuf {
    conf::home().join(".agent-desktop")
}

/// 이 ref 가 가리키는 단추. 표에 없으면 None.
pub fn find(r: &str) -> Option<Button> {
    let (sid, n) = r.strip_prefix('@')?.split_once(':')?;
    let number = n.strip_prefix('e').is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
    if sid.is_empty() || !number || !sid.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let first = at().join("snapshots").join(sid).join("refmap.json");
    let rest = || glob(&at().join("sessions/*/**").join(sid).join("refmap.json"), MOST);
    std::iter::once(first).chain(std::iter::once_with(rest).flatten()).find_map(|p| row(&p, &format!("@{n}")))
}

fn row(path: &std::path::Path, key: &str) -> Option<Button> {
    let all: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let rows = all["inner"].as_object()?;
    let it = rows.get(key)?.as_object()?;
    let text = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let beside = |r: &&Value| r.get("source_window_id") == it.get("source_window_id") && r["role"] != "menuitem";
    let near = rows.values().filter(beside).filter_map(|r| r["name"].as_str()).map(str::to_string).collect();
    Some(Button { app: text("source_app"), window: text("source_window_title"), role: text("role"), name: text("name"), near })
}

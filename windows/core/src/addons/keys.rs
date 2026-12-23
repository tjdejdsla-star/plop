//! 찾기 창에 더하는 명령과 단축키. addon.json 의 "palette": true 또는 {"say", "key"}.
//! 키 이름은 화면과 약속한 꼴("cmd+shift+m")로 적는다. 윈도우에서 cmd 는 Ctrl 이다.
use super::book::{self, Addon};
use crate::prelude::*;

const MODS: [&str; 4] = ["cmd", "ctrl", "alt", "shift"];
const NAMES: [(&str, &str); 7] = [("command", "cmd"), ("control", "ctrl"), ("option", "alt"), ("opt", "alt"), ("win", ""), ("⌘", "cmd"), ("⌃", "ctrl")];
const MORE: [&str; 5] = ["comma", "period", "slash", "semicolon", "quote"];

/// "Cmd+Shift+m" → "cmd+shift+m". Ctrl 이 없거나 모르는 키면 None.
fn read(key: &str) -> Option<String> {
    let text = key.trim().to_lowercase();
    let parts: Vec<&str> = text
        .split(|c: char| c == '+' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(|p| NAMES.iter().find(|(k, _)| *k == p).map_or(p, |(_, to)| to))
        .collect();
    let (last, mods) = parts.split_last()?;
    let mut sorted: Vec<&str> = MODS.into_iter().filter(|m| mods.contains(m)).collect();
    let known = last.len() == 1 && last.chars().all(|c| c.is_ascii_alphanumeric()) || MORE.contains(last) || function(last);
    if sorted.len() != mods.len() || !mods.iter().any(|m| *m == "cmd" || *m == "ctrl") || !known {
        return None;
    }
    sorted.push(last);
    Some(sorted.join("+"))
}

fn function(key: &str) -> bool {
    key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| (1..=12).contains(&n) && key.len() <= 3)
}

/// plop 이 쓰는 키면 None.
fn free(key: &str, taken: &[String]) -> Option<String> {
    read(key).filter(|k| !taken.contains(k))
}

/// 앱에서 온 칸을 다듬는다.
pub fn shape(d: &Value) -> Result<Value, Bad> {
    if !truthy(d) {
        return Ok(Value::Null);
    }
    let (key, taken) = (st(&d["key"]), crate::threads::menu::reserved());
    if !key.is_empty() && free(key, &taken).is_none() {
        return bad(400, pc!("그 단축키는 쓸 수 없어요. Ctrl 이나 Alt 를 함께 누르는 키로, plop 이 쓰는 키는 빼고 골라 주세요."));
    }
    Ok(json!({"say": head(&one_line(st(&d["say"])), 40), "key": free(key, &taken).unwrap_or_default()}))
}

/// 이 기능이 찾기 창에 더하는 명령. 없으면 Null.
pub fn of(a: &Addon) -> Value {
    let raw = &a.conf["palette"];
    if !truthy(raw) || a.error.is_some() {
        return Value::Null;
    }
    let say = Some(head(&one_line(st(&raw["say"])), 40)).filter(|s| !s.is_empty()).unwrap_or_else(|| a.name.clone());
    json!({"id": format!("addon:{}", a.id), "say": say, "key": free(st(&raw["key"]), &crate::threads::menu::reserved()).unwrap_or_default()})
}

/// 내 기능이 더한 명령들과, 단축키마다 그 주인. 같은 키는 먼저 적은 기능만 갖는다.
pub fn palette(s: &Store) -> (Vec<Value>, Value) {
    let (mut items, mut owners) = (vec![], json!({}));
    for a in book::load(s) {
        let mut p = of(&a);
        if p.is_null() {
            continue;
        }
        p["kind"] = json!("addon");
        p["addon"] = json!(a.id);
        p["on"] = json!(a.on(s));
        p["call"] = json!({"path": format!("/addons/{}/run", a.id), "body": {}});
        let key = st(&p["key"]).to_string();
        if !key.is_empty() {
            if let Some(owner) = owners.get(&key).cloned() {
                p["key_taken"] = owner;
                p["key"] = json!("");
            } else {
                owners[&key] = p["id"].clone();
            }
        }
        items.push(p);
    }
    (items, owners)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_needs_ctrl_and_a_known_letter() {
        assert_eq!(read("Cmd+Shift+m").as_deref(), Some("cmd+shift+m"));
        assert_eq!(read("shift+control+F5").as_deref(), Some("ctrl+shift+f5"));
        for no in ["m", "shift+m", "cmd+", "cmd+cmd+m", "cmd+f13", "cmd+ㅁ", "win+m", ""] {
            assert_eq!(read(no), None, "{no}");
        }
    }
}

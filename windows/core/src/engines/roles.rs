//! 새로 찾은 AI 를 맡을 일에 더한다(server/detect.py 의 _sync_roles).
//! 한 번 더한 AI 는 사용자가 빼도 다시 넣지 않는다(저장소의 "detect"). 처음 켠 때는 있는 AI 만으로 역할을 짠다.
use super::link::{self, engine_name};
use super::{get, Auth};
use crate::app::A;
use crate::conf;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const LOCAL: &str = "local";
type Refs = Vec<(&'static str, Vec<(String, String)>)>;

/// 있는 AI 를 역할마다 모두 넣는다. 누가 먼저 맡을지는 그때그때 표가 정하고(대화는 cards.json 의 talk, 일은 능력 카드),
/// 이 차례는 "정한 순서"로 바꿨거나 어느 AI 든 비슷할 때만 쓰인다. 내 컴퓨터의 AI 는 느려서 늘 맨 뒤이고, 다른 AI 가 있으면 일은 맡지 않는다.
fn roles_for(found: &BTreeSet<String>) -> Refs {
    let here = |names: &[&str]| -> Vec<(String, String)> { names.iter().filter(|n| found.contains(**n)).map(|n| (n.to_string(), String::new())).collect() };
    let mut work = here(&["claude", "gemini", "codex"]);
    if work.is_empty() {
        work = here(&[LOCAL]);
    }
    let mut quick = here(&["claude", "gemini", "codex", LOCAL]);
    for (_, model) in quick.iter_mut().filter(|(name, _)| name == "claude") {
        *model = "sonnet".into(); // 계획과 대화는 가벼운 모델로
    }
    vec![("plan", quick.clone()), ("talk", quick), ("work", work)]
}

fn engines_of(refs: &Value) -> BTreeSet<String> {
    refs.as_array().into_iter().flatten().map(|r| st(&r["engine"]).to_string()).collect()
}

/// 지금 역할에 새 AI 를 뒤에 더한다(내 컴퓨터의 AI 보다는 앞에). 바뀐 것이 없으면 None.
fn merged(cur: &Value, add: &BTreeSet<String>) -> Option<Value> {
    let mut found = add.clone();
    found.extend(cur.as_object().into_iter().flatten().flat_map(|(_, refs)| engines_of(refs)));
    let mut new = cur.clone();
    for (role, refs) in roles_for(&found) {
        let have = engines_of(&new[role]);
        for (engine, model) in refs.into_iter().filter(|(e, _)| add.contains(e) && !have.contains(e)) {
            if let Some(list) = new[role].as_array_mut() {
                let at = list.iter().rposition(|r| r["engine"] != LOCAL).map_or(0, |last| last + 1);
                list.insert(at, json!({"engine": engine, "model": model}));
            }
        }
    }
    (new != *cur).then_some(new)
}

/// 일부러 내 컴퓨터 AI 만 쓰게 정해 둔 설정인가. 그런 사람에게 구독 AI 를 저절로 붙이지 않는다.
fn local_only(roles: &Value) -> bool {
    let names: BTreeSet<String> = roles.as_object().into_iter().flatten().flat_map(|(_, r)| engines_of(r)).collect();
    !names.is_empty() && names.iter().all(|n| get(n).is_some_and(|e| e.auth() == Auth::Local))
}

/// 시험이나 사본(임시 폴더)은 이 PC 에 깔린 진짜 AI 를 역할에 더하지 않는다.
fn asleep() -> bool {
    let c = conf::get();
    let off = c["detect"]["on"] == false || c["detect"]["roles"] == false;
    off || conf::data().starts_with(std::env::temp_dir()) && std::env::var("PLOP_DETECT_ROLES").as_deref() != Ok("1")
}

/// 처음 "바로 씀"이 된 AI 를 역할에 더하고, 더했으면 화면에 보일 한 줄.
pub fn add_new(app: &A, tools: &[Value]) -> Option<String> {
    if asleep() {
        return None;
    }
    let ready: BTreeSet<String> = tools.iter().filter(|t| t["state"] == "ready").map(|t| engine_name(st(&t["id"]))).collect();
    let kept = app.store.get("detect")["seen"].clone();
    let roles = conf::get()["roles"].clone();
    let first = !kept.is_array() && !conf::written("roles");
    let mut seen: BTreeSet<String> = match kept.as_array() {
        Some(list) => list.iter().map(|n| st(n).to_string()).collect(),
        None if first => BTreeSet::new(),
        None => roles.as_object().into_iter().flatten().flat_map(|(_, r)| engines_of(r)).collect(),
    };
    let add: BTreeSet<String> = ready.difference(&seen).cloned().collect();
    if add.is_empty() || local_only(&roles) {
        return None;
    }
    let next = if first { Some(fresh(&add)) } else { merged(&roles, &add) };
    if let Some(next) = &next {
        if let Err(e) = conf::save(json!({"roles": next})) {
            crate::note!("찾은 AI 를 역할에 추가하지 못했어요: {e}");
            return None;
        }
    }
    seen.extend(add.iter().cloned());
    app.store.set("detect", json!({"seen": seen}));
    let names: Vec<&str> = add.iter().map(|n| link::maker(n).map(|m| m.name).unwrap_or(if n == LOCAL { "로컬" } else { n })).collect();
    next.map(|_| format!("{} 를 찾아 맡을 일에 더했어요.", names.join(", ")))
}

/// 처음 켠 때의 역할: 지금 있는 것만.
fn fresh(found: &BTreeSet<String>) -> Value {
    let list = |refs: Vec<(String, String)>| -> Value { refs.into_iter().map(|(e, m)| json!({"engine": e, "model": m})).collect() };
    Value::Object(roles_for(found).into_iter().map(|(r, refs)| (r.to_string(), list(refs))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_new_ai_joins_behind_the_old_ones() {
        let cur = json!({"plan": [{"engine": "claude", "model": "sonnet"}, {"engine": "local", "model": ""}], "talk": [{"engine": "claude", "model": "opus"}], "work": [{"engine": "claude", "model": ""}]});
        let new = merged(&cur, &set(&["codex"])).unwrap();
        let codex = json!({"engine": "codex", "model": ""});
        assert_eq!(new["work"], json!([{"engine": "claude", "model": ""}, codex]));
        assert_eq!(new["talk"], json!([{"engine": "claude", "model": "opus"}, codex]));
        assert_eq!(new["plan"], json!([{"engine": "claude", "model": "sonnet"}, codex, {"engine": "local", "model": ""}]), "내 컴퓨터의 AI 는 맨 뒤");
        assert!(merged(&cur, &set(&["claude"])).is_none());
    }

    #[test]
    fn only_what_is_here_gets_a_role_at_first() {
        let names = |found: &[&str], role: &str| fresh(&set(found))[role].as_array().unwrap().iter().map(|r| st(&r["engine"]).to_string()).collect::<Vec<_>>();
        assert_eq!((names(&["codex"], "talk"), names(&["codex"], "work")), (vec!["codex".to_string()], vec!["codex".to_string()]));
        assert_eq!(names(&["codex", "local", "gemini"], "plan"), ["gemini", "codex", "local"], "하나가 쉬어도 다른 AI 가 답한다");
        assert_eq!(names(&["codex", "local", "gemini"], "work"), ["gemini", "codex"]);
        assert_eq!(names(&["local"], "work"), ["local"]);
    }
}

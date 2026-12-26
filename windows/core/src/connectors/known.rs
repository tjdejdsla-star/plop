//! AI 마다 무엇이 이어져 있는지. `claude mcp list` 의 이름으로 알고, 도구의 진짜 이름은 AI 가 켜질 때 알려 준 것으로 고친다.
use super::{Kind, KINDS};
use crate::permissions::services;
use crate::prelude::*;

const KEY: &str = "connectors";
/// 이름만 알 때 쓰는, 널리 알려진 도구 이름. 진짜 이름을 들으면 그것으로 바꾼다.
const USUAL: [(&str, &[&str]); 5] = [
    (
        "calendar",
        &["list_events", "search_events", "get_event", "list_calendars", "suggest_time", "create_event", "update_event", "respond_to_event", "delete_event"],
    ),
    (
        "mail",
        &[
            "search_threads",
            "get_thread",
            "get_message",
            "list_labels",
            "list_drafts",
            "get_draft",
            "download_gmail_attachment",
            "create_draft",
            "update_draft",
            "create_label",
            "send_message",
            "forward",
        ],
    ),
    (
        "drive",
        &[
            "search_files",
            "read_file_content",
            "get_file_metadata",
            "list_recent_files",
            "download_file_content",
            "create_file",
            "update_file",
            "copy_file",
            "share_file",
            "trash_file",
        ],
    ),
    (
        "linear",
        &["list_issues", "get_issue", "list_my_issues", "list_comments", "list_teams", "list_projects", "list_issue_statuses", "get_user", "search_issues"],
    ),
    ("jira", &["searchJiraIssuesUsingJql", "getJiraIssue", "getAccessibleAtlassianResources", "lookupJiraAccountId", "getVisibleJiraProjects"]),
];

/// 알아 둔 것: {"at", "error", "engines": {"claude": {"calendar": {"tools": […], "real": true}}}}
fn load(s: &Store) -> Value {
    let v = s.get(KEY);
    if v.is_object() {
        v
    } else {
        json!({})
    }
}

/// 마지막으로 알아본 때. 알아본 적이 없으면 0.
pub fn at(s: &Store) -> f64 {
    num(&load(s)["at"])
}

pub fn error(s: &Store) -> Value {
    load(s)["error"].clone()
}

/// 사용자가 쓰지 않기로 한 연결인가.
pub fn paused(kind: &str) -> bool {
    conf::get()["connectors"]["off"].as_array().is_some_and(|l| l.iter().any(|k| k == kind))
}

/// 그 AI 가 가진 이 연결의 도구. 설정에 손으로 적은 것이 앞선다.
fn tools_of(s: &Store, engine: &str, kind: &str) -> Vec<String> {
    let by_hand = &conf::get()["connectors"]["engines"][engine][kind]["tools"];
    let names = if by_hand.is_array() { by_hand.clone() } else { load(s)["engines"][engine][kind]["tools"].clone() };
    names.as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect()
}

/// 이 연결을 가진 AI. 꺼 둔 연결도 센다. 도구의 진짜 이름을 모두 들은 AI 가 먼저다.
pub fn having(s: &Store, kind: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for from in [&conf::get()["connectors"]["engines"], &load(s)["engines"]] {
        names.extend(from.as_object().into_iter().flatten().map(|(name, _)| name.clone()).filter(|n| !names.contains(n)).collect::<Vec<_>>());
    }
    names.retain(|n| !tools_of(s, n, kind).is_empty());
    let seen = load(s);
    names.sort_by_key(|n| seen["engines"][n][kind]["real"] == false);
    names
}

/// 이 연결을 쓸 수 있는 AI.
pub fn holders(s: &Store, kind: &str) -> Vec<String> {
    if paused(kind) {
        vec![]
    } else {
        having(s, kind)
    }
}

/// 그 AI 에서 이 연결을 보기만 하는 도구.
pub fn readers(s: &Store, kind: &str, engine: &str) -> Vec<String> {
    if paused(kind) {
        return vec![];
    }
    tools_of(s, engine, kind).into_iter().filter(|t| services::reads(t)).collect()
}

/// 화면에 보일 할 수 있는 것.
pub fn can(s: &Store, k: &Kind, engine: &str) -> Vec<&'static str> {
    let tools = tools_of(s, engine, k.id);
    let mut out = vec![];
    out.extend(tools.iter().any(|t| services::reads(t)).then_some(k.can_read));
    out.extend(tools.iter().any(|t| services::writes(t)).then_some(k.can_write));
    out
}

/// 이번에 연 도구가 든 서버 말고 Claude 에 달린 것. 막아 두지 않으면 그 도구 설명까지 물을 때마다 간다.
pub fn others(s: &Store, open: &[String]) -> Vec<String> {
    let server = |t: &str| t.split("__").nth(1).unwrap_or("").to_string();
    let open: Vec<String> = open.iter().map(|t| server(t)).collect();
    let seen = load(s)["seen"].clone();
    let ids = seen.as_array().into_iter().flatten().filter_map(Value::as_str).map(server_id);
    ids.filter(|id| !open.contains(id)).map(|id| format!("mcp__{id}")).collect()
}

/// 목록의 이름 → 도구 이름에 들어가는 꼴. "claude.ai Google Calendar" → "claude_ai_Google_Calendar"
fn server_id(name: &str) -> String {
    name.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

/// 이 도구가 어느 연결의 것인가. 도구 이름만 비슷한 다른 연결은 아니다.
fn id_of(tool: &str) -> Option<&'static str> {
    if let Some(label) = services::of_server(tool) {
        return KINDS.iter().find(|k| k.label == label).map(|k| k.id);
    }
    let server = tool.split("__").nth(1).unwrap_or("").to_lowercase();
    [("linear", "linear"), ("atlassian", "jira"), ("jira", "jira")].into_iter().find(|(word, _)| server.contains(word)).map(|(_, id)| id)
}

fn save(s: &Store, change: impl FnOnce(&mut Value)) {
    let _one = s.lock();
    let before = load(s);
    let mut now = before.clone();
    change(&mut now);
    if now != before {
        s.set(KEY, now);
        s.changed();
    }
}

/// `claude mcp list` 를 읽었다: (이름, 상태). 이어진 것만 남기고, 진짜 이름을 들은 도구는 그대로 둔다.
pub fn listed(s: &Store, got: Result<&[(String, &'static str)], &'static str>) {
    save(s, |all| {
        all["at"] = json!(now() as i64);
        all["error"] = json!(got.err());
        let Ok(rows) = got else { return };
        all["seen"] = json!(rows.iter().map(|(n, _)| n).take(200).collect::<Vec<_>>());
        let mut found = Map::new();
        for (name, _) in rows.iter().filter(|(_, state)| *state == "ready") {
            let id = server_id(name);
            let Some(kind) = id_of(&format!("mcp__{id}__x")) else { continue };
            let mine = format!("mcp__{id}__");
            let heard: Vec<Value> = {
                let was = &all["engines"]["claude"][kind];
                was["tools"].as_array().into_iter().flatten().filter(|t| was["real"] == true && st(t).starts_with(&mine)).cloned().collect()
            };
            let real = !heard.is_empty();
            let usual = USUAL.iter().find(|(k, _)| *k == kind).map(|(_, t)| *t).unwrap_or_default();
            let names = if real { heard } else { usual.iter().map(|t| json!(format!("{mine}{t}"))).collect() };
            let one = found.entry(kind).or_insert(json!({"tools": [], "real": true}));
            one["real"] = json!(real && one["real"] == true);
            one["tools"].as_array_mut().expect("바로 위에서 만든 목록").extend(names);
        }
        all["engines"]["claude"] = Value::Object(found);
    });
}

/// AI 가 켜지며 알려 준 도구 이름 모두와, 로그인이 풀린 서버(shut). 짐작해 둔 이름을 진짜 이름으로 바꾼다.
/// 아직 이어지는 중인 연결은 없을 수 있어, 없다고 지우지는 않는다. 로그인이 풀렸다고 한 것만 지운다.
pub fn met(s: &Store, engine: &str, tools: &[String], shut: &[String]) {
    let mut found: Map<String, Value> = Map::new();
    for t in tools {
        if let Some(kind) = id_of(t) {
            found.entry(kind).or_insert(json!([])).as_array_mut().expect("바로 위에서 만든 목록").push(json!(t));
        }
    }
    if found.is_empty() && shut.is_empty() {
        return;
    }
    let shut: Vec<String> = shut.iter().map(|n| format!("mcp__{}__", server_id(n))).collect();
    save(s, |all| {
        if let Some(kinds) = all.get_mut("engines").and_then(|e| e.get_mut(engine)).and_then(Value::as_object_mut) {
            kinds.values_mut().filter_map(|k| k["tools"].as_array_mut()).for_each(|l| l.retain(|t| !shut.iter().any(|n| st(t).starts_with(n))));
            kinds.retain(|_, k| k["tools"].as_array().is_some_and(|l| !l.is_empty()));
        }
        for (kind, names) in found {
            let server = |t: &Value| st(t).split("__").nth(1).unwrap_or("").to_string();
            let heard: Vec<String> = names.as_array().into_iter().flatten().map(server).collect();
            let was = all["engines"][engine][&kind]["tools"].as_array().cloned().unwrap_or_default();
            let mut list: Vec<Value> = was.into_iter().filter(|t| !heard.contains(&server(t))).collect();
            let real = list.is_empty() || all["engines"][engine][&kind]["real"] == true;
            list.extend(names.as_array().cloned().unwrap_or_default());
            all["engines"][engine][&kind] = json!({"tools": list, "real": real});
        }
    });
}

/// 옛 plop 이 알아 둔 것(connectors.json)을 이어받는다. 이것이 없으면 자리를 바꾼 뒤 처음 물은 일정에 아직 모른다고 답하게 된다.
pub fn brought(s: &Store, old: &Value) {
    let mut engines = json!({});
    for (engine, kinds) in old["engines"].as_object().into_iter().flatten() {
        for (kind, one) in kinds.as_object().into_iter().flatten().filter(|(k, _)| super::find(k).is_some()) {
            let tools: Vec<&str> = one["tools"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|t| t.starts_with("mcp__")).collect();
            if !tools.is_empty() {
                engines[engine][kind] = json!({"tools": tools, "real": one["from"] == "tools"});
            }
        }
    }
    if num(&old["at"]) > 0.0 && engines != json!({}) {
        s.set(KEY, json!({"at": old["at"], "error": null, "seen": old["seen"], "engines": engines}));
    }
}

/// AI 가 부른 도구 하나. 켜질 때 아직 이어지는 중이던 연결의 진짜 이름은 이것으로 안다.
pub fn used(s: &Store, engine: &str, tool: &str) {
    let Some(kind) = id_of(tool).filter(|_| tool.starts_with("mcp__")) else { return };
    if tools_of(s, engine, kind).iter().any(|t| t == tool) {
        return;
    }
    save(s, |all| {
        let one = &mut all["engines"][engine][kind];
        let mut tools = one["tools"].as_array().cloned().unwrap_or_default();
        tools.push(json!(tool));
        *one = json!({"tools": tools, "real": one["real"] == true});
        if num(&all["at"]) == 0.0 {
            all["at"] = json!(now() as i64);
        }
    });
}

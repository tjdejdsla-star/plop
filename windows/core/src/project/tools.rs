//! 이 프로젝트의 일에 늘 붙이거나 뺄 도구와 연결, 그리고 프로젝트를 한눈에 보는 한 장(server/projhome.py 의 tools_list·set_tools·bot).
use super::{fit, folders, rules};
use crate::prelude::*;
use crate::{addons, engines, memory, schedule};

const BY_ITSELF: &str = "일에 맞게 저절로 붙여요";

fn names(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().map(st).collect()
}

fn list(s: &Store, name: &str) -> Value {
    let mine = rules::own(name);
    let (on, off) = (names(&mine["tools"]), names(&mine["tools_off"]));
    let state = |n: &str| {
        if on.contains(&n) {
            "on"
        } else if off.contains(&n) {
            "off"
        } else {
            "auto"
        }
    };
    let items: Vec<Value> = addons::tools(s).into_iter().map(|(n, say)| json!({"state": state(&n), "name": n, "kind": "kit", "say": head(&say, 80)})).collect();
    let picked = mine["mcp"].as_array().map(|_| names(&mine["mcp"]));
    let link = |n: &String| match &picked {
        None => "auto",
        Some(p) if p.contains(&n.as_str()) => "on",
        _ => "off",
    };
    let links: Vec<Value> = engines::servers(&conf::work_dir()).keys().map(|n| json!({"name": n, "state": link(n)})).collect();
    let kept = items.iter().chain(&links).filter(|x| x["state"] == "on").count();
    let say = if kept > 0 { format!("이 프로젝트 일에 늘 붙이는 것 {kept}개") } else { BY_ITSELF.into() };
    json!({"items": items, "mcp": links, "say": say})
}

pub fn show(app: &A, rq: &Rq) -> Res {
    Ok(list(&app.store, &rules::named(rq.s(0))).into())
}

pub fn set(app: &A, rq: &Rq) -> Res {
    let (name, d) = (rules::named(rq.s(0)), rq.json()?);
    let sent: Map<String, Value> = ["tools", "tools_off", "mcp"].iter().filter_map(|k| Some((k.to_string(), d.get(k)?.clone()))).collect();
    let patch = fit::strict(&Value::Object(sent)).map_err(|why| Bad::new(400, why))?;
    let mut whole = rules::own(&name);
    for (k, v) in patch.as_object().into_iter().flatten() {
        whole[k] = v.clone();
    }
    let off = names(&whole["tools_off"]);
    let both: Vec<&str> = names(&whole["tools"]).into_iter().filter(|n| off.contains(n)).take(3).collect();
    if !both.is_empty() {
        return bad(400, format!("같은 항목을 붙이기와 빼기에 함께 둘 수 없어요: {}", both.join(", ")));
    }
    rules::save(app, &name, &patch)?;
    Ok(list(&app.store, &name).into())
}

/// 이 프로젝트의 일에 붙일 연결. 고른 것이 없으면 그대로 둔다.
pub fn servers(app: &A, job: i64, mut all: Map<String, Value>) -> Map<String, Value> {
    let rule = app.store.job(job).and_then(|j| super::note::project(app, &j)).map(|n| rules::own(&n)["mcp"].clone());
    if let Some(Value::Array(want)) = rule {
        all.retain(|k, _| want.iter().any(|w| w == k));
    }
    all
}

/// 프로젝트가 기억하는 것, 맡아 둔 것, 쓰는 폴더를 한 장으로.
pub fn bot(app: &A, rq: &Rq) -> Res {
    let (s, name) = (&app.store, rules::named(rq.s(0)));
    let sheet = memory::project_text(s, &name);
    let lines: Vec<&str> = sheet.lines().filter(|l| l.trim_start().starts_with(['-', '*'])).collect();
    let threads: Vec<i64> = s.q("SELECT id FROM threads WHERE project=? AND state!='hidden'", [&name]).iter().map(|r| r.i("id")).collect();
    let ours = |c: &Value| c["project"] == json!(name) || c["thread"].as_i64().is_some_and(|t| threads.contains(&t));
    let booked: Vec<Value> = schedule::cards(s).into_iter().filter(ours).collect();
    let dirs = folders::here(s, &name);
    let mine = rules::own(&name);
    let chosen = truthy(&mine["tools"]) || mine["mcp"].is_array();
    let tools = if chosen { list(s, &name)["say"].clone() } else { json!(BY_ITSELF) };
    let counted = [(lines.len(), "기억", "줄"), (booked.len(), "맡아 둔 자동화", "개"), (dirs.len(), "폴더", "곳")];
    let parts: Vec<String> = counted.iter().filter(|c| c.0 > 0).map(|(n, what, unit)| format!("{what} {n}{unit}")).collect();
    let say = if parts.is_empty() { "아직 맡겨 둔 것이 없어요".into() } else { parts.join(" · ") };
    Ok(json!({
        "name": name, "memory": {"lines": lines.len(), "head": lines.iter().take(8).copied().collect::<Vec<_>>().join("\n")},
        "folders": dirs, "tools": tools, "schedules": booked, "threads": threads.len(), "say": say,
    })
    .into())
}

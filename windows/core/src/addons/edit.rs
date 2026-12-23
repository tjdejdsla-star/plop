//! 말 한 줄로 고치기: "평일 아침 8시로 바꿔 줘". 바로 고치고 무엇을 바꿨는지 알려 주며, 한 번 되돌릴 수 있다.
//! 명령이 있는 기능은 앱에서 고칠 수 없어 보통 일로 맡긴다.
use super::book::{self, Addon, LINKS};
use super::{desk, plan, run};
use crate::prelude::*;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(110);
const TEXT: usize = 1500;

fn before(id: &str) -> String {
    format!("addon_prev:{id}")
}

/// 묻는 길을 받는 것은 시험에서 진짜 AI 를 부르지 않게 하려는 것이다.
pub fn edit(app: &A, id: &str, text: &str, ask: &dyn Fn(&str) -> Result<String, String>) -> Result<Value, Bad> {
    let s = &app.store;
    let a = desk::must(s, id)?;
    let text = head(text.trim(), TEXT);
    if text.chars().count() < 2 {
        return bad(400, "어떻게 바꿀지 말해 주세요.");
    }
    if a.commands() || a.error.is_some() {
        return Ok(hand(app, &a, &text, ""));
    }
    let raw = ask(&prompt(&a, &text)).map_err(|why| Bad::new(409, why))?;
    let Some(raw) = run::object(&raw) else { return bad(409, "고치지 못했어요. 조금 다르게 말해 주세요.") };
    if truthy(&raw["pc"]) {
        return Ok(hand(app, &a, &text, st(&raw["pc"])));
    }
    let mut cells = json!({});
    for k in ["name", "when", "links", "ask"] {
        if truthy(&raw[k]) || (raw[k].is_array() && k != "name") {
            cells[k] = raw[k].clone();
        }
    }
    if let Some(p) = Some(st(&raw["prompt"]).trim()).filter(|p| !p.is_empty()) {
        cells["prompt"] = json!(a.retask(p));
    }
    let (mut conf, new) = desk::shape(&cells, Some(&a.conf))?;
    let about = head(&one_line(st(&raw["about"])), 200);
    if !about.is_empty() {
        conf["about"] = json!(about);
    }
    s.set(&before(id), json!({"conf": a.conf, "prompt": a.prompt, "at": now()}));
    put(&a, &conf, new.as_deref())?;
    s.changed();
    let did = head(&one_line(st(&raw["did"])), 200);
    let note = if did.is_empty() { "말씀대로 고쳤어요.".into() } else { did };
    Ok(json!({"addon": desk::must(s, id)?.public(app), "note": note, "undo": true}))
}

fn put(a: &Addon, conf: &Value, prompt: Option<&str>) -> Result<(), Bad> {
    book::write(&a.dir, conf, prompt).map_err(|e| Bad::new(500, format!("기능을 적지 못했어요: {e}")))
}

fn prompt(a: &Addon, text: &str) -> String {
    let c = &a.conf;
    let now = json!({"name": a.name, "about": c["about"], "prompt": a.task().0, "when": c["when"], "links": a.links(), "ask": a.asks()});
    let links = LINKS.map(|(k, name)| format!("{k}({name}, 연결 안 됨)")).join(", ");
    include_str!("edit.md").replace("{links}", &links).replace("{now}", &head(&now.to_string(), 6000)).replace("{text}", text)
}

fn hand(app: &A, a: &Addon, text: &str, why: &str) -> Value {
    let more = if why.is_empty() { String::new() } else { format!(" ({})", head(&one_line(why), 200)) };
    let place = a.dir.to_string_lossy();
    let job = plan::order(app, &format!("{} 고치기", a.name), &format!("내 기능 '{}'({place})를 이렇게 고쳐 줘: {}{more}", a.name, head(text, 600)), None);
    let note = pc!("명령으로 도는 기능이라 PC 에서 고치는 일로 맡겼어요. 다 고치면 알릴게요.");
    json!({"note": note, "job": job, "sent": true, "addon": a.public(app)})
}

/// 바로 앞의 고치기를 되돌린다.
pub fn undo(app: &A, id: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let (a, prev) = (book::get(s, id), s.get(&before(id)));
    let Some(a) = a.filter(|_| prev["conf"].is_object()) else { return bad(404, "되돌릴 것이 없어요.") };
    put(&a, &prev["conf"], prev["prompt"].as_str())?;
    s.del(&before(id));
    s.changed();
    Ok(json!({"addon": desk::must(s, id)?.public(app), "note": "되돌렸어요."}))
}

pub fn by_ai(app: &A, id: &str, text: &str) -> Result<Value, Bad> {
    edit(app, id, text, &|prompt| crate::engines::once(app, prompt, "", None, LIMIT).map(|o| o.text))
}

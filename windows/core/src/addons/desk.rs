//! 만들고 고치고 지우고 되살리기. 앱과 폰에서는 명령 없는 기능만 만들고 고친다.
//! 지운 기능은 addons/.trash/ 로 옮겨 30일 동안 되살릴 수 있다. 그 뒤에는 윈도우 휴지통으로 보낸다.
use super::book::{self, Addon, LINKS};
use super::{keys, when, Live};
use crate::os;
use crate::prelude::*;
use std::path::{Path, PathBuf};

/// 지운 기능 [{id, name, dir, at, on}]
const TRASH: &str = "addons_trash";
/// 명령을 돌리는 기능을 켤 때의 경고를 이미 본 것
const WARNED: &str = "addons_warned";
const KEEP: f64 = 30.0 * 86400.0;
const WARN: &str = pc!("외부에서 만든 기능이라 이 PC에서 명령을 실행해요 · 믿을 수 있는 곳에서 받은 것만 켜 주세요");
const CELLS: [&str; 7] = ["name", "prompt", "when", "ask", "links", "label", "palette"];
pub const NONE: &str = "그런 기능이 없어요";

/// 앱에서 온 칸을 다듬어 addon.json(과 지시)으로. base 가 있으면 온 칸만 바꾼다.
pub fn shape(d: &Value, base: Option<&Value>) -> Result<(Value, Option<String>), Bad> {
    let mut out = base.cloned().unwrap_or_else(|| json!({"when": {"at": ["08:00"]}}));
    let given = |k: &str| !d[k].is_null() || base.is_none() && (k == "name" || k == "prompt");
    if given("name") {
        let name = head(&one_line(st(&d["name"])), 40);
        if name.chars().count() < 2 {
            return bad(400, "이름을 두 글자 넘게 적어 주세요");
        }
        out["name"] = json!(name);
    }
    let mut prompt = None;
    if given("prompt") {
        let p = st(&d["prompt"]).trim();
        if p.chars().count() < 5 {
            return bad(400, "무엇을 할지 조금 더 적어 주세요");
        }
        prompt = Some(head(p, 4000));
    }
    if given("when") {
        out["when"] = time(&d["when"]);
    }
    if given("ask") {
        let words = d["ask"].as_array().into_iter().flatten().take(6).map(|v| head(&one_line(st(v)), 20));
        out["ask"] = words.filter(|w| w.chars().count() >= 2).collect();
    }
    if given("links") {
        out["ai"]["links"] = LINKS.iter().map(|(k, _)| *k).filter(|k| d["links"].as_array().is_some_and(|l| l.iter().any(|x| x == k))).collect();
    }
    if given("label") {
        let label = head(&one_line(st(&d["label"])), 20);
        out["say"] = if label.is_empty() { json!({}) } else { json!({"label": label}) };
    }
    if let Some(on) = d["on"].as_bool() {
        out["on"] = json!(on);
    }
    if given("palette") {
        out["palette"] = keys::shape(&d["palette"])?;
    }
    Ok((out, prompt))
}

fn time(w: &Value) -> Value {
    let mut out = json!({});
    if let Some(at) = w["at"].as_array() {
        out["at"] = at.iter().take(6).map(st).filter(|t| when::clock(t).is_some()).collect();
    } else if truthy(&w["every"]) {
        out["every"] = json!(int(&w["every"]).clamp(1800, 7 * 86400));
    }
    for k in ["days", "hours"] {
        let v = st(&w[k]);
        if (1..=20).contains(&v.len()) && v.chars().all(|c| c.is_ascii_digit() || ",- ".contains(c)) {
            out[k] = json!(v);
        }
    }
    if out == json!({}) {
        json!({"at": ["08:00"]})
    } else {
        out
    }
}

fn saved(r: std::io::Result<()>) -> Result<(), Bad> {
    r.map_err(|e| Bad::new(500, format!("기능을 저장하지 못했어요: {e}")))
}

/// 명령 없는 기능을 새로 만든다. more 는 addon.json 에 더할 칸.
pub fn create(s: &Store, d: &Value, more: Value) -> Result<Addon, Bad> {
    if ["fetch", "apply", "cmd"].iter().any(|k| !d[*k].is_null()) {
        return bad(403, pc!("명령이 있는 기능은 PC 에서만 추가할 수 있어요. plop 에게 만들어 달라고 말해 주세요."));
    }
    let (mut conf, prompt) = shape(d, None)?;
    conf["made"] = json!("app");
    conf["at"] = json!(now());
    for (k, v) in more.as_object().into_iter().flatten().filter(|(_, v)| truthy(v)) {
        conf[k] = v.clone();
    }
    let _g = s.lock();
    let mut id = format!("u{:x}", (now() * 1000.0) as i64);
    while book::root(s).join(&id).exists() {
        id.push('x');
    }
    saved(book::write(&book::root(s).join(&id), &conf, prompt.as_deref()))?;
    s.changed();
    book::get(s, &id).ok_or_else(|| Bad::new(500, "기능을 저장하지 못했어요."))
}

pub fn must(s: &Store, id: &str) -> Result<Addon, Bad> {
    book::get(s, id).ok_or_else(|| Bad::new(404, NONE))
}

/// 켜고 끄고 고친다 → 명령을 돌리는 기능을 처음 켰으면 알릴 말.
pub fn update(s: &Store, id: &str, d: &Value) -> Result<Option<&'static str>, Bad> {
    let a = must(s, id)?;
    let cells: Vec<&String> = d.as_object().into_iter().flatten().map(|(k, _)| k).filter(|k| *k != "on").collect();
    if !cells.is_empty() && (a.commands() || a.error.is_some()) {
        return bad(403, "명령이 있는 기능은 켜고 끄기만 할 수 있어요.");
    }
    let odd: Vec<&str> = cells.iter().map(|k| k.as_str()).filter(|k| !CELLS.contains(k)).collect();
    if !odd.is_empty() {
        return bad(403, format!("고칠 수 없는 칸이에요: {}", odd.join(", ")));
    }
    if !cells.is_empty() {
        let mut given = d.clone();
        given["on"] = Value::Null;
        let (conf, task) = shape(&given, Some(&a.conf))?;
        saved(book::write(&a.dir, &conf, task.map(|t| a.retask(&t)).as_deref()))?;
    }
    let mut warn = None;
    if let Some(on) = d["on"].as_bool() {
        let mut seen: Vec<Value> = s.get(WARNED).as_array().cloned().unwrap_or_default();
        if on && a.outside() && !a.on(s) && !seen.contains(&json!(id)) {
            warn = Some(WARN);
            seen.push(json!(id));
            s.set(WARNED, json!(seen[seen.len().saturating_sub(200)..]));
        }
        book::set_on(s, id, Some(on));
    }
    s.changed();
    Ok(warn)
}

fn bin(s: &Store) -> PathBuf {
    book::root(s).join(".trash")
}

pub fn delete(app: &A, id: &str) -> Result<(), Bad> {
    let s = &app.store;
    let a = must(s, id)?;
    if app.of::<Live>().busy.lock().contains(id) {
        return bad(409, "지금 하고 있어요. 끝난 뒤 지워 주세요.");
    }
    let _g = s.lock();
    let to = bin(s).join(format!("{id}-{}", (now() * 1000.0) as i64));
    saved(std::fs::create_dir_all(bin(s)).and_then(|()| move_to(&a.dir, &to)))?;
    let mut all = binned(s);
    all.push(json!({"id": id, "name": a.name, "dir": to.to_string_lossy(), "at": now(), "on": book::chosen(s, id)}));
    s.set(TRASH, json!(all));
    book::set_on(s, id, None);
    s.changed();
    Ok(())
}

/// 지운 기능 가운데 아직 되살릴 수 있는 것. 30일이 지난 것은 폴더도 치운다.
fn binned(s: &Store) -> Vec<Value> {
    let (mut keep, old): (Vec<Value>, Vec<Value>) =
        s.get(TRASH).as_array().cloned().unwrap_or_default().into_iter().partition(|x| now() - num(&x["at"]) < KEEP);
    old.iter().for_each(|x| drop_folder(s, x));
    keep.retain(|x| Path::new(st(&x["dir"])).is_dir());
    keep
}

/// 적어 둔 자리가 지운 것을 두는 폴더 바로 아래일 때만 치운다.
fn drop_folder(s: &Store, x: &Value) {
    let dir = Path::new(st(&x["dir"]));
    if dir.parent() == Some(&bin(s)) && dir.is_dir() {
        if let Err(e) = os::trash(dir) {
            note!("삭제한 기능의 폴더를 정리하지 못했어요: {e}");
        }
    }
}

/// 최근 삭제된 항목에 보일 것, 새로 지운 것부터.
pub fn trash(s: &Store) -> Vec<Value> {
    let left = |at: f64| (30 - ((now() - at) / 86400.0).floor() as i64).max(0);
    let one = |x: &Value| json!({"id": x["id"], "name": x["name"], "deleted_at": x["at"], "left_days": left(num(&x["at"]))});
    binned(s).iter().rev().map(one).collect()
}

pub fn restore(s: &Store, id: &str) -> Result<Addon, Bad> {
    let _g = s.lock();
    let mut all = binned(s);
    let Some(at) = all.iter().rposition(|x| x["id"] == id) else { return bad(404, "최근 삭제된 항목에 없어요.") };
    let to = book::root(s).join(id);
    if to.exists() {
        return bad(409, "같은 이름의 기능이 이미 있어요.");
    }
    let x = all.remove(at);
    saved(move_to(Path::new(st(&x["dir"])), &to))?;
    s.set(TRASH, json!(all));
    if let Some(on) = x["on"].as_bool() {
        book::set_on(s, id, Some(on));
    }
    s.changed();
    must(s, id)
}

/// 아주 지운다. id 가 없으면 지운 것 모두.
pub fn purge(s: &Store, id: Option<&str>) {
    let _g = s.lock();
    let (gone, keep): (Vec<Value>, Vec<Value>) = binned(s).into_iter().partition(|x| id.is_none_or(|id| x["id"] == id));
    gone.iter().for_each(|x| drop_folder(s, x));
    s.set(TRASH, json!(keep));
    s.changed();
}

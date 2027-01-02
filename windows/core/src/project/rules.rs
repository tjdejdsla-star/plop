//! 프로젝트마다 정해 둔 것을 읽고 적는다(server/siteopts.py 의 all_rules·save_rules·read_repo·rules_view).
//! 자료 폴더의 project_rules.json 하나에 있고 칸 이름은 Mac 판과 같다. 저장소 맨 위의 plop.json 은 자리에 대한 칸만 덮는다.
use super::fit;
use crate::prelude::*;
use crate::site::git::{git, native};
use crate::workfolders;
use parking_lot::Mutex;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const PREFIX: &str = "plop-";
/// 저장소가 스스로 정할 수 있는 칸. 폴더, 환경 값, 도구는 받아 온 저장소가 아니라 사람이 정한다.
const FROM_REPO: [&str; 8] = ["setup", "shared", "share", "branch_prefix", "pr", "term", "commit", "sparse"];

/// 한 번에 하나씩 적는다.
#[derive(Default)]
struct Pen(Mutex<()>);

fn file() -> PathBuf {
    conf::data().join("project_rules.json")
}

/// 적힌 것 전부. 파일이 깨졌으면 까닭.
fn read() -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(file()) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

pub fn all() -> Map<String, Value> {
    read().unwrap_or_default()
}

pub fn named(name: &str) -> String {
    head(&one_line(name), 80)
}

/// 사람이 이 프로젝트에 정해 둔 것.
pub fn own(name: &str) -> Value {
    all().get(&named(name)).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}))
}

/// 다듬은 칸들을 더해 적는다. null 은 지운다. 첫 폴더가 바뀌면 대화가 폴더를 찾을 때도 그것을 쓰게 한다.
pub fn save(app: &A, name: &str, patch: &Value) -> Result<(), Bad> {
    let name = named(name);
    if name.is_empty() {
        return bad(400, "프로젝트 이름이 비어 있어요.");
    }
    change(app, |all| {
        let mine = all.entry(name.clone()).or_insert_with(|| json!({}));
        if !mine.is_object() {
            *mine = json!({});
        }
        for (k, v) in patch.as_object().into_iter().flatten() {
            mine[k] = v.clone();
        }
        if let Some(m) = mine.as_object_mut() {
            m.retain(|_, v| !v.is_null());
        }
    })?;
    if let Some(dir) = patch.get("dir").map(st) {
        workfolders::bind(&app.store, &name, (!dir.is_empty()).then(|| Path::new(dir)));
    }
    app.store.changed();
    Ok(())
}

fn change(app: &A, f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), Bad> {
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    let fail = |e: String| Bad::new(500, format!("프로젝트 규칙을 저장하지 못했어요: {e}"));
    let mut all = read().map_err(fail)?; // 깨진 파일 위에 적어 나머지를 잃지 않는다
    f(&mut all);
    let text = serde_json::to_string_pretty(&all).map_err(|e| fail(e.to_string()))?;
    write_file(&file(), text.as_bytes()).map_err(|e| fail(e.to_string()))
}

/// 프로젝트 이름이 바뀌었다. 새 이름에 정해 둔 것이 이미 있으면 빠진 칸만 채운다.
pub fn renamed(app: &A, from: &str, to: &str) {
    let (from, to) = (named(from), named(to));
    if from == to || !all().contains_key(&from) {
        return;
    }
    let done = change(app, |all| {
        let Some(Value::Object(old)) = all.shift_remove(&from) else { return };
        let new = all.entry(to).or_insert_with(|| json!({}));
        for (k, v) in old {
            if new[&k].is_null() {
                new[k] = v;
            }
        }
    });
    if let Err(e) = done {
        note!("{}", e.msg);
    }
}

/// 이 프로젝트의 첫 폴더: 여기에 묶은 것, 없으면 대화에서 기억하거나 써 온 것.
pub fn dir(s: &Store, name: &str) -> Option<PathBuf> {
    let there = |p: String| Some(PathBuf::from(p)).filter(|p| p.is_dir());
    let mine = Some(st(&own(name)["dir"]).to_string()).filter(|p| !p.is_empty());
    mine.and_then(there).or_else(|| workfolders::home_of(s, name).and_then(there))
}

/// 이 프로젝트의 첫 폴더. 모르면 어떻게 알려 주는지 말한다.
pub fn must(s: &Store, name: &str) -> Result<PathBuf, Bad> {
    let why = "그 프로젝트의 폴더를 아직 몰라요. 대화에서 ‘폴더 찾기’를 열고 이 프로젝트의 위치를 기억해 주세요.";
    dir(s, name).ok_or_else(|| Bad::new(404, why))
}

/// 그 폴더가 든 저장소의 맨 위. 저장소가 아니면 그 폴더.
pub fn top(dir: &Path) -> PathBuf {
    git(dir).word(&["rev-parse", "--show-toplevel"]).map_or_else(|| dir.to_path_buf(), |t| native(&t))
}

/// 저장소의 plop.json 에서 받아들인 칸과, 읽지 못한 까닭. 파일이 없으면 (Null, None).
pub fn repo(top: &Path) -> (Value, Option<String>) {
    let text = match std::fs::read_to_string(top.join("plop.json")) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return (Value::Null, None),
        Err(e) => return (Value::Null, Some(e.to_string())),
    };
    let mut d: Map<String, Value> = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(d) => d,
        Err(e) => return (Value::Null, Some(head(&e.to_string(), 160))),
    };
    d.retain(|k, _| FROM_REPO.contains(&k.as_str()));
    fit::lenient(&Value::Object(d))
}

/// 저장소의 것을 얹고 빈칸을 채운다.
fn whole(mine: &Value, repo: &Value) -> Value {
    let mut all = json!({"setup": [], "shared": [], "branch_prefix": PREFIX, "pr": "ask"});
    for (k, v) in [mine, repo].into_iter().filter_map(Value::as_object).flatten() {
        all[k] = v.clone();
    }
    all
}

/// 그 저장소에서 하는 일에 걸리는 것. name 을 모르면 그 폴더를 묶어 둔 프로젝트의 것.
pub fn at(name: Option<&str>, top: &Path) -> Value {
    let mine = name.map(String::from).or_else(|| bound_to(top)).map(|n| own(&n)).unwrap_or_default();
    whole(&mine, &repo(top).0)
}

/// 이 일의 프로젝트가 먼저 맡기기로 한 AI.
pub fn engine(app: &A, j: &Row) -> Option<String> {
    let s = &app.store;
    // 막 연 스레드는 아직 프로젝트가 비어 있을 수 있다
    let of = |j: &Row| [crate::threads::job_topic(s, j), j.os("topic").map(String::from)].into_iter().flatten().find(|n| !n.is_empty());
    let name = of(j).or_else(|| of(&s.job(j.oi("parent")?)?))?; // 나눈 미션은 큰일의 프로젝트를 따른다
    Some(st(&own(&name)["engine"]).to_string()).filter(|e| !e.is_empty())
}

/// 이 폴더를 묶어 둔 프로젝트.
pub fn bound_to(dir: &Path) -> Option<String> {
    let has = |r: &Value| {
        let more = r["dirs"].as_array().into_iter().flatten().map(st);
        std::iter::once(st(&r["dir"])).chain(more).any(|p| !p.is_empty() && Path::new(p) == dir)
    };
    all().into_iter().find(|(_, r)| has(r)).map(|(name, _)| name)
}

/// 이 폴더에서 일해 온 프로젝트: 묶어 둔 것, 없으면 그 폴더를 첫 폴더로 쓰는 것.
pub fn owner(s: &Store, at: &Path) -> Option<String> {
    let names = || s.q("SELECT name FROM projects WHERE state='on' ORDER BY updated DESC", []);
    bound_to(at).or_else(|| names().iter().map(|r| r.s("name").to_string()).find(|n| dir(s, n).is_some_and(|d| d == at)))
}

/// 화면이 읽는 모양: 정해 둔 것(plop), 저장소의 것(repo), 둘을 합친 것(rules).
fn view(s: &Store, name: &str) -> Value {
    let (dir, mine) = (dir(s, name), own(name));
    let (repo, wrong) = dir.as_deref().map(|d| repo(&top(d))).unwrap_or_default();
    let mut out = json!({"project": name, "dir": dir, "rules": whole(&mine, &repo), "plop": mine, "repo": repo});
    if let Some(why) = wrong {
        out["repo_error"] = json!(format!("준비 파일 plop.json 을 읽지 못했어요: {why}"));
    }
    out
}

pub fn show(app: &A, rq: &Rq) -> Res {
    Ok(view(&app.store, &named(rq.s(0))).into())
}

pub fn set(app: &A, rq: &Rq) -> Res {
    let (name, d) = (named(rq.s(0)), Value::Object(rq.body()?));
    save(app, &name, &fit::strict(&d).map_err(|why| Bad::new(400, why))?)?;
    Ok(view(&app.store, &name).into())
}

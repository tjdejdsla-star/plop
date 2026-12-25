//! 일이 도는 폴더를 한곳에서 정한다(server/workfolders.py 의 for_job·note). 폴더를 고르고 적는 것은 폴더 찾기 조각이 한다.
//! 적힌 자리: kv `folder:job:<일>`, 없으면 그 일을 맡긴 글의 `folder:entry:<글>` = {path, auto, maybe, none, lost, refs}.
use crate::app::A;
use crate::conf;
use crate::permissions::round;
use crate::store::Row;
use crate::util::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn saved(app: &A, j: &Row) -> Value {
    if let Some(dir) = crate::own::home(&app.store, j) {
        return json!({"path": dir.to_string_lossy()});
    }
    let jobs = [j.oi("id"), j.oi("parent")];
    let mut keys: Vec<String> = jobs.iter().flatten().filter(|n| **n > 0).map(|n| format!("folder:job:{n}")).collect();
    keys.extend(j.oi("entry_id").map(|n| format!("folder:entry:{n}")));
    keys.iter().map(|k| app.store.get(k)).find(|v| v.is_object()).unwrap_or(Value::Null)
}

/// 이 일을 맡길 때 정한 폴더. 정하지 않았으면 작업 폴더.
pub fn home_of(app: &A, j: &Row) -> PathBuf {
    match st(&saved(app, j)["path"]) {
        "" => conf::work_dir(),
        p => PathBuf::from(p),
    }
}

/// 이 일이 지금 도는 폴더: 따로 난 자리가 있으면 그 자리, 없으면 정한 폴더.
pub fn folder_of(app: &A, j: &Row) -> PathBuf {
    let home = home_of(app, j);
    crate::site::standing(j, &home).unwrap_or(home)
}

/// 정해 둔 폴더가 그 자리에 없나(옮겼거나 이름을 바꿨다).
pub fn missing(app: &A, j: &Row) -> bool {
    let p = st(&saved(app, j)["path"]).to_string();
    !p.is_empty() && !Path::new(&p).is_dir()
}

/// 작업 정보에 보일 것: 어느 폴더에서, 어떤 권한으로 하는지. 정한 것이 없으면 None.
pub fn receipt(app: &A, j: &Row) -> Option<Value> {
    let v = saved(app, j);
    let mut out = json!({});
    let given = [format!("reqperm:job:{}", j.i("id")), format!("reqperm:entry:{}", j.i("entry_id"))];
    let level = match round::of(&app.store, j.i("id")) {
        Some(round) => round.0.map(|l| json!(l.id())),
        None => given.iter().map(|k| app.store.get(k)).find(|p| p.is_string()),
    };
    if let Some(level) = level {
        out["permission"] = level;
    }
    if truthy(&v["path"]) {
        let refs = v["refs"].as_array().into_iter().flatten().map(|r| short(st(&r["path"])));
        out["path"] = json!(short(st(&v["path"])));
        out["refs"] = refs.collect();
    }
    truthy(&out).then_some(out)
}

/// 홈 폴더 아래면 ~ 로 줄인 자리.
fn short(path: &str) -> String {
    match Path::new(path).strip_prefix(conf::home()) {
        Ok(p) => Path::new("~").join(p).to_string_lossy().into_owned(),
        Err(_) => path.into(),
    }
}

/// 지시문에 붙일 폴더 안내. 정하지 않았으면 빈 글.
pub fn note(app: &A, j: &Row) -> String {
    crate::workfolders::note(&saved(app, j))
}

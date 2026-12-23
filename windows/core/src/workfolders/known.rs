//! plop 이 이미 아는 폴더: 기억해 달라고 한 것, 이 대화나 프로젝트가 써 온 것, 최근에 쓴 것.
use super::place::{Folder, Ground};
use super::words::alias;
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// 사람이 이름으로 기억해 둔 폴더(kv): {이름: {alias, path, stamp}}
pub const PICKS: &str = "folders:choices:v1";

/// 얼마나 믿을 만한 근거인가. 클수록 먼저다.
pub const KEPT: u8 = 4;
pub const USED: u8 = 2;
pub const RECENT: u8 = 1;
pub const LOOKED: u8 = 0;

pub struct Known {
    pub name: String,
    pub path: String,
    pub via: &'static str,
    pub rank: u8,
}

/// 어디서 보낸 말인가.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub project: String,
    pub thread: Option<i64>,
}

/// 같은 폴더를 한 번씩만, 근거가 센 차례로 모은다.
pub struct Finds<'a> {
    g: &'a Ground,
    seen: HashSet<PathBuf>,
    pub rows: Vec<Folder>,
}

impl<'a> Finds<'a> {
    pub fn new(g: &'a Ground) -> Self {
        Finds { g, seen: HashSet::new(), rows: vec![] }
    }

    pub fn add(&mut self, path: &str, via: &'static str, rank: u8, fits: impl Fn(&Folder) -> bool) {
        let Some(p) = self.g.real(path).filter(|_| self.rows.len() < 55) else { return };
        if (rank < KEPT && self.g.scratch(&p)) || !self.seen.insert(p.clone()) {
            return;
        }
        let Some(f) = self.g.describe(&p, via) else { return };
        if !self.rows.iter().any(|r| r.stamp == f.stamp) && fits(&f) {
            self.rows.push(f);
        }
    }

    /// 이름이 같은 폴더가 겹겹이면 한 곳이다: 바깥 것을 고르되, 안쪽 것만 프로젝트면 안쪽을 고른다.
    pub fn places(self) -> Vec<Folder> {
        let rows = self.rows;
        let keep: Vec<bool> = rows.iter().map(|r| r.is_project() || !rows.iter().any(|x| r.contains(x) && x.is_project())).collect();
        let rows: Vec<Folder> = rows.into_iter().zip(keep).filter(|(_, k)| *k).map(|(r, _)| r).collect();
        let outer: Vec<bool> = rows.iter().map(|r| !rows.iter().any(|x| x.contains(r))).collect();
        rows.into_iter().zip(outer).filter(|(_, k)| *k).map(|(r, _)| r).collect()
    }
}

pub fn choices(s: &Store) -> serde_json::Map<String, Value> {
    s.get(PICKS).as_object().cloned().unwrap_or_default()
}

/// 아는 폴더 전부. 다른 앱의 기록은 들여다보지 않는다: 사람이 이어 두었거나 plop 에서 쓴 것만.
pub fn catalog(s: &Store, spot: &Spot) -> Vec<Known> {
    let mut out: Vec<Known> = vec![];
    for (key, rec) in choices(s) {
        let name = rec["alias"].as_str().map(String::from).unwrap_or(key);
        out.push(Known { name, path: st(&rec["path"]).into(), via: "기억한 폴더", rank: KEPT });
    }
    let via = if spot.thread.is_some() { "이 대화에서 사용" } else { "이 프로젝트에서 사용" };
    for path in used_here(s, spot) {
        let name = if spot.project.is_empty() { last(&path) } else { spot.project.clone() };
        out.push(Known { name, path, via, rank: USED });
    }
    let first = s.get("firstrun")["folders"].as_array().cloned().unwrap_or_default();
    let mut recent: Vec<String> = first.iter().map(|p| st(p).to_string()).collect();
    recent.extend(used_lately(s));
    out.extend(uniq(recent).into_iter().map(|path| Known { name: last(&path), path, via: "최근 사용", rank: RECENT }));
    out.retain(|k| !k.path.is_empty());
    out
}

fn last(path: &str) -> String {
    path.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or("").into()
}

fn uniq(rows: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    rows.into_iter().filter(|p| seen.insert(p.clone())).collect()
}

/// 이 스레드나 프로젝트의 앞 일들이 쓴 폴더. 새것부터.
pub fn used_here(s: &Store, spot: &Spot) -> Vec<String> {
    let jobs = match spot.thread {
        Some(t) => {
            s.q("SELECT j.id,j.entry_id FROM jobs j JOIN thread_items i ON i.ref=j.id AND i.kind='job' WHERE i.thread=? ORDER BY j.id DESC LIMIT 40", [t])
        }
        None if !spot.project.is_empty() => s.q("SELECT id,entry_id FROM jobs WHERE topic=? ORDER BY id DESC LIMIT 80", [&spot.project]),
        None => return vec![],
    };
    let keys = |j: &Row| [format!("folder:job:{}", j.i("id")), format!("folder:entry:{}", j.i("entry_id"))];
    let marks = vec!["?"; jobs.len() * 2].join(",");
    let all: Vec<String> = jobs.iter().flat_map(keys).collect();
    let saved: HashMap<String, Value> = s
        .q(&format!("SELECT k,v FROM kv WHERE k IN ({marks})"), rusqlite::params_from_iter(&all))
        .iter()
        .map(|r| (r.s("k").to_string(), r.json("v")))
        .collect();
    let own = |j: &Row| keys(j).iter().find_map(|k| saved.get(k)).map(|v| st(&v["path"]).to_string());
    uniq(jobs.iter().filter_map(own).filter(|p| !p.is_empty()).collect())
}

/// 요즘 맡긴 일들이 쓴 폴더. 일마다 적어 둔 것과 보낸 글마다 적어 둔 것을 함께 본다.
fn used_lately(s: &Store) -> Vec<String> {
    let rows =
        s.q("SELECT v FROM kv WHERE (k>='folder:job:' AND k<'folder:job;') OR (k>='folder:entry:' AND k<'folder:entry;') ORDER BY rowid DESC LIMIT 200", []);
    let mut out = uniq(rows.iter().map(|r| st(&r.json("v")["path"]).to_string()).filter(|p| !p.is_empty()).collect());
    out.truncate(100);
    out
}

/// 화면에서 온 자리: 스레드가 있으면 그 스레드의 프로젝트가 먼저다.
pub fn spot(s: &Store, thread: Option<i64>, room: &str) -> Spot {
    let of = |t: i64| {
        s.one("SELECT project FROM threads WHERE id=? AND state!='hidden' AND archived_at IS NULL", [t]).and_then(|r| r.os("project").map(String::from))
    };
    let thread = thread.filter(|t| *t > 0);
    Spot { project: thread.and_then(of).filter(|p| !p.is_empty()).unwrap_or_else(|| room.to_string()), thread }
}

/// 그 이름으로 기억해 둔 폴더의 자리.
pub fn kept(s: &Store, name: &str) -> Option<String> {
    choices(s).get(&alias(name)).map(|f| st(&f["path"]).to_string()).filter(|p| !p.is_empty())
}

/// 프로젝트 이름이 바뀌면 그 이름으로 기억한 폴더도 따라간다. 새 이름에 이미 있으면 그것을 둔다.
pub fn renamed(s: &Store, from: &str, to: &str) {
    let _one = s.lock();
    let mut all = choices(s);
    let Some(mut folder) = all.shift_remove(&alias(from)) else { return };
    folder["alias"] = json!(to.trim());
    all.entry(alias(to)).or_insert(folder);
    s.set(PICKS, Value::Object(all));
}

/// 이름으로 기억해 둔다. 폴더가 없으면 기억을 지운다.
pub fn keep(s: &Store, name: &str, folder: Option<&Value>) {
    let _one = s.lock(); // 두 기기가 한꺼번에 고쳐도 하나가 사라지지 않게
    let mut all = choices(s);
    all.shift_remove(&alias(name));
    if let Some(f) = folder {
        all.insert(alias(name), json!({"alias": name.trim(), "path": f["path"], "stamp": f["stamp"]}));
    }
    s.set(PICKS, Value::Object(all));
}

//! 맡긴 말이 어느 폴더의 일인지 찾고, 고르고, 기억한다(server/workfolders.py). 기본 작업 폴더도 여기서 바꾼다(server/prefs.py).
//!   words   말에서 폴더 이름 찾기          place   일할 수 있는 폴더인가, 그 모양
//!   look    이름이 맞는 폴더 찾기          known   plop 이 이미 아는 폴더
//!   auto    말만 보고 정하기, 고르는 창    note    AI 에게 하는 폴더 안내
//! 정한 것은 kv `folder:entry:<글>` 과 `folder:job:<일>` 에 적고, 일을 돌릴 때 work/folders.rs 가 읽는다.
mod auto;
pub mod clones;
mod known;
mod look;
mod note;
mod place;
mod words;

pub use known::{kept, renamed};
pub use note::note;
pub use place::Ground;

use crate::os;
use crate::prelude::*;
use auto::{Look, Pick, Place};
use parking_lot::Mutex;
use place::Folder;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 함께 볼 폴더의 최대 수
const REFS: usize = 4;
/// 화면은 찾아본 다음 바로 보낸다. 그 사이에는 다시 찾지 않는다.
const JUST_NOW: Duration = Duration::from_secs(6);

/// 보일 자리: 홈 아래면 ~ 로 줄인다.
pub fn short(p: &std::path::Path) -> String {
    Ground::now().short(p)
}

/// 무엇을 두고 찾았나: 글, 프로젝트, 스레드.
type Asked = (String, String, Option<i64>);

#[derive(Default)]
struct Folders {
    looks: look::Looks,
    recent: Mutex<Vec<(Asked, Instant, Pick)>>,
}

fn asked(d: &Value) -> Asked {
    let text = head(st(&d["text"]).trim(), 2400);
    let room = [&d["project"], &d["room"]].into_iter().map(st).find(|s| !s.is_empty()).unwrap_or("");
    (text, head(room.trim(), 80), d["thread"].as_i64())
}

/// 이 말이 어느 폴더의 일인지 정한다.
fn find(app: &A, g: &Ground, what: Asked, again: bool) -> Pick {
    let state = app.of::<Folders>();
    if !again {
        if let Some((_, _, pick)) = state.recent.lock().iter().find(|(a, at, _)| *a == what && at.elapsed() < JUST_NOW) {
            return pick.clone();
        }
    }
    let (text, tag) = crate::rules::strip_tag(&what.0);
    let tag = crate::rules::tag_name(tag);
    let room = if what.1.is_empty() { tag } else { what.1.clone() };
    let look = Look { s: &app.store, g, looks: &state.looks, again };
    let pick = look.auto(text.trim(), &known::spot(&app.store, what.2, &room));
    let mut recent = state.recent.lock();
    recent.retain(|(a, at, _)| *a != what && at.elapsed() < JUST_NOW);
    recent.push((what, Instant::now(), pick.clone()));
    pick
}

/// 화면에 줄 답. 찾은 것과 고를 것을 같은 모양으로 준다.
fn answer(g: &Ground, state: &str, reason: &str, rows: &[Folder], alias: &str) -> Value {
    let shop = conf::workshop_dir();
    let items: Vec<Value> = rows.iter().take(40).map(|f| g.row(f)).collect();
    json!({
        "state": state, "reason": reason, "items": items, "alias": alias, "denied": false, "remembered": false, "more": rows.len() > 40,
        "home": {"name": place::name_of(&shop), "short": g.short(&shop), "path": shop.to_string_lossy(), "outputs": g.short(&conf::drafts_dir())},
    })
}

fn r_find(app: &A, rq: &Rq) -> Res {
    let (d, g) = (rq.json()?, Ground::now());
    let (again, what) = (d["refresh"] == true, asked(&d));
    if d["browse"] == true {
        let look = Look { s: &app.store, g: &g, looks: &app.of::<Folders>().looks, again };
        let shelf = look.browse(&head(st(&d["query"]).trim(), 1000), &known::spot(&app.store, what.2, &what.1));
        let mut out = answer(&g, "pick", shelf.reason, &shelf.rows, &shelf.alias);
        out["denied"] = json!(shelf.denied);
        out["remembered"] = json!(shelf.kept);
        return Ok(out.into());
    }
    let pick = find(app, &g, what, again);
    let mut out = match &pick.place {
        Place::Sure(f, "path") => answer(&g, "found", "직접 지정한 폴더예요.", std::slice::from_ref(f), &pick.alias),
        Place::Sure(f, _) => answer(&g, "found", f.via, std::slice::from_ref(f), &pick.alias),
        _ => answer(&g, "none", "", &[], &pick.alias),
    };
    out["remembered"] = json!(matches!(&pick.place, Place::Sure(f, _) if f.via == "기억한 폴더"));
    for (k, v) in outcome(&pick).as_object().into_iter().flatten().filter(|(k, _)| ["auto", "maybe", "names", "lost"].contains(&k.as_str())) {
        out[k] = v.clone();
    }
    Ok(out.into())
}

/// 정한 것을 글이나 일에 적어 둘 모양으로. 정한 것이 없으면 Null.
fn outcome(pick: &Pick) -> Value {
    let row = |f: &Folder| json!({"path": f.path.to_string_lossy(), "stamp": f.stamp, "kind": f.kind, "via": f.via, "at": f.changed()});
    match &pick.place {
        Place::Nowhere => Value::Null,
        Place::Sure(f, how) => json!({"path": f.path.to_string_lossy(), "stamp": f.stamp, "refs": [], "auto": how}),
        Place::Maybe(rows, names) => json!({"maybe": rows.iter().map(row).collect::<Vec<_>>(), "names": names}),
        Place::Lost(path) => json!({"lost": path}),
    }
}

/// 사람이 고른 폴더가 아직 그 폴더인지 보고 군더더기를 뗀다.
fn valid(g: &Ground, chosen: &Value) -> Result<Value, Bad> {
    if !chosen.is_object() {
        return bad(400, "폴더를 다시 선택해 주세요.");
    }
    if chosen["none"] == true {
        return Ok(json!({"none": true}));
    }
    let refs = chosen["refs"].as_array().cloned().unwrap_or_default();
    let Some(mut main) = g.same(chosen).filter(|_| refs.len() <= REFS) else {
        return bad(409, "선택한 폴더가 이동했거나 접근할 수 없어요. 폴더 찾기에서 다시 골라 주세요.");
    };
    let mut kept: Vec<Value> = vec![];
    for r in &refs {
        match g.same(r).filter(|r| r["path"] != main["path"] && !kept.contains(r)) {
            Some(r) => kept.push(r),
            None => return bad(409, "참고 폴더를 다시 확인해 주세요."),
        }
    }
    main["refs"] = json!(kept);
    Ok(main)
}

/// 보낸 글에 붙일 폴더. 사람이 고른 것이 사라졌을 때만 막고, 알아서 찾은 것은 auto·maybe·lost 로 표시해 AI 에 넘긴다.
pub fn prepare(app: &A, d: &Value) -> Result<Value, Bad> {
    let g = Ground::now();
    if let Some(chosen) = d.get("folder").filter(|v| !v.is_null()) {
        let mut v = valid(&g, chosen)?;
        if v["refs"].as_array().is_some_and(Vec::is_empty) {
            // 화면은 찾아 준 폴더를 그대로 돌려보낸다. 사람이 고른 것과 가른다
            if let Place::Sure(f, how) = find(app, &g, asked(d), false).place {
                if f.path.to_string_lossy() == st(&v["path"]) {
                    v["auto"] = json!(how);
                }
            }
        }
        return Ok(v);
    }
    let from = st(&d["from"]);
    if !(from.is_empty() || from == "hub") || ["to", "memo", "many"].iter().any(|k| truthy(&d[*k])) {
        return Ok(Value::Null);
    }
    Ok(outcome(&find(app, &g, asked(d), false)))
}

/// 터미널의 plop 명령이 부른 자리를 화면이 고른 폴더와 같은 꼴로. 일할 수 없는 곳이면 None.
pub fn row(dir: &Path) -> Option<Value> {
    let g = Ground::now();
    g.describe(dir, "cli").map(|f| g.row(&f))
}

/// 폴더의 이름.
pub fn called(p: &Path) -> String {
    place::name_of(p)
}

/// 프로젝트에 묶어도 되는 폴더의 진짜 자리. wide 는 Super 단계: 숨은 폴더와 설정 폴더까지.
pub fn bindable(text: &str, wide: bool) -> Result<PathBuf, String> {
    let g = Ground::now();
    let Some(p) = g.real(text.trim()).filter(|p| p.is_dir()) else { return Err(format!("없는 폴더예요: {text}")) };
    if g.barred(&p) {
        return Err(format!("그 폴더는 묶을 수 없어요: {}", p.display()));
    }
    if !wide && !g.safe(&p, true) && !p.starts_with(&g.work) {
        return Err(format!("그 폴더는 Super 단계에서만 묶을 수 있어요: {}", p.display()));
    }
    Ok(p)
}

/// 프로젝트의 폴더를 정한다. 대화에서 '폴더 찾기'로 기억한 것과 같은 자리다. None 이면 잊는다.
pub fn bind(s: &Store, name: &str, dir: Option<&Path>) {
    let g = Ground::now();
    let row = dir.map(|d| json!({"path": d.to_string_lossy(), "stamp": os::stamp(d)}));
    // 일할 수 없는 폴더(Super 에서만 묶은 것)를 기억하면 일마다 '없어진 폴더'로 읽힌다
    if dir.is_none_or(|d| g.safe(d, false)) {
        known::keep(s, name, row.as_ref());
    }
}

/// 이 프로젝트의 폴더: 기억해 둔 것, 없으면 그 프로젝트의 일이 마지막으로 쓴 것.
pub fn home_of(s: &Store, name: &str) -> Option<String> {
    kept(s, name).or_else(|| known::used_here(s, &known::Spot { project: name.into(), thread: None }).into_iter().next())
}

/// 알아서 찾은 것인가(사람이 고른 것이 아니라).
fn looked_up(v: &Value) -> bool {
    ["auto", "maybe", "lost"].iter().any(|k| truthy(&v[*k]))
}

/// 사람이 이 말에 골라 준 폴더. 대화 AI 가 거기서 읽는다.
pub fn chosen(v: &Value) -> Option<PathBuf> {
    Some(st(&v["path"])).filter(|p| !p.is_empty() && !looked_up(v)).map(PathBuf::from)
}

/// 실행과 중복 판정이 같은 원본을 보도록 일, 큰 일, 받은 글 순으로 찾는다.
pub(crate) fn saved(s: &Store, j: &Row) -> Value {
    if let Some(dir) = crate::own::home(s, j) {
        return json!({"path": dir.to_string_lossy()});
    }
    let jobs = [j.oi("id"), j.oi("parent")];
    let mut keys: Vec<String> = jobs.iter().flatten().filter(|n| **n > 0).map(|n| format!("folder:job:{n}")).collect();
    keys.extend(j.oi("entry_id").map(|n| format!("folder:entry:{n}")));
    keys.iter().map(|k| s.get(k)).find(|v| v.is_object()).unwrap_or(Value::Null)
}

pub(crate) fn job_dir(s: &Store, j: &Row) -> PathBuf {
    match st(&saved(s, j)["path"]) {
        "" => conf::work_dir(),
        p => PathBuf::from(p),
    }
}

/// 글 하나에서 나온 일들에 폴더를 적는다. 대화 AI 가 넘긴 일(handed)은 제 줄에 적힌 말로 따로 정한다:
/// 한 일을 두고 부른 폴더를 같은 글의 다른 일까지 쓰면 안 된다.
pub fn give(app: &A, entry: i64, jobs: &[(i64, &str)], here: &Value, handed: bool) {
    let (s, whole) = (&app.store, &here["folder"]);
    if whole.is_object() {
        s.set(&format!("folder:entry:{entry}"), whole.clone());
    }
    if !handed || (whole.is_object() && !looked_up(whole)) {
        return;
    }
    let g = Ground::now();
    let room = [&here["project"], &here["room"]].into_iter().map(st).find(|s| !s.is_empty()).unwrap_or("").to_string();
    for (id, line) in jobs {
        let own = outcome(&find(app, &g, (head(line, 2400), room.clone(), here["thread"].as_i64()), false));
        let shared = jobs.len() == 1 || whole["auto"] == "room" || !whole.is_object();
        if own.is_object() || !shared {
            s.set(&format!("folder:job:{id}"), if own.is_object() { own } else { json!({}) });
        }
    }
}

/// 기본 작업 폴더: 폴더를 고르지 않은 일을 하고 결과를 모으는 곳. 바꾼 것은 다시 켜야 쓴다.
fn r_base(_: &A, _: &Rq) -> Res {
    let to = conf::expand(st(&conf::get()["work_dir"]));
    Ok(json!({"work_dir": to.to_string_lossy(), "short": short(&to)}).into())
}

/// 사람이 적은 폴더를 기본 작업 폴더로 써도 되나. 문서 폴더처럼 담는 폴더도 된다.
fn fit(g: &Ground, text: &str) -> Result<PathBuf, Bad> {
    let Some(to) = g.real(text.trim()).filter(|p| p.is_dir()) else { return bad(404, "그 폴더가 없어요.") };
    if !g.safe(&to, true) {
        return bad(403, "이 폴더는 고를 수 없어요. 집 폴더나 다른 드라이브 안의 폴더를 골라 주세요.");
    }
    Ok(to)
}

fn r_set_base(_: &A, rq: &Rq) -> Res {
    let to = fit(&Ground::now(), st(&rq.json()?["path"]))?;
    conf::save(json!({"work_dir": to.to_string_lossy()})).map_err(|e| Bad::new(500, e))?;
    let say = "기본 작업 폴더를 바꿨어요. plop 을 다시 켜면 반영돼요.";
    Ok(json!({"work_dir": to.to_string_lossy(), "restart": true, "say": say}).into())
}

fn r_keep(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let name = st(&d["alias"]).trim();
    if name.is_empty() || name.chars().count() > 80 || name.contains(['/', '\\']) || name.chars().any(char::is_control) {
        return bad(400, "기억할 이름을 확인해 주세요.");
    }
    if words::alias(name).is_empty() {
        return bad(400, "프로젝트 이름이 필요해요.");
    }
    let folder = if d["forget"] == true { None } else { Some(valid(&Ground::now(), &d["folder"])?) };
    if folder.as_ref().is_some_and(|f| f["none"] == true) {
        return bad(400, "기억할 위치를 선택해 주세요.");
    }
    known::keep(&app.store, name, folder.as_ref());
    app.of::<Folders>().recent.lock().clear();
    ok()
}

pub const PIECE: Piece = Piece {
    name: "workfolders",
    routes: |r| {
        r.post("/workfolders", r_find);
        r.post("/workfolders/remember", r_keep);
        r.get("/settings/workdir", r_base);
        r.post("/settings/workdir", r_set_base);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests;

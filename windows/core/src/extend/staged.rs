//! 받아 둔 것 하나: 받기 → 살펴보기 → 붙일지 카드 → 붙이기나 버리기. 붙이기 전에는 임시 자리(extend/staging/<번호>)에만 있다.
use super::card::{self, act};
use super::review::{self, Kind, Seen};
use super::shelf::{self, Book};
use super::source::{self, Got};
use super::{gear, items, newer, pack};
use crate::os;
use crate::prelude::*;
use crate::{addons, paths};
use std::fs;
use std::path::{Path, PathBuf};

const KEEP: f64 = 14.0 * 86400.0;
const GONE: &str = "그 받아 둔 것은 없어요.";

/// 받아 둔 것. state 는 thinking(살펴보는 중), draft(고르기를 기다림), attached, dropped.
struct Staged {
    id: String,
    state: String,
    /// {kind, name, got, review, update_of, rule, into}
    data: Value,
}

fn get(s: &Store, id: &str) -> Result<Staged, Bad> {
    let r = s.one("SELECT * FROM extend_staged WHERE id=?", [id]).ok_or(Bad::new(404, GONE))?;
    Ok(Staged { id: r.s("id").into(), state: r.s("state").into(), data: r.json("data") })
}

fn put(s: &Store, r: &Staged) {
    s.x(
        "INSERT INTO extend_staged(id,state,data,at,updated) VALUES(?1,?2,?3,?4,?4) ON CONFLICT(id) DO UPDATE SET state=excluded.state, data=excluded.data, updated=excluded.updated",
        (&r.id, &r.state, r.data.to_string(), now()),
    );
}

fn folder(id: &str) -> PathBuf {
    conf::data().join("extend").join("staging").join(id)
}

fn clear(id: &str) {
    let _ = fs::remove_dir_all(folder(id));
}

/// 켜질 때: 살펴보다 꺼진 것은 버리고, 오래된 것을 치운다.
pub fn recover(app: &A) {
    let s = &app.store;
    for r in s.q("SELECT id FROM extend_staged WHERE state='thinking' OR updated<?", [now() - KEEP]) {
        s.x("DELETE FROM extend_staged WHERE id=?", [r.s("id")]);
        if paths::name(r.s("id")) {
            clear(r.s("id"));
        }
    }
    card::sweep(s);
}

impl Staged {
    fn kind(&self) -> Kind {
        Kind::from(st(&self.data["kind"])).unwrap_or(Kind::Skills)
    }

    fn name(&self) -> &str {
        st(&self.data["name"])
    }

    fn public(&self) -> Value {
        let (d, r) = (&self.data, &self.data["review"]);
        json!({"id": self.id, "kind": self.kind().id(), "kind_label": self.kind().label(), "name": self.name(), "state": self.state,
            "from": d["got"]["from"], "ver": d["got"]["ver"], "does": r["does"], "risk": r["risk"], "needs": r["needs"],
            "needs_label": gear::need_word(st(&r["needs"])), "update_of": d["update_of"], "into": d["into"]})
    }

    fn about(&self) -> String {
        format!("add:{}", self.id)
    }
}

pub fn show(s: &Store, id: &str) -> Result<Value, Bad> {
    get(s, id).map(|r| r.public())
}

// ---------------------------------------------------------------- 받기
/// 받아서 살펴보기 시작한다. wait 면 다 살펴본 뒤에 답한다.
pub fn add(app: &A, d: &Value, wait: bool) -> Result<Value, Bad> {
    take(app, wait, |to| source::fetch(d, to), |_| {})
}

/// 목록에 있는 꾸러미를 받는다.
pub fn add_book(app: &A, b: &'static Book) -> Result<Value, Bad> {
    let paths: Vec<String> = b.paths.iter().map(|p| p.to_string()).collect();
    take(
        app,
        false,
        |to| from_git(b.git, &paths, to),
        |r| {
            (r["name"], r["rule"], r["review"]["does"]) = (json!(b.name), json!(b.rule), json!(b.about));
        },
    )
}

/// 받은 것의 새 판. 이름과, 맞는 일을 고르는 말은 앞의 것을 지킨다.
pub fn renew(app: &A, id: &str, git: &str, paths: &[String]) -> Result<Value, Bad> {
    let rule = id.strip_prefix("bundle:").and_then(|n| pack::packs().into_iter().find(|p| p.name == n)).map(|p| p.note["rule"].clone());
    take(
        app,
        false,
        |to| from_git(git, paths, to),
        |r| {
            (r["update_of"], r["rule"]) = (json!(id), json!(rule));
        },
    )
}

fn from_git(git: &str, paths: &[String], to: &Path) -> Result<Got, Bad> {
    fs::create_dir_all(to).map_err(broke)?;
    let commit = source::clone(git, "", paths, to)?;
    Ok(Got { from: git.trim_end_matches(".git").into(), ver: head(&commit, 12), git: git.into(), paths: paths.to_vec(), commit })
}

fn take(app: &A, wait: bool, fetch: impl FnOnce(&Path) -> Result<Got, Bad>, more: impl FnOnce(&mut Value)) -> Result<Value, Bad> {
    let id = format!("s{}", token(9).to_lowercase().replace(['-', '_'], "x"));
    let src = folder(&id).join("src");
    let got = fetch(&src).and_then(|got| Ok((got, review::detect(&src)?)));
    let (got, seen) = match got {
        Ok(x) => x,
        Err(e) => {
            clear(&id);
            return Err(e);
        }
    };
    let rule = review::by_rule(&src, &seen);
    let mut data = json!({"kind": seen.kind.id(), "name": head(&seen.name, 40), "got": got.json(), "review": rule, "update_of": null, "into": null});
    more(&mut data);
    let r = Staged { id, state: "thinking".into(), data };
    put(&app.store, &r);
    if wait || cfg!(test) {
        return Ok(judge(app, r, &seen).public());
    }
    let out = r.public();
    let app = app.clone();
    App::thread("extend-review", move || {
        crate::pieces::safely("extend", "다운로드한 항목 확인하기", || drop(judge(&app, r, &seen)));
    });
    Ok(out)
}

/// 살펴보고 붙일지 묻는 카드를 낸다.
fn judge(app: &A, mut r: Staged, seen: &Seen) -> Staged {
    let ai = review::by_ai(app, &folder(&r.id).join("src"), seen, &r.data["review"]);
    r.data["review"] = review::merge(r.data["review"].take(), ai);
    r.state = "draft".into();
    put(&app.store, &r);
    offer(app, &r);
    r
}

fn offer(app: &A, r: &Staged) {
    let (kind, name, v) = (r.kind().label(), r.name(), &r.data["review"]);
    let new = r.data["update_of"].is_string();
    let what = tie(&format!("{kind} {name}"), "을", "를");
    let text = if new { format!("{what} 새 버전으로 업데이트할까요?") } else { format!("{what} 추가할까요?") };
    let sub = format!("하는 일: {} · 위험: {} · 필요한 권한: {}", st(&v["does"]), st(&v["risk"]), gear::need_word(st(&v["needs"])));
    card::open(
        app,
        card::New {
            kind: if new { "update" } else { "add" },
            about: r.about(),
            title: head(&format!("{} {kind} {name}", if new { "새 버전:" } else { "추가:" }), 40),
            line: format!("{text}\n{sub}"),
            text,
            sub,
            acts: json!([
                act("attach", if new { "업데이트" } else { "추가하기" }, format!("/extend/add/{}/attach", r.id)),
                act("drop", "버리기", format!("/extend/add/{}/drop", r.id)),
            ]),
            ..card::New::default()
        },
    );
}

// ---------------------------------------------------------------- 고르기
pub fn drop_it(app: &A, id: &str) -> Result<Value, Bad> {
    let mut r = get(&app.store, id)?;
    if r.state == "attached" {
        return bad(409, "이미 추가했어요. 제거하려면 추가한 항목 목록에서 삭제해 주세요.");
    }
    r.state = "dropped".into();
    put(&app.store, &r);
    clear(&r.id);
    card::close(&app.store, &r.about(), "추가하지 않았어요.", "dropped");
    Ok(json!({"staged": r.public()}))
}

pub fn attach(app: &A, id: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let mut r = get(s, id)?;
    match r.state.as_str() {
        "draft" => {}
        "thinking" => return bad(409, "아직 확인하는 중이에요."),
        _ => return bad(409, "이미 정했어요."),
    }
    // 두 번 눌러도 한 번만 붙인다
    if s.x("UPDATE extend_staged SET state='attached' WHERE id=? AND state='draft'", [&r.id]) != 1 {
        return bad(409, "이미 정했어요.");
    }
    let into = match place(app, &r) {
        Ok(into) => into,
        Err(e) => {
            put(s, &r);
            return Err(e);
        }
    };
    (r.state, r.data["into"]) = ("attached".into(), json!(into));
    put(s, &r);
    clear(&r.id);
    newer::settle(s, r.data["update_of"].as_str().unwrap_or(&into));
    let word = if r.data["update_of"].is_string() { "업데이트했어요" } else { "추가했어요" };
    let item = items::find(app, &into);
    let next = if item.as_ref().is_some_and(|i| i.off_addon()) {
        "켜기 전에는 작동하지 않아요. 내 기능 화면에서 켜 주세요."
    } else {
        "다음 작업부터 필요할 때 사용해요."
    };
    card::close(s, &r.about(), &format!("{} {word}. {next}", r.name()), "done");
    s.changed();
    Ok(json!({"staged": r.public(), "item": item.map(|i| i.json(s))}))
}

fn broke(e: impl std::fmt::Display) -> Bad {
    Bad::new(500, format!("추가하지 못했어요: {e}"))
}

/// 제자리로 옮긴다 → 붙은 것의 번호.
fn place(app: &A, r: &Staged) -> Result<String, Bad> {
    let src = review::top(&folder(&r.id).join("src"));
    let same = |kind: &str| r.data["update_of"].as_str().and_then(|u| u.strip_prefix(kind)).map(String::from);
    let (got, v) = (&r.data["got"], &r.data["review"]);
    let note = json!({
        "received": true, "kind": r.kind().id(), "from": got["from"], "ver": got["ver"], "git": got["git"], "paths": got["paths"], "commit": got["commit"],
        "at": fmt("%Y-%m-%dT%H:%M:%S", now()), "needs": v["needs"], "about": v["does"], "risk": v["risk"],
        "rule": r.data["rule"].as_str().unwrap_or("."),
    });
    match r.kind() {
        Kind::Addon => addon(app, r, &src, note, same("addon:")),
        Kind::Mcp => servers(r, &src, &note),
        kind => bundle(kind, r, &src, note, same("bundle:")),
    }
}

/// 내 기능은 addons 폴더로. 명령을 돌리는 것은 꺼진 채 붙인다: 켤 때 한 번 더 알린다.
fn addon(app: &A, r: &Staged, src: &Path, note: Value, same: Option<String>) -> Result<String, Bad> {
    let (s, root) = (&app.store, addons::root(&app.store));
    let id = same.clone().unwrap_or_else(|| pack::safe_name(r.name(), |n| root.join(n).exists()));
    let id = if addons::fits_id(&id) { id } else { format!("addon-{}", token(4).to_lowercase().replace(['-', '_'], "x")) };
    let dir = root.join(&id);
    let was_on = addons::get(s, &id).map(|a| a.on(s));
    let mut c = parse(&fs::read_to_string(src.join("addon.json")).map_err(broke)?);
    if let Some(c) = c.as_object_mut() {
        c.shift_remove("id");
    }
    c["source"] = ["from", "ver", "git", "paths", "commit", "at"].iter().filter(|k| truthy(&note[**k])).map(|k| (k.to_string(), note[*k].clone())).collect();
    if dir.exists() {
        os::trash(&dir).map_err(broke)?;
    }
    pack::copy(src, &dir).map_err(broke)?;
    let write = |c: &Value| write_file(&dir.join("addon.json"), &serde_json::to_vec_pretty(c).unwrap_or_default()).map_err(broke);
    write(&c)?;
    if addons::get(s, &id).is_some_and(|a| a.outside()) {
        c["on"] = json!(was_on.unwrap_or(false));
        write(&c)?;
    }
    Ok(format!("addon:{id}"))
}

fn servers(r: &Staged, src: &Path, note: &Value) -> Result<String, Bad> {
    let list = review::servers_in(src)?.unwrap_or_default();
    let mut first = None;
    for (name, server) in &list {
        let ours = |n: &str| super::servers::OURS.contains(&n);
        let name = pack::safe_name(name, |n| ours(n) || pack::root().join(n).exists());
        pack::keep_server(&name, server, note.clone()).map_err(broke)?;
        first.get_or_insert(name);
    }
    Ok(format!("bundle:{}", first.unwrap_or_else(|| r.name().into())))
}

/// 플러그인과 스킬은 bundle 폴더로. 옆에 다 만든 뒤 바꿔 끼운다.
fn bundle(kind: Kind, r: &Staged, src: &Path, mut note: Value, same: Option<String>) -> Result<String, Bad> {
    let root = pack::root();
    let taken = |n: &str| n == pack::MINE || root.join(n).exists() || pack::servers_dir().join(format!("{n}.json")).exists();
    // 목록에서 받은 것은 제 이름을 지킨다: 목록이 그 이름으로 받았는지 안다
    let book = shelf::find(r.name()).filter(|_| r.data["rule"].is_string()).map(|b| b.name.to_string());
    let name = same.or(book).unwrap_or_else(|| pack::safe_name(r.name(), taken));
    let (dir, new) = (root.join(&name), root.join(format!("{name}.new")));
    let _ = fs::remove_dir_all(&new);
    if kind == Kind::Plugin {
        pack::copy(src, &new).map_err(broke)?;
    } else {
        let skills = pack::skill_files(src);
        for file in &skills {
            let from = file.parent().unwrap_or(src);
            let own = if from == src { r.name().to_string() } else { from.file_name().unwrap_or_default().to_string_lossy().into_owned() };
            pack::copy(from, &new.join("skills").join(pack::safe_name(&own, |_| false))).map_err(broke)?;
        }
        pack::write_plugin(&new, &name, st(&note["about"])).map_err(broke)?;
    }
    note["sha256"] = json!(pack::seal(&new).map_err(broke)?);
    write_file(&new.join(pack::NOTE), &serde_json::to_vec_pretty(&note).unwrap_or_default()).map_err(broke)?;
    if dir.exists() {
        os::trash(&dir).map_err(broke)?;
    }
    move_to(&new, &dir).map_err(broke)?;
    Ok(format!("bundle:{name}"))
}

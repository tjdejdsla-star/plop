//! 새 판 받기(server/selfupdate.py): 하루 한 번 GitHub 릴리스를 보고, 받아 확인한 뒤 바꿔 다시 켠다. 앞 판으로 되돌리기와 지우기도 여기.
//!
//! 설치 파일로 깐 plop 만 한다. 원본에서 바로 도는 것은 아무것도 묻지 않고 꺼져 있다고만 말한다.
//! 바꾸는 일은 따로 뜬 프로그램이 한다: 윈도우는 swap, Mac 은 설치 스크립트(mac). 되돌릴 수 있게 앞 판을 updates 폴더에 남긴다.
mod fetch;
mod mac;
mod prefs;
mod release;
mod remove;
mod swap;
#[cfg(test)]
mod tests;

use crate::app::VERSION;
use crate::diag::{self, Problem};
use crate::prelude::*;
use parking_lot::Mutex;
use prefs::Prefs;
use release::{rank, Found};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;

pub use swap::main as swap;

const REPO: &str = "tjdejdsla-star/plop";
const DAY: f64 = 86400.0;
const AGAIN: f64 = 1700.0;
/// 저절로 올리는 때: 새벽 2시부터 5시 앞까지
const NIGHT: std::ops::Range<u32> = 2..5;
const LAST: &str = "selfupdate:last";
const FAIL: &str = "selfupdate:fail";
/// 저절로 올려 본 판. 한 판에 한 번만 한다
const TRIED: &str = "selfupdate:auto_tried";
const ROW: &str = "update:plop";
const MAC: bool = cfg!(target_os = "macos");

/// 지금 하는 일("다운로드 중"). 없으면 쉬는 중.
#[derive(Default)]
struct Busy(Mutex<Option<&'static str>>);

fn busy(app: &A) -> Option<&'static str> {
    *app.of::<Busy>().0.lock()
}

/// 이미 하고 있으면 false.
fn begin(app: &A, what: &'static str) -> bool {
    let b = app.of::<Busy>();
    let mut b = b.0.lock();
    let free = b.is_none();
    b.get_or_insert(what);
    free
}

fn turn(app: &A, what: Option<&'static str>) {
    *app.of::<Busy>().0.lock() = what;
    row(app);
    app.store.changed();
}

/// 설치 파일로 깐 plop 의 실행 파일. 설치 파일은 지우는 프로그램을 늘 옆에 둔다.
fn installed() -> Option<PathBuf> {
    if MAC {
        return mac::installed();
    }
    std::env::current_exe().ok().filter(|exe| exe.with_file_name("uninstall.exe").is_file())
}

fn dir() -> PathBuf {
    let d = conf::data().join("updates");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// 남겨 둔 판(높은 것부터).
fn kept(dir: &Path) -> Vec<(String, PathBuf)> {
    let version = |p: &Path| Some(p.file_name()?.to_str()?.strip_prefix("plop-")?.strip_suffix(".exe")?.to_string()).filter(|v| !v.ends_with("-setup"));
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| Some((version(&f.path())?, f.path()))).collect();
    all.sort_by_key(|(v, _)| std::cmp::Reverse(rank(v)));
    all
}

/// 되돌아갈 바로 앞 판.
fn before(dir: &Path, current: &str) -> Option<(String, PathBuf)> {
    kept(dir).into_iter().find(|(v, _)| rank(v) < rank(current))
}

/// 지금 판의 사본을 남긴다. 둘까지만.
fn keep(exe: &Path) -> Result<PathBuf, String> {
    let copy = dir().join(format!("plop-{VERSION}.exe"));
    std::fs::copy(exe, &copy).map_err(|_| "지금 판의 사본을 남기지 못했어요")?;
    for (_, old) in kept(&dir()).into_iter().filter(|(_, p)| *p != copy).skip(1) {
        let _ = std::fs::remove_file(old);
    }
    Ok(copy)
}

/// 되돌아갈 바로 앞 판의 번호.
fn last_version() -> Option<String> {
    let back = if MAC { mac::before(&dir()) } else { before(&dir(), VERSION).map(|(v, _)| v) };
    back.filter(|v| rank(v) < rank(VERSION))
}

const NOT_HERE: &str = "소스에서 직접 실행한 plop 이라 업데이트가 꺼져 있어요";

// ---------------------------------------------------------------- 보기
fn api() -> String {
    std::env::var("PLOP_UPDATE_API").unwrap_or_else(|_| "https://api.github.com".into())
}

/// 릴리스를 보고 적어 둔다. asked 가 아니면(저절로) 하루에 한 번, 확인을 끄지 않았을 때만.
fn check(app: &A, asked: bool) {
    let (s, prefs) = (&app.store, Prefs::of(&app.store));
    let last = s.get(LAST);
    // 켜자마자는 인터넷이 아직 안 이어진 PC 가 많다. 못 봤으면 하루를 기다리지 않는다
    let rest = if truthy(&last["error"]) { AGAIN } else { DAY };
    let due = prefs.check && now() - num(&last["at"]) >= rest;
    if installed().is_none() || !(asked || due) {
        return;
    }
    // 미리 보기 판을 쓰는 사람에게는 갈래와 상관없이 다음 미리 보기도 알린다
    let seen = fetch::releases(&api(), REPO).map(|all| release::newest(&all, prefs.beta || VERSION.contains("-preview.")));
    let rec = match seen {
        Ok(Some(f)) => f.record(),
        Ok(None) => json!({"at": now()}),
        Err(why) => {
            note!("새 버전을 확인하지 못했어요: {why}");
            let mut old = if last.is_object() { last } else { json!({}) };
            (old["at"], old["error"]) = (json!(now()), json!(why));
            old
        }
    };
    s.set(LAST, rec);
    row(app);
}

/// 지금보다 높은 판이 있으면 그것.
fn waiting(s: &Store) -> Option<Found> {
    Found::from(&s.get(LAST)).filter(|f| rank(&f.version) > rank(VERSION))
}

/// 이 판으로 바꾸다 멈췄으면 그 까닭. 받다가 막힌 것은 저장소에, 바꾸다 막힌 것은 파일에 남는다.
fn failed(s: &Store, version: &str) -> Option<String> {
    let v = s.get(FAIL);
    if v["ver"] == version {
        return Some(st(&v["why"]).into());
    }
    let text = std::fs::read_to_string(swap::failed()).ok()?;
    let (was, code) = text.trim().split_once(' ')?;
    let why = match code {
        "busy" => "plop 이 다 꺼지지 않아 바꾸지 못했어요",
        "setup" | "copy" => "설치 파일이 끝까지 돌지 못했어요",
        "space" => "저장 공간이 부족해요",
        _ => "새 버전이 실행되지 않았어요",
    };
    (was == version).then(|| why.into())
}

pub fn status(app: &A) -> Value {
    let (s, here, prefs) = (&app.store, installed().is_some(), Prefs::of(&app.store));
    let mut out = json!({"current": VERSION, "can": false, "busy": busy(app), "remove": here});
    if let Some(v) = last_version().filter(|_| here) {
        out["undo"] = json!(v);
    }
    out["prefs"] = prefs.show();
    if !here {
        out["say"] = json!(NOT_HERE);
        return out;
    }
    let last = s.get(LAST);
    if let Some(v) = last["latest"].as_str() {
        out["latest"] = json!(v);
    }
    out["say"] = json!("최신 버전이에요");
    if let Some(f) = waiting(s) {
        (out["can"], out["say"], out["notes"]) = (json!(true), json!("plop 새 버전이 있어요"), json!(f.notes));
        if let Some(why) = failed(s, &f.version) {
            (out["fail"], out["say"]) = (json!(why), json!("업데이트하지 못했어요"));
        }
        if let Some(plan) = plan(s, prefs, &f) {
            out["auto"] = json!(plan);
        }
    } else if truthy(&last["error"]) {
        out["say"] = json!("새 버전을 확인하지 못했어요");
    }
    out
}

/// 막힌 것 줄(state.problems)에 새 판 한 줄. 없으면 걷는다.
fn row(app: &A) {
    let now = status(app);
    if !truthy(&now["can"]) {
        return diag::clear(app, ROW);
    }
    let label = if now.get("fail").is_some() { "다시 하기" } else { "업데이트" };
    let fix: Option<diag::Fix> = busy(app).is_none().then_some((label, |app| Ok(apply(app, true)?.into())));
    // 단추의 말이 바뀌어도 다시 보이게 먼저 걷는다
    diag::clear(app, ROW);
    diag::raise(app, Problem { id: ROW.into(), kind: "update", name: "plop".into(), say: st(&now["say"]).into(), fix });
}

// ---------------------------------------------------------------- 저절로
fn ready_at(f: &Found, prefs: Prefs) -> f64 {
    f.at().unwrap_or_else(now) + prefs.delay as f64 * DAY
}

/// 저절로 올릴 때를 한 줄로.
fn plan(s: &Store, prefs: Prefs, f: &Found) -> Option<String> {
    if !prefs.night || s.get(TRIED) == f.version.as_str() {
        return None;
    }
    let left = ready_at(f, prefs) - now();
    Some(if left <= 0.0 {
        "오늘 새벽에 자동으로 업데이트해요".into()
    } else {
        format!("{}일 뒤 밤에 자동으로 업데이트해요", (left / DAY) as i64 + 1)
    })
}

fn working(s: &Store) -> bool {
    s.n("SELECT COUNT(*) FROM jobs WHERE status IN ('running','planning','queued')", []) > 0
}

/// 저절로 올릴 때인가.
fn time_to(s: &Store, f: &Found, hour: u32) -> bool {
    let prefs = Prefs::of(s);
    prefs.night && s.get(TRIED) != f.version.as_str() && ready_at(f, prefs) <= now() && NIGHT.contains(&hour) && !working(s)
}

fn round(app: &A) {
    if installed().is_none() {
        return;
    }
    let app = app.clone();
    App::thread("새 판", move || {
        check(&app, false);
        let Some(f) = waiting(&app.store).filter(|f| time_to(&app.store, f, fmt("%H", now()).parse().unwrap_or(12))) else { return };
        app.store.set(TRIED, f.version.as_str());
        if let Err(b) = apply(&app, false) {
            note!("자동으로 업데이트하지 못했어요: {}", b.msg);
        }
    });
}

// ---------------------------------------------------------------- 바꾸기
/// 받아서 바꾼다. open 이면 바꾼 뒤 창까지 연다.
fn apply(app: &A, open: bool) -> Result<Value, Bad> {
    let (Some(exe), Some(f)) = (installed(), waiting(&app.store)) else {
        return bad(409, st(&status(app)["say"]));
    };
    if !begin(app, "다운로드 중") {
        return bad(409, "이미 다운로드 중이에요");
    }
    app.store.del(FAIL);
    let _ = std::fs::remove_file(swap::failed());
    turn(app, busy(app));
    let (a, to) = (app.clone(), f.version.clone());
    App::thread("새 판", move || {
        // 잘 바뀌면 이 plop 은 그 사이 꺼진다. 여기로 돌아왔으면 바꾸지 못한 것이다
        if let Err(why) = bring(&a, &f, &exe, open) {
            note!("업데이트하지 못했어요: {why}");
            a.store.set(FAIL, json!({"at": now(), "ver": f.version, "why": head(&why, 200)}));
        }
        turn(&a, None);
    });
    Ok(json!({"ok": true, "started": "update", "to": to}))
}

fn bring(app: &A, f: &Found, exe: &Path, open: bool) -> Result<(), String> {
    let setup = dir().join(release::file(&f.version));
    fetch::download(f, &setup)?;
    if MAC {
        mac::trusted(&setup, exe).inspect_err(|_| drop(std::fs::remove_file(&setup)))?;
    }
    let copy = if MAC { None } else { Some(keep(exe)?) };
    while working(&app.store) && !app.closing() {
        turn(app, Some("하던 일을 기다리는 중"));
        std::thread::sleep(Duration::from_secs(3));
    }
    turn(app, Some("바꾸는 중"));
    crate::backup::make(app, "업데이트 전").map_err(|b| b.msg)?;
    let started = match copy {
        Some(copy) => swap::Order { exe: exe.into(), want: f.version.clone(), open, setup: Some(setup) }.start(&copy),
        None => mac::replace(&setup, &f.version),
    };
    started.and_then(|mut c| c.wait()).map_err(|_| "바꾸는 프로그램을 켜지 못했어요")?;
    Ok(())
}

/// 앞 판으로 되돌리는 프로그램을 띄운다.
fn go_back(exe: PathBuf, to: &str) -> std::io::Result<Child> {
    if MAC {
        return mac::go_back();
    }
    let (_, copy) = before(&dir(), VERSION).ok_or(std::io::ErrorKind::NotFound)?;
    swap::Order { exe, want: to.into(), open: true, setup: None }.start(&copy)
}

fn undo(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    let (Some(exe), Some(to)) = (installed(), last_version()) else {
        return bad(409, "되돌릴 이전 버전이 없어요");
    };
    if !begin(app, "바꾸는 중") {
        return bad(409, "이미 다운로드 중이에요");
    }
    app.store.set(TRIED, VERSION); // 되돌린 판이 밤에 저절로 다시 올라오지 않게
    let started = go_back(exe, &to);
    let a = app.clone();
    App::thread("되돌리기", move || {
        if let Err(e) = started.and_then(|mut c| c.wait()) {
            note!("이전 버전으로 되돌리지 못했어요: {e}");
        }
        turn(&a, None);
    });
    Ok(json!({"ok": true, "started": "undo", "to": to}).into())
}

fn settings(app: &A, rq: &Rq) -> Res {
    if Prefs::change(&app.store, &rq.json()?)? {
        app.store.del(LAST); // 갈래를 바꾸면 그 갈래의 새 판을 다시 본다
        round(app);
    }
    row(app);
    Ok(status(app).into())
}

pub const PIECE: Piece = Piece {
    name: "selfupdate",
    routes: |r| {
        r.get("/update", |app, _| Ok(status(app).into()));
        r.get("/update/settings", |app, _| Ok(status(app).into()));
        r.post("/update/settings", settings);
        r.post("/update/check", |app, rq| {
            rq.body()?;
            check(app, true);
            Ok(status(app).into())
        });
        r.post("/update/apply", |app, rq| {
            rq.body()?;
            Ok(apply(app, true)?.into())
        });
        r.post("/update/undo", undo);
        r.post("/remove", remove::remove);
    },
    start: |app| {
        row(app);
        round(app);
    },
    every: 1800,
    tick: round,
    ..Piece::NONE
};

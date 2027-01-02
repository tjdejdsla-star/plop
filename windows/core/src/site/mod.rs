//! 각자 자리(server/worksite.py): git 저장소를 고치는 일은 저마다 따로 난 작업 폴더에서 하고, 끝나면 원본에 합친다.
//! 자리는 git worktree 이고 가지 이름은 plop-<일>. 합친 것은 커밋 하나를 더 얹어 한 번에 되돌린다.
//!
//!   repo    자리를 낼 수 있는 저장소인지       open    자리 내기(copy: git 이 무시하는 파일 옮기기)
//!   merge   원본에 합치기                      undo    되돌리기
//!   settle  일이 끝났을 때 하는 것             card    합치지 못했을 때 묻는 카드
//!   tidy    치우기와 크기                      safe    사람이 고치던 것 떠 두기
//!   guide   AI 에게 자리를 알리는 말           diff    변경 창이 볼 자리와 커밋
//!   file    파일이나 덩이 하나만 되돌리기      routes  화면이 부르는 주소
//!   rec     기록                               git     git 부르기
//!   mode    맡길 때 고른 자리와 이어 쓸 가지   share   원본과 함께 쓰는 폴더
//!   clash   겹친 곳 풀기                       story   저장소의 기록
//!   spots   겹친 자리 보기                     branch  커밋 목록과 합칠 가지 바꾸기
//!   landed  원본에 들어갔는지 카드에 적을 말   both    카드에서 풀기(둘 다 살려 합치기, 마저 고치기)
//!   took    원본에 저장하지 않은 바뀜 받기     later   막던 것이 없어지면 저절로 합치기
//!   tree    자리의 파일들을 담고 되돌리기   stale   다른 일이 바꾼 것이 옛 내용으로 돌아갔는지 보기
mod both;
mod branch;
mod card;
mod clash;
mod copy;
mod diff;
mod file;
pub mod git;
mod guide;
pub mod landed;
mod later;
mod merge;
pub mod mode;
mod open;
pub(crate) mod preview;
pub mod rec;
mod repo;
mod routes;
mod safe;
mod settle;
mod share;
mod spots;
mod stale;
mod story;
mod tidy;
mod took;
pub mod tree;
mod undo;

pub use both::put;
pub(crate) use clash::{files as overlapping,redo as resolve_copy};
pub use card::KIND as ASK;
#[cfg(test)]
pub use clash::buttons as clash_buttons;
pub use diff::{views, View};
pub use file::taken;
pub use guide::{guide, review_note};
pub use later::tick as settle_held;
pub use merge::{commit, receive, FILES_KEPT};
pub use open::enter;
pub use routes::take_back;
pub use settle::{settle, Done, End, LAST, LEFT_OUT};

use crate::app::A;
use crate::http::Bad;
use crate::pieces::Piece;
use crate::store::Row;
use crate::util::*;
use crate::{conf, work};
use parking_lot::Mutex;
use rec::{owner, Rec};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// 자리들이 모이는 폴더. 한글이 든 길에서는 짓지 못하는 도구(안드로이드, C++)가 있어 영어로 둔다.
/// 작업 폴더 안이라야 AI 가 파일마다 허용을 묻지 않는다.
pub fn root() -> PathBuf {
    std::env::var_os("PLOP_SITE_ROOT").map_or_else(|| conf::work_dir().join("plop-sites"), PathBuf::from)
}

/// 지금 있는 작업 자리의 폴더들(<root>/<일 번호>/<이름>).
pub fn places() -> std::collections::HashSet<PathBuf> {
    let inside = |dir: PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir());
    inside(root()).flat_map(inside).collect()
}

/// 단추를 고를 때 보는 것.
#[derive(Clone, Default)]
pub struct Mark {
    pub held: bool,
    /// 원본과 겹쳐서 못 합쳤다
    clash: bool,
    pub can_undo: bool,
    /// 가지를 올려 합쳐 달라고 할 수 있는 저장소인가
    pub hosted: bool,
    /// 만들어 둔 PR 의 마지막 모습
    pub pr: Value,
}

/// 켜져 있는 동안 들고 있는 것.
#[derive(Default)]
pub struct Sites {
    /// 일(번호)과 저장소(길)마다 하나. 일을 먼저, 저장소를 나중에 잡는다
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    marks: Mutex<HashMap<i64, Mark>>,
    space: Mutex<Option<(f64, Value)>>,
    /// 자리를 낼 수 있는 폴더인지(본 때, 답). 줄을 볼 때마다 git 을 부르지 않게
    fits: Mutex<HashMap<PathBuf, (f64, bool)>>,
    /// 사람을 기다리는 자리를 마지막으로 다시 본 때와 그때 원본의 모습
    tried: Mutex<HashMap<i64, (later::Sign, f64)>>,
}

impl Sites {
    /// 같은 일의 기록을 둘이 함께 고치지 않게.
    fn on_job<T>(&self, job: i64, f: impl FnOnce() -> T) -> T {
        self.alone(job.to_string(), f)
    }

    /// 같은 저장소에 둘이 함께 합치지 않게.
    fn on_repo<T>(&self, origin: PathBuf, f: impl FnOnce() -> T) -> T {
        self.alone(origin.to_string_lossy().into_owned(), f)
    }

    fn alone<T>(&self, key: String, f: impl FnOnce() -> T) -> T {
        let lock = self.locks.lock().entry(key).or_default().clone();
        let _one = lock.lock();
        f()
    }

    fn mark(&self, rec: &Rec) {
        let mark = Mark { held: rec.held(), clash: settle::clashed(rec), can_undo: rec.can_undo(), hosted: rec.hosted(), pr: rec.pr() };
        self.marks.lock().insert(rec.job, mark);
    }
}

/// 이 일이 아직 도는 중이거나 줄에 섰나. 자리를 건드리면 안 된다.
fn active(app: &A, job: i64) -> bool {
    let busy = |j: &Row| ["running", "queued", "planning"].contains(&j.s("status"));
    let seated = work::running(app);
    app.store.job(job).is_some_and(|j| busy(&j)) || app.store.children(job).iter().chain(&app.store.job(job)).any(|k| seated.contains(&k.i("id")))
}

/// 일이 지금 서 있는 자리. 자리가 없으면 None.
pub fn standing(j: &Row, home: &Path) -> Option<PathBuf> {
    rec::load(owner(j)).sites.iter().find(|s| s.state.waits() && s.standing() && git::within(home, &s.origin)).map(rec::Site::stand)
}

/// 같은 파일을 함께 고치지 않게 견줄 폴더. 제 자리에서 하는 일은 서로 겹치지 않는다.
pub fn lane(app: &A, j: &Row, home: &Path) -> PathBuf {
    let own = open::suits(app, j, home) && {
        let sites = app.of::<Sites>();
        let known = sites.fits.lock().get(home).filter(|(at, _)| now() - at < 60.0).map(|x| x.1);
        known.unwrap_or_else(|| {
            let fits = repo::find(home).is_ok();
            sites.fits.lock().insert(home.into(), (now(), fits));
            fits
        })
    };
    if own {
        root().join(owner(j).to_string())
    } else {
        home.into()
    }
}

/// 손대도 되는 일인가. 도는 중이면 AI 가 그 자리를 쓰고 있다.
pub fn still(app: &A, id: i64) -> Result<(), Bad> {
    if app.store.job(id).is_none() {
        return Err(Bad::new(404, "없는 일이에요."));
    }
    if active(app, id) {
        return Err(Bad::new(409, "아직 하는 중이에요. 끝난 뒤에 다시 눌러 주세요."));
    }
    Ok(())
}

pub fn mark(app: &A, job: i64) -> Mark {
    app.of::<Sites>().marks.lock().get(&job).cloned().unwrap_or_default()
}

/// 올려 둔 PR 이 있는 일들. 새 일이 뒤에 온다.
pub fn pulls(app: &A) -> Vec<(i64, Value)> {
    let mut all: Vec<_> = app.of::<Sites>().marks.lock().iter().filter(|(_, m)| !m.pr.is_null()).map(|(job, m)| (*job, m.pr.clone())).collect();
    all.sort_by_key(|x| x.0);
    all
}

/// 자리 하나의 기록을 고친다.
pub fn amend(app: &A, job: i64, origin: &Path, f: impl FnOnce(&mut rec::Site)) {
    app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        if let Some(s) = rec.sites.iter_mut().find(|s| git::same(&s.origin, origin)) {
            f(s);
            rec::save(app, &rec);
        }
    });
}

/// 일의 자리를 모두 고친다.
pub fn each(app: &A, job: i64, f: impl FnMut(&mut rec::Site)) {
    app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        let before = json!(rec);
        rec.sites.iter_mut().for_each(f);
        if json!(rec) != before {
            rec::save(app, &rec);
        }
    });
}

/// 마지막 확인을 기다리던 자리 가운데 which 인 것의 까닭을 바꾼다.
pub fn recode(app: &A, job: i64, code: &str, which: impl Fn(&rec::Site) -> bool) {
    each(app, job, |s| {
        if s.code.as_deref() == Some(LAST.0) && which(s) {
            s.code = Some(code.into());
        }
    });
}

/// PR 이 GitHub 에서 합쳐졌으면 따로 난 자리는 할 일을 마쳤다. 가지에 담지 못한 것이 있으면 그대로 둔다.
pub fn merged_outside(app: &A, job: i64, origin: &Path) {
    let owner = app.store.job(job).map_or(job, |j| owner(&j));
    if active(app, owner) {
        return;
    }
    amend(app, owner, origin, |s| {
        if s.state.waits() && tidy::put_away(s, owner).is_ok() {
            s.settled(rec::State::Merged);
        }
    });
    card::withdraw(app, owner);
}

/// 자리에 둔 것을 원본에 넣는다(견준 안을 고른 때).
pub fn put_in(app: &A, job: i64) -> Value {
    let out = routes::merge(app, job);
    crate::turn::looked(&app.store, Some(job));
    out
}

pub fn undo_call(job: i64) -> Value {
    landed::act(job, "undo")["call"].clone()
}

/// 고르지 않은 안을 버린다. 가지는 남아 있어 되살릴 수 있다. 버린 것이 있으면 true.
pub fn leave(app: &A, job: i64) -> bool {
    let n = if still(app, job).is_ok() { routes::put_away(app, job, false).0 } else { 0 };
    card::withdraw(app, job);
    n > 0
}

/// 견줄 다른 안이 끝나지 못했다. 이 안을 넣을지만 묻는다.
pub fn only_one(app: &A, job: i64) {
    app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        rec.sites.iter_mut().filter(|s| s.code.as_deref() == Some("race")).for_each(|s| s.code = Some("alone".into()));
        rec::save(app, &rec);
    });
}

/// 끝난 카드에 더할 단추(원본 worksite.buttons).
pub fn buttons(app: &A, job: i64) -> Vec<Value> {
    let m = mark(app, job);
    let post = |id: &str, label: &str, act: &str, ask: &str| json!({"id": id, "label": label, "do": "post", "url": format!("/site/{job}/{act}"), "place": "row", "ask": ask});
    if m.held {
        let merge = || vec![post("site_merge", "그래도 합치기", "merge", "원본에 합칠까요? 나중에 되돌릴 수 있어요.")];
        let mut out = if m.clash { clash::buttons(job) } else { merge() };
        out.push(post("site_drop", "버리기", "drop", "보관 중인 변경 내용을 합치지 않고 버릴까요?"));
        return out;
    }
    if m.can_undo {
        return vec![post("site_undo", "되돌리기", "undo", "이 작업에서 원본에 합친 내용을 모두 되돌릴까요? 그 뒤에 다른 작업이 바꾼 곳은 그대로 둬요.")];
    }
    vec![]
}

fn state(app: &A, out: &mut Map<String, Value>) {
    for d in out.get_mut("done").and_then(Value::as_array_mut).into_iter().flatten().filter(|d| d["closed"].is_null()) {
        let more = d["id"].as_i64().map(|id| buttons(app, id)).unwrap_or_default();
        if let Some(next) = d["next"].as_array_mut() {
            next.extend(more);
        }
    }
}

/// 카드를 닫았다. 옛 화면에 낸 물음도 거둔다.
pub fn put_off(app: &A, job: i64) {
    card::withdraw(app, job);
}

fn start(app: &A) {
    let sites = app.of::<Sites>();
    for rec in rec::jobs().into_iter().map(rec::load) {
        sites.mark(&rec);
        landed::keep(&app.store, &rec);
    }
}

pub const PIECE: Piece = Piece {
    name: "site",
    also: &[("worksite", 1), ("diffx", 1)],
    routes: routes::routes,
    state,
    start,
    every: 1800,
    tick: tidy::sweep,
    notify: card::answered,
    ..Piece::NONE
};

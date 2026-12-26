//! 큰 영상의 가벼운 판(server/mediaout.py 의 phone_video·light_video). 집 밖의 기기는 영상을 다 받은 뒤에 틀어서, 느린 통신에서는 받다가 끊긴다.
//! 원본은 orig=1, raw=1, download=1 로 그대로 받는다. 바꿀 도구가 없는 곳에서는 늘 원본을 준다.
use super::files::Found;
use super::viewable;
use crate::app::App;
use crate::http::{Peer, Rq};
use crate::link::WAY;
use crate::os::media;
use crate::util::*;
use parking_lot::{Condvar, Mutex};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

const MB: u64 = 1024 * 1024;
/// 이보다 작은 영상은 그대로 보낸다
const BIG: u64 = 6 * MB;
/// 긴 영상도 이쯤에 맞춘다
const GOAL: u64 = 24 * MB;
/// 처음 여는 사람이 기다리는 가장 긴 시간. 넘으면 이번에는 원본
const WAIT: Duration = Duration::from_secs(25);
/// 원본으로 보내기 시작한 영상은 이만큼(초) 원본으로 보낸다. 이어 받는 조각이 다른 파일에서 오지 않게
const WHOLE: f64 = 600.0;
/// 이만큼 안 본 것은 지운다. 다시 열면 다시 만든다
const KEEP: Duration = Duration::from_secs(30 * 86400);
const END: &str = "light.mp4";

type How = fn(&Path, &Path) -> bool;

#[derive(Default)]
struct Making {
    now: HashSet<PathBuf>,
    whole: HashMap<PathBuf, f64>,
}

static MAKING: LazyLock<Mutex<Making>> = LazyLock::new(Mutex::default);
static DONE: Condvar = Condvar::new();

/// 집 밖의 기기가 보려고 연 큰 영상이면 가벼운 판.
pub fn of(rq: &Rq, f: &Found) -> Option<Found> {
    let far = matches!(rq.from, Peer::Phone(_)) && rq.header(WAY) != Some("lan");
    if f.kind != "video" || !far || ["orig", "raw", "download"].iter().any(|k| rq.q_on(k)) {
        return None;
    }
    let at = place(&f.path)?;
    if MAKING.lock().whole.get(&at).is_some_and(|until| *until > now()) {
        return None;
    }
    make(&f.path, &at, shrink);
    let got = wait(&at, WAIT);
    if got.is_none() && rq.header("range").is_some() {
        let mut m = MAKING.lock();
        m.whole.retain(|_, until| *until > now());
        m.whole.insert(at, now() + WHOLE);
    }
    got.map(|path| Found { path, kind: "video", ctype: "video/mp4" })
}

/// 일이 남긴 큰 영상은 미리 만들어 둔다. 알림을 누르고 들어왔을 때 기다리지 않게.
pub fn ahead(f: &Found) {
    if let Some(at) = place(&f.path).filter(|_| f.kind == "video" && media::HERE) {
        make(&f.path, &at, shrink);
    }
}

fn shrink(from: &Path, to: &Path) -> bool {
    media::light(from, to, GOAL)
}

fn size(at: &Path) -> u64 {
    at.metadata().map_or(0, |m| m.len())
}

/// 큰 영상의 가벼운 판을 둘 자리.
fn place(from: &Path) -> Option<PathBuf> {
    viewable::kept(from, END).filter(|_| size(from) >= BIG)
}

/// 줄여 봤지만 별로 줄지 않은 영상이라는 표시.
fn as_is(at: &Path) -> PathBuf {
    at.with_extension("asis")
}

/// 뒤에서 만든다. 한 번에 하나씩만.
fn make(from: &Path, at: &Path, how: How) {
    if at.is_file() || as_is(at).is_file() || !MAKING.lock().now.insert(at.into()) {
        return;
    }
    let (from, at) = (from.to_path_buf(), at.to_path_buf());
    App::thread("가벼운 영상", move || {
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock();
        tidy(&at);
        let made = viewable::make(at.clone(), |to| how(&from, to) && size(to) * 10 < size(&from) * 7);
        if made.is_none() {
            let _ = write_file(&as_is(&at), b"");
        }
        drop(one);
        MAKING.lock().now.remove(&at);
        DONE.notify_all();
    });
}

fn wait(at: &Path, most: Duration) -> Option<PathBuf> {
    let end = Instant::now() + most;
    let mut m = MAKING.lock();
    while m.now.contains(at) && !DONE.wait_until(&mut m, end).timed_out() {}
    drop(m);
    // 본 때를 남겨 자주 보는 것은 지우지 않는다
    let seen = fs::File::options().append(true).open(at).and_then(|f| f.set_modified(SystemTime::now()));
    seen.is_ok().then(|| at.into())
}

fn tidy(at: &Path) {
    for p in fs::read_dir(at.parent().unwrap_or(at)).into_iter().flatten().flatten().map(|e| e.path()) {
        let ours = [END, "light.asis"].iter().any(|end| p.to_string_lossy().ends_with(end));
        let old = || p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > KEEP));
        if ours && old() {
            let _ = fs::remove_file(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(name: &str, mb: u64) -> PathBuf {
        let at = crate::temp::folder("light").join(name);
        fs::File::create(&at).unwrap().set_len(mb * MB).unwrap();
        at
    }

    fn cut(_: &Path, to: &Path) -> bool {
        std::thread::sleep(Duration::from_millis(60));
        fs::write(to, b"small").is_ok()
    }

    #[test]
    fn a_big_film_gets_a_light_one_and_old_ones_go_away() {
        crate::temp::data("light");
        assert!(place(&film("a.mp4", 5)).is_none(), "작은 영상");
        let from = film("b.mp4", 8);
        let at = place(&from).unwrap();
        make(&from, &at, cut);
        assert!(wait(&at, Duration::ZERO).is_none(), "기다려 주지 않으면 이번에는 원본");
        assert_eq!(wait(&at, WAIT), Some(at.clone()));
        fs::File::options().append(true).open(&at).unwrap().set_modified(SystemTime::now() - KEEP * 2).unwrap();
        tidy(&at);
        assert!(!at.exists());
    }

    #[test]
    fn a_film_that_hardly_shrinks_is_tried_once() {
        crate::temp::data("light-asis");
        let from = film("c.mp4", 8);
        let at = place(&from).unwrap();
        make(&from, &at, |from, to| fs::copy(from, to).is_ok());
        assert!(wait(&at, WAIT).is_none() && as_is(&at).is_file());
        make(&from, &at, cut);
        assert!(wait(&at, WAIT).is_none(), "다시 해 보지 않는다");
    }

    #[test]
    fn only_a_device_far_away_gets_it() {
        crate::temp::data("light-far");
        let f = Found { path: film("d.mp4", 8), kind: "video", ctype: "video/mp4" };
        fs::create_dir_all(place(&f.path).unwrap().parent().unwrap()).unwrap();
        fs::write(place(&f.path).unwrap(), b"small").unwrap();
        let ask = |uri: &str, way: &'static str, from: Peer| {
            let heads = [(axum::http::HeaderName::from_static(WAY), axum::http::HeaderValue::from_static(way))].into_iter().collect();
            of(&Rq::new("GET", uri, heads, Default::default(), from), &f).is_some()
        };
        let phone = || Peer::Phone("시험".into());
        assert!(ask("/jobs/1/file", "relay", phone()));
        assert!(!ask("/jobs/1/file", "lan", phone()) && !ask("/jobs/1/file?orig=1", "relay", phone()) && !ask("/jobs/1/file?download=1", "relay", phone()));
        assert!(!ask("/jobs/1/file", "relay", Peer::Local(([127, 0, 0, 1], 1).into())));
    }
}

//! 이 PC 의 파일 찾기: 찾는 폴더를 직접 훑어 이름이 맞는 것을 새것부터. 말한 그대로가 없으면 비슷한 것을 찾는다.
use super::query::{read, Ask};
use super::{day_text, root_name, roots, slashed, ticket, NEVER};
use crate::conf;
use crate::util::*;
use serde_json::{json, Value};
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// 파일을 이만큼 보았으면 그만
const MOST: usize = 1_000_000;
const TIME: Duration = Duration::from_secs(6);
/// 한꺼번에 훑는 손
const HANDS: usize = 8;
/// 겉은 폴더지만 속을 펼쳐 볼 것이 아닌 것
const PACK: [&str; 5] = [".app", ".xcodeproj", ".framework", ".bundle", ".lproj"];
/// 화면 찍은 것의 이름(plain 을 거친 꼴)
const SHOTS: [&str; 4] = ["스크린샷", "screenshot", "캡처", "capture"];
/// 찾을 말이 없으면 이만큼만 본다(날)
const DAYS: i64 = 30;

fn exts(kind: &str) -> &'static [&'static str] {
    match kind {
        "image" | "shot" => &["png", "jpg", "jpeg", "heic", "gif", "webp", "tiff", "bmp"],
        "pdf" => &["pdf"],
        "hwp" => &["hwp", "hwpx"],
        "sheet" => &["xlsx", "xls", "csv"],
        "slide" => &["pptx", "ppt"],
        "video" => &["mp4", "mov", "m4v", "webm"],
        "audio" => &["m4a", "mp3", "wav", "aac", "ogg", "oga", "opus", "flac"],
        _ => &[],
    }
}

/// 화면이 고를 그림: image, video, audio, pdf, html, text, file
fn kind_of(p: &Path) -> &'static str {
    let e = ext(p);
    let is = |k: &str| exts(k).contains(&e.as_str());
    match e.as_str() {
        "svg" => "image",
        _ if is("image") => "image",
        _ if is("video") => "video",
        _ if is("audio") => "audio",
        "pdf" => "pdf",
        "html" => "html",
        "md" | "txt" | "csv" | "json" => "text",
        _ => "file",
    }
}

/// 견줄 이름: 띄어쓰기·밑줄·줄표·점은 없는 셈 친다.
fn plain(name: &str) -> String {
    nfc(name).chars().filter(|c| !c.is_whitespace() && !"_-·.".contains(*c)).collect::<String>().to_lowercase()
}

/// 찾은 파일 하나.
struct Hit {
    /// 낱말이 몇 개 들었나: 폴더 이름까지, 파일 이름에만
    score: (u32, u32),
    at: f64,
    size: u64,
    path: PathBuf,
}

/// 이름 하나에 든 것. 폴더의 것은 그 안의 파일이 물려받는다.
#[derive(Clone, Copy, Default)]
struct Named {
    /// 든 낱말마다 한 자리씩
    words: u32,
    /// 화면 찍은 것이라고 적혀 있다
    shot: bool,
}

impl std::ops::BitOr for Named {
    type Output = Named;
    fn bitor(self, b: Named) -> Named {
        Named { words: self.words | b.words, shot: self.shot || b.shot }
    }
}

/// 훑을 폴더 하나
struct Dir {
    path: PathBuf,
    named: Named,
}

/// 훑으며 모은 것
#[derive(Default)]
struct Got {
    /// 파일 이름에 모든 낱말이 든 것
    exact: Vec<Hit>,
    /// 하나도 없을 때 보일 비슷한 것. 낱말이 가장 많이 든 것만 남긴다
    near: Vec<Hit>,
    dirs: Vec<Dir>,
}

impl Got {
    fn keep_near(&mut self, hit: Hit) {
        match self.near.first().map(|h| h.score.0) {
            Some(most) if most > hit.score.0 => return,
            Some(most) if most < hit.score.0 => self.near.clear(),
            _ => {}
        }
        self.near.push(hit);
    }

    fn join(mut self, other: Got) -> Got {
        self.exact.extend(other.exact);
        self.dirs.extend(other.dirs);
        for hit in other.near {
            self.keep_near(hit);
        }
        self
    }
}

struct Walk<'a> {
    roots: &'a [PathBuf],
    ask: &'a Ask,
    words: Vec<String>,
    end: Instant,
    seen: AtomicUsize,
    /// 꼭 맞는 것이 나왔다. 그 뒤로 비슷한 것은 모으지 않는다
    sure: AtomicBool,
}

impl<'a> Walk<'a> {
    fn new(roots: &'a [PathBuf], ask: &'a Ask, end: Instant) -> Self {
        let words = ask.words.iter().map(|w| plain(w)).collect();
        Walk { roots, ask, words, end, seen: AtomicUsize::new(0), sure: AtomicBool::new(false) }
    }

    /// 많이 맞은 것부터, 같으면 새것부터.
    fn run(&self) -> Vec<Hit> {
        let start = |r: &PathBuf| Dir { path: r.clone(), named: Named::default() };
        let mut all = Got { dirs: self.roots.iter().map(start).collect(), ..Default::default() };
        while !all.dirs.is_empty() && !self.is_over() {
            all = self.floor(std::mem::take(&mut all.dirs)).into_iter().fold(all, Got::join);
        }
        let mut hits = if all.exact.is_empty() { all.near } else { all.exact };
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(b.at.total_cmp(&a.at)));
        hits
    }

    /// 같은 깊이의 폴더들을 여럿이 나눠 본다.
    fn floor(&self, dirs: Vec<Dir>) -> Vec<Got> {
        let next = AtomicUsize::new(0);
        let work = || {
            let mut got = Got::default();
            while let Some(dir) = dirs.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| !self.is_over()) {
                self.look(dir, &mut got);
            }
            got
        };
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(HANDS).min(dirs.len());
        std::thread::scope(|s| {
            let others: Vec<_> = (1..hands).map(|_| s.spawn(work)).collect();
            let mine = work();
            others.into_iter().filter_map(|h| h.join().ok()).chain([mine]).collect()
        })
    }

    fn is_over(&self) -> bool {
        self.seen.load(Ordering::Relaxed) > MOST || Instant::now() > self.end
    }

    fn look(&self, dir: &Dir, got: &mut Got) {
        let mut seen = 0;
        for e in std::fs::read_dir(&dir.path).into_iter().flatten().flatten() {
            let (raw, Ok(kind)) = (e.file_name(), e.file_type()) else { continue };
            let name = raw.to_string_lossy();
            if kind.is_symlink() || NEVER.is_match(&name) {
                continue;
            }
            if !kind.is_dir() {
                seen += 1;
                self.file(&e, &name, dir.named, got);
            } else if !PACK.iter().any(|p| name.ends_with(p)) {
                let path = e.path();
                if !self.roots.contains(&path) {
                    got.dirs.push(Dir { path, named: dir.named | self.named(&name) });
                }
            }
        }
        self.seen.fetch_add(seen, Ordering::Relaxed);
    }

    fn named(&self, name: &str) -> Named {
        if self.words.is_empty() && self.ask.kind != Some("shot") {
            return Named::default();
        }
        let name = plain(name);
        let words = self.words.iter().enumerate().filter(|(_, w)| name.contains(w.as_str())).map(|(i, _)| 1 << i).sum();
        Named { words, shot: SHOTS.iter().any(|w| name.contains(w)) }
    }

    fn file(&self, e: &DirEntry, name: &str, folder: Named, got: &mut Got) {
        if self.ask.kind.is_some_and(|k| !exts(k).contains(&ext(name).as_str())) {
            return;
        }
        let own = self.named(name);
        let all = folder | own;
        let score = (all.words.count_ones(), own.words.count_ones());
        let exact = score.1 as usize == self.words.len();
        if !exact && (score.0 == 0 || self.sure.load(Ordering::Relaxed)) {
            return;
        }
        let Some((at, size)) = e.metadata().ok().and_then(|m| Some((changed(&m)?, m.len()))) else { return };
        if self.ask.since.is_some_and(|t| at < t) || self.ask.until.is_some_and(|t| at >= t) {
            return;
        }
        let path = e.path();
        if self.ask.kind == Some("shot") && !all.shot && !crate::os::is_screenshot(&path) {
            return;
        }
        let hit = Hit { score, at, size, path };
        if exact {
            self.sure.store(true, Ordering::Relaxed);
            got.exact.push(hit);
        } else {
            got.keep_near(hit);
        }
    }
}

fn changed(meta: &std::fs::Metadata) -> Option<f64> {
    Some(meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64())
}

/// 자리를 아는 파일 하나.
pub fn one(path: PathBuf) -> Option<Value> {
    let meta = path.metadata().ok()?;
    item(&Hit { score: (0, 0), at: changed(&meta)?, size: meta.len(), path }, &roots())
}

/// "작업 폴더 › 벽화"
fn place(p: &Path, roots: &[PathBuf]) -> String {
    let dir = p.parent().unwrap_or(p);
    let Some(root) = roots.iter().find(|r| dir.starts_with(r)) else { return slashed(dir) };
    match dir.strip_prefix(root).ok().and_then(|r| r.file_name()) {
        Some(last) => format!("{} › {}", root_name(root), last.to_string_lossy()),
        None => root_name(root),
    }
}

fn item(h: &Hit, roots: &[PathBuf]) -> Option<Value> {
    let url = format!("/found/{}", ticket(&h.path)?);
    let kind = kind_of(&h.path);
    let name = h.path.file_name()?.to_string_lossy().into_owned();
    let mut d = json!({"name": name, "where": place(&h.path, roots), "at": h.at as i64, "day": day_text(h.at), "kind": kind, "size": h.size, "url": url});
    if kind == "image" {
        d["thumb"] = json!(format!("{url}/thumb"));
    }
    Some(d)
}

/// 찾을 곳을 짚은 말("다운로드 폴더에서")이면 그 폴더와 나머지 말.
fn pointed(q: &str, all: &[PathBuf]) -> Option<(PathBuf, String)> {
    const PLACES: [(&[&str], &[&str]); 4] = [
        (&["다운로드", "downloads"], &["Downloads"]),
        (&["바탕 화면", "바탕화면", "데스크탑", "데스크톱", "desktop"], &["Desktop", "바탕 화면"]),
        (&["문서 폴더", "documents"], &["Documents", "문서"]),
        (&["작업 폴더"], &[]),
    ];
    let low = q.to_lowercase();
    PLACES.iter().find_map(|(says, dirs)| {
        let said = says.iter().find(|w| low.contains(*w))?;
        let after = low[low.find(said)? + said.len()..].trim_start();
        // "데스크탑 앱 시안"처럼 이름의 한 부분이면 자리가 아니다
        if !(said.contains("폴더") || ["폴더", "안", "에서", "에 ", "의 ", "쪽"].iter().any(|t| after.starts_with(t))) {
            return None;
        }
        let dir = match dirs {
            [] => conf::work_dir().canonicalize().ok(),
            _ => all.iter().find(|r| r.file_name().is_some_and(|n| dirs.contains(&n.to_string_lossy().as_ref()))).cloned(),
        }?;
        let rest = after
            .trim_start_matches("폴더")
            .trim_start_matches("안")
            .trim_start_matches("쪽")
            .trim_start_matches("에서")
            .trim_start_matches("에")
            .trim_start_matches("의");
        let before = &low[..low.find(said)?];
        Some((dir, one_line(&format!("{before} {rest}"))))
    })
}

pub fn find(q: &str, photo: bool, limit: usize) -> Value {
    let all = roots();
    let there = pointed(q, &all);
    let mut ask = read(there.as_ref().map_or(q, |t| &t.1));
    if photo && !matches!(ask.kind, Some("image" | "shot")) {
        ask.kind = Some("image");
    }
    let days = (ask.words.is_empty() && ask.since.is_none()).then_some(DAYS);
    if let Some(d) = days {
        ask.since = Some(now() - d as f64 * 86400.0);
    }
    let end = Instant::now() + TIME;
    let mut out = Value::Null;
    // 짚은 폴더부터, 거기 없으면 모든 폴더
    for roots in there.iter().map(|t| vec![t.0.clone()]).chain([all]) {
        let hits = Walk::new(&roots, &ask, end).run();
        let near = hits.first().is_some_and(|h| (h.score.0 as usize) < ask.words.len());
        let items: Vec<Value> = hits.iter().take(limit).filter_map(|h| item(h, &roots)).collect();
        let done = !items.is_empty();
        out = json!({
            "items": items, "total": hits.len(), "words": ask.words, "when": ask.when, "kind": ask.kind, "days": days, "loose": near,
            "places": roots.iter().map(|r| root_name(r)).collect::<Vec<_>>(),
        });
        if done {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 지어낸 폴더에서 찾은 이름들
    fn looked(dir: &Path, q: &str) -> Vec<String> {
        let hits = Walk::new(&[dir.to_path_buf()], &read(q), Instant::now() + TIME).run();
        let mut names: Vec<String> = hits.iter().map(|h| h.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn made(name: &str, files: &[&str]) -> PathBuf {
        let dir = crate::temp::folder(name);
        for p in files {
            write_file(&dir.join(p), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn a_file_is_found_by_its_name_then_by_its_folder() {
        let dir = made("find", &["여행/제주_일정.xlsx", "여행/숙소.txt", "여행/표/값.txt", "node_modules/제주 일정.js", "여행.app/숙소.txt", "기타/메모.txt"]);
        assert_eq!(looked(&dir, "제주 일정"), ["제주_일정.xlsx"]);
        assert_eq!(looked(&dir, "여행 숙소"), ["숙소.txt"]);
        assert_eq!(looked(&dir, "여행"), ["값.txt", "숙소.txt", "제주_일정.xlsx"]);
        assert!(looked(&dir, "제주 pdf").is_empty());
    }

    #[test]
    fn a_name_spelled_in_pieces_is_found_too() {
        // "여행 일정" 을 자모로 푼 것. 파인더와 사파리가 이렇게 적는다
        let dir = made("find-nfd", &["\u{110b}\u{1167}\u{1112}\u{1162}\u{11bc} \u{110b}\u{1175}\u{11af}\u{110c}\u{1165}\u{11bc}.txt"]);
        assert_eq!(looked(&dir, "여행 일정").len(), 1);
        assert_eq!(looked(&dir, "여행 숙소").len(), 1);
    }

    #[test]
    fn a_screenshot_is_known_by_its_name_or_its_folder() {
        let dir = made("find-shot", &["스크린샷 1.png", "Screenshots/가을.png", "가을.png", "스크린샷.txt"]);
        assert_eq!(looked(&dir, "스크린샷"), ["가을.png", "스크린샷 1.png"]);
    }

    #[test]
    fn a_place_is_a_place_only_when_said_so() {
        let all = vec![PathBuf::from("/집/Downloads"), PathBuf::from("/집/Desktop")];
        assert_eq!(pointed("다운로드 폴더에서 영수증", &all), Some((all[0].clone(), "영수증".into())));
        assert_eq!(pointed("데스크탑 앱 시안", &all), None);
    }
}

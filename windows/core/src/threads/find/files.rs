//! 이 PC 의 파일 찾기: 찾는 폴더를 직접 훑어 이름이 맞는 것을 새것부터. 말한 그대로가 없으면 비슷한 것을 찾는다.
use super::query::{read, Ask};
use super::{day_text, root_name, roots, slashed, ticket, NEVER};
use crate::conf;
use crate::util::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MOST: usize = 30_000;
const TIME: Duration = Duration::from_secs(6);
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
    let e = super::ext_of(p);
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
    name.chars().filter(|c| !c.is_whitespace() && !"_-·.".contains(*c)).collect::<String>().to_lowercase()
}

/// 찾은 파일 하나.
struct Hit {
    /// 낱말이 몇 개 들었나: 폴더 이름까지, 파일 이름에만
    score: (usize, usize),
    at: f64,
    size: u64,
    path: PathBuf,
}

/// 폴더들을 훑는다. 너무 많거나 오래 걸리면 거기까지.
fn walk(roots: &[PathBuf], ask: &Ask, loose: bool, end: Instant) -> Vec<Hit> {
    let words: Vec<String> = ask.words.iter().map(|w| plain(w)).collect();
    let (mut out, mut seen) = (vec![], 0);
    let mut todo: Vec<(PathBuf, usize)> = roots.iter().enumerate().map(|(i, r)| (r.clone(), i)).rev().collect();
    while let Some((dir, root)) = todo.pop() {
        if seen > MOST || Instant::now() > end {
            break;
        }
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (path, Ok(kind)) = (e.path(), e.file_type()) else { continue };
            let rel = slashed(path.strip_prefix(&roots[root]).unwrap_or(&path));
            if NEVER.is_match(&rel) || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !roots.contains(&path) {
                    todo.push((path, root));
                }
                continue;
            }
            seen += 1;
            out.extend(hit(path, &rel, ask, &words, loose));
        }
    }
    out
}

fn hit(path: PathBuf, rel: &str, ask: &Ask, words: &[String], loose: bool) -> Option<Hit> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    if ask.kind.is_some_and(|k| !exts(k).contains(&super::ext_of(&path).as_str())) {
        return None;
    }
    if ask.kind == Some("shot") && !["스크린샷", "screenshot", "캡처", "capture"].iter().any(|w| rel.to_lowercase().contains(w)) {
        return None;
    }
    let count = |text: &str| words.iter().filter(|w| text.contains(w.as_str())).count();
    let score = (count(&plain(rel)), count(&plain(&name)));
    if if loose { score.0 == 0 } else { score.1 < words.len() } {
        return None;
    }
    let meta = path.metadata().ok()?;
    let at = changed(&meta)?;
    let on_time = ask.since.is_none_or(|t| at >= t) && ask.until.is_none_or(|t| at < t);
    on_time.then_some(Hit { score, at, size: meta.len(), path })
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
    let ways: &[bool] = if ask.words.is_empty() { &[false] } else { &[false, true] };
    let mut out = Value::Null;
    // 짚은 폴더부터, 거기 없으면 모든 폴더
    for roots in there.iter().map(|t| vec![t.0.clone()]).chain([all]) {
        for loose in ways {
            let hits = best(walk(&roots, &ask, *loose, end), *loose);
            let near = *loose && hits.first().is_some_and(|h| h.score.0 < ask.words.len());
            let items: Vec<Value> = hits.iter().take(limit).filter_map(|h| item(h, &roots)).collect();
            let done = !items.is_empty();
            out = json!({
                "items": items, "total": hits.len(), "words": ask.words, "when": ask.when, "kind": ask.kind, "days": days, "loose": near,
                "places": roots.iter().map(|r| root_name(r)).collect::<Vec<_>>(),
            });
            if done {
                return out;
            }
        }
    }
    out
}

/// 많이 맞은 것부터, 같으면 새것부터. 비슷한 것을 찾을 때는 가장 많이 맞은 것만.
fn best(mut hits: Vec<Hit>, loose: bool) -> Vec<Hit> {
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(b.at.total_cmp(&a.at)));
    if let Some(most) = hits.first().map(|h| h.score.0).filter(|_| loose) {
        hits.retain(|h| h.score.0 == most);
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_found_by_its_name_then_by_its_folder() {
        let dir = std::env::temp_dir().join(format!("plop-find-{}", token(6)));
        for p in ["여행/제주_일정.xlsx", "여행/숙소.txt", "node_modules/제주 일정.js", "기타/메모.txt"] {
            write_file(&dir.join(p), b"x").unwrap();
        }
        let look = |q: &str, loose| {
            let hits = best(walk(std::slice::from_ref(&dir), &read(q), loose, Instant::now() + TIME), loose);
            hits.iter().map(|h| h.path.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        assert_eq!(look("제주 일정", false), ["제주_일정.xlsx"]);
        assert!(look("여행 숙소", false).is_empty());
        assert_eq!(look("여행 숙소", true), ["숙소.txt"]);
        assert!(look("제주 pdf", false).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_place_is_a_place_only_when_said_so() {
        let all = vec![PathBuf::from("/집/Downloads"), PathBuf::from("/집/Desktop")];
        assert_eq!(pointed("다운로드 폴더에서 영수증", &all), Some((all[0].clone(), "영수증".into())));
        assert_eq!(pointed("데스크탑 앱 시안", &all), None);
    }
}

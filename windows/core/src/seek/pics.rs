//! 쪽마다 대표 그림을 받아 폴더에 두고 출처를 적는다. 그림을 보고 골라야 하는 조사(디자인)에 쓴다.
use super::hand::Hand;
use super::robots::Guide;
use super::{all, closed, host, sheet};
use crate::prelude::*;
use crate::reading::net::{Web, FILE, TEXT};
use crate::reading::{self, html::signs, html::Html, link, page};
use crate::{conf, toolkit};
use regex::Regex;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

const MOST: usize = 24;
const HANDS: usize = 6;
const NOTE: &str = "출처.md";
const SHEET: &str = "모아보기.jpg";
/// 대표 그림과, 본문 그림의 가장 작은 크기. 본문의 작은 단추 그림은 뺀다
const SMALL: (usize, usize) = (5_000, 20_000);

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    STORE = r"apps\.apple\.com/(\w\w)/.*?id(\d+)";
    PICTURE = r"(?i)\.(?:jpe?g|png|webp|gif)(?:[?#]|$)";
    TINY = r"(?i)logo|icon|avatar|profile|sprite|banner|pixel|emoji|blank|\.svg";
    IMG = r"(?i)<img\b[^>]*>";
    PAIR = r#"(?s)([\w-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#;
    SIZED = r"(\S+)\s+([\d.]+)[wx](?:\W|$)";
    OURS = r"^\d+\.\w+$";
}

/// 받은 그림 하나.
struct Shot {
    title: String,
    from: String,
    raw: Vec<u8>,
    ext: &'static str,
}

pub fn take(web: &Web, hand: Option<&Hand>, urls: &[String], folder: &Path, most: usize, each: usize) -> Result<String, String> {
    let folder = room(folder)?;
    let guide = Guide::default();
    let urls: Vec<String> = urls.iter().take(MOST).map(|u| link::trim(u).to_string()).collect();
    let given = hand.map(|h| h.shots(&urls.iter().filter(|u| h.may(u)).collect::<Vec<_>>())).unwrap_or_default();
    let find = |u: &String| match given.iter().find(|(url, ..)| url == u) {
        Some((_, title, pictures)) => (title.clone(), pictures.clone()),
        None => find(web, &guide, u, each).unwrap_or_default(),
    };
    let shots: Vec<Shot> = all(HANDS, &urls, |u| shoot(web, u, find(u), each)).into_iter().flatten().take(most).collect();
    if shots.is_empty() {
        return Ok("받을 수 있는 그림이 없었다(사이트가 막아 두었거나 대표 그림이 없다)".into());
    }
    let had = ours(&folder).len();
    let (mut said, mut note) = (vec![], std::fs::read_to_string(folder.join(NOTE)).unwrap_or_default());
    for (n, s) in shots.iter().enumerate() {
        let name = format!("{:02}.{}", had + n + 1, s.ext);
        let path = folder.join(&name);
        write_file(&path, &s.raw).map_err(|e| format!("그림을 저장하지 못했다({e})"))?;
        let title = if s.title.is_empty() { host(&s.from) } else { s.title.clone() };
        note += &format!("- {name}: [{title}]({})\n", s.from);
        said.push(format!("{} | {} | {}", path.display(), s.title, s.from));
    }
    write_file(&folder.join(NOTE), note.as_bytes()).map_err(|e| format!("출처를 적지 못했다({e})"))?;
    let every = ours(&folder);
    if every.len() > 1 {
        match sheet::draw(&every[every.len().saturating_sub(MOST)..], &folder.join(SHEET)) {
            Ok(()) => said.insert(0, format!("[모아 본 한 장] {}", folder.join(SHEET).display())),
            Err(e) => note!("그림을 한 장에 모으지 못했어요: {e}"),
        }
    }
    Ok(said.join("\n"))
}

/// 이 도구가 담아 둔 그림들, 번호 차례로.
fn ours(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<PathBuf> = all.filter(|p| p.file_name().is_some_and(|n| OURS.is_match(&n.to_string_lossy()))).collect();
    all.sort();
    all
}

/// 그림을 두어도 되는 폴더인가. 작업 폴더나 임시 자리 안이고, 비었거나 이 도구가 쓰던 곳.
fn room(folder: &Path) -> Result<PathBuf, String> {
    let folder = real(folder).ok_or("그림은 작업 폴더 안에만 둔다")?;
    let tops = [conf::work_dir(), std::env::temp_dir(), "/tmp".into()].map(|p| real(&p));
    let inside = tops.iter().flatten().any(|t| folder.starts_with(t) && folder != *t);
    if !inside || real(&conf::data()).is_some_and(|d| folder.starts_with(d)) || toolkit::ours(&folder) {
        return Err("그림은 작업 폴더 안에만 둔다".into());
    }
    let used = std::fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some());
    if used && !folder.join(NOTE).is_file() {
        return Err("다른 것이 든 폴더다. 새 폴더를 적는다".into());
    }
    std::fs::create_dir_all(&folder).map_err(|e| format!("폴더를 만들지 못했다({e})"))?;
    Ok(folder)
}

/// 바로 가기를 따라간 진짜 자리. 아직 없는 끝은 그대로 붙인다.
fn real(path: &Path) -> Option<PathBuf> {
    if path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let there = path.ancestors().find(|p| p.exists())?;
    let rest = path.strip_prefix(there).ok()?;
    let there = std::fs::canonicalize(there).ok()?;
    Some(if rest.as_os_str().is_empty() { there } else { there.join(rest) })
}

/// 쪽 하나의 그림들을 받는다.
fn shoot(web: &Web, url: &str, (title, places): (String, Vec<String>), each: usize) -> Vec<Shot> {
    let store = STORE.is_match(url);
    let mut out: Vec<Shot> = vec![];
    for at in places {
        if out.len() >= each.max(if store { 3 } else { 1 }) {
            break;
        }
        let Ok(got) = web.within(Duration::from_secs(15)).from(url).get(&at, &FILE) else { continue };
        // 대표 그림이 본문에도 있다
        let again = out.iter().any(|s| s.raw.len() == got.body.len());
        let least = if out.is_empty() { SMALL.0 } else { SMALL.1 };
        if let Some(ext) = reading::picture(&got.body).filter(|_| !again && got.body.len() > least) {
            out.push(Shot { title: title.clone(), from: url.into(), raw: got.body, ext });
        }
    }
    out
}

/// 쪽의 제목과 그림 주소들. App Store 는 화면 사진 셋, 그림 주소를 바로 주면 그것.
fn find(web: &Web, guide: &Guide, url: &str, each: usize) -> Option<(String, Vec<String>)> {
    if let Some(c) = STORE.captures(url) {
        let got = web.get(&format!("https://itunes.apple.com/lookup?country={}&id={}", &c[1], &c[2]), &reading::net::ANY).ok()?;
        let app = parse(&String::from_utf8_lossy(&got.body))["results"][0].take();
        return Some((st(&app["trackName"]).into(), app["screenshotUrls"].as_array()?.iter().take(3).map(|u| st(u).into()).collect()));
    }
    if closed(url).is_some() || !guide.allows(web, url) {
        return None;
    }
    if PICTURE.is_match(url) {
        return Some((String::new(), vec![url.into()]));
    }
    let got = web.get(url, &TEXT).ok()?;
    let text = page::decoded(&got);
    let h = Html::new(&text);
    let mut places: Vec<String> = page::whole(&got.url, &h.meta(&["og:image", "twitter:image"])).into_iter().collect();
    if each > 1 || places.is_empty() {
        places.extend(in_body(&text, &got.url).into_iter().take(each * 2));
    }
    Some((h.title(), places))
}

/// 본문에 놓인 그림들(나온 차례대로, 그림마다 가장 큰 것). 로고와 작은 것은 뺀다.
pub fn in_body(text: &str, url: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for tag in IMG.find_iter(text) {
        let pairs: Vec<(String, String)> =
            PAIR.captures_iter(tag.as_str()).map(|c| (c[1].to_lowercase(), signs(c.get(2).or(c.get(3)).map_or("", |m| m.as_str())))).collect();
        let get = |k: &str| pairs.iter().find(|(n, v)| n == k && !v.is_empty()).map(|(_, v)| v.clone());
        let sizes = get("srcset").or_else(|| get("data-srcset")).unwrap_or_default();
        let sized = SIZED.captures_iter(&sizes).filter_map(|c| Some((c[2].parse::<f64>().ok()?, c[1].trim_start_matches(',').to_string())));
        let widest = sized.reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|(_, u)| u);
        let Some(at) = widest.or_else(|| get("data-original")).or_else(|| get("data-src")).or_else(|| get("src")) else { continue };
        let narrow = get("width").and_then(|w| w.parse::<u32>().ok()).is_some_and(|w| w < 200);
        if narrow || at.starts_with("data:") || TINY.is_match(&at) {
            continue;
        }
        if let Some(at) = page::whole(url, &at).filter(|at| !out.contains(at)) {
            out.push(at);
        }
    }
    out
}

//! 어느 화면에서나 열리는 꼴(server/server.py 의 _svg_png, server/mediaout.py 의 playable_audio).
//! 아이폰과 Mac 앱은 SVG 를 그림으로 열지 못하고, 브라우저는 AIFF 와 CAF 를 틀지 못한다. 바꿀 도구가 없는 곳에서는 파일 그대로 준다.
use super::files::Found;
use super::plain::{grp, rx, sub};
use super::{hwp, light, thumbs};
use crate::conf;
use crate::http::Rq;
use crate::os::media;
use crate::util::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// SVG 를 그리는 크기(긴 변)
const SIDE: u32 = 1600;
/// 이보다 큰 소리는 줄여 담는다
const LONG: u64 = 5 * 1024 * 1024;
const RARE: [&str; 3] = ["aif", "aiff", "caf"];

rx!(ROOT, r"(?is)<svg\b[^>]*>");
rx!(PLACED, r#"(?i)\s(?:x|y|width|height)\s*=\s*(?:"[^"]*"|'[^']*')"#);
rx!(BOX, r#"(?i)\bviewBox\s*=\s*["']\s*[-\d.]+[\s,]+[-\d.]+[\s,]+([\d.]+)[\s,]+([\d.]+)"#);
rx!(WIDE, r#"(?i)\swidth\s*=\s*["']([\d.]+)(?:px)?["']"#);
rx!(TALL, r#"(?i)\sheight\s*=\s*["']([\d.]+)(?:px)?["']"#);

/// 칸 하나에 볼 길을 더한다: 페이지와 영상의 첫 모습, 어디서나 틀 수 있는 소리, 한글 문서의 미리 보기.
pub fn tag(mut item: Value) -> Value {
    let url = st(&item["url"]).to_string();
    match st(&item["kind"]) {
        "page" | "video" if thumbs::system_preview(&ext(st(&item["name"]))) => item["thumb"] = json!(thumbs::at(&url)),
        "audio" if media::HERE && RARE.contains(&ext(st(&item["name"])).as_str()) => item["play_url"] = json!(format!("{url}?play=1")),
        _ => {}
    }
    hwp::tag(item)
}

/// 화면에 내줄 꼴. raw=1 이나 download=1 이면 원본 그대로, 소리는 play=1 일 때만, 영상은 집 밖에서 볼 때만 바꾼다.
pub fn of(rq: &Rq, f: Found) -> Found {
    let kind = ext(&f.path);
    let easy = match f.kind {
        "image" if kind == "svg" && !rq.q_on("raw") && !rq.q_on("download") => picture(&f.path).map(|path| Found { path, kind: "image", ctype: "image/png" }),
        "audio" if RARE.contains(&kind.as_str()) && rq.q_on("play") => sound(&f.path),
        "video" if media::HERE => light::of(rq, &f),
        _ => None,
    };
    easy.unwrap_or(f)
}

/// 바꾼 것을 두는 자리. 파일을 고치면 이름이 달라져 새로 만든다.
pub(super) fn kept(from: &Path, end: &str) -> Option<PathBuf> {
    let m = from.metadata().ok()?;
    let key = sha256_hex(format!("{}|{:?}|{}", from.display(), m.modified().ok()?, m.len()).as_bytes());
    Some(conf::data().join(thumbs::KEPT).join(format!("{}.{end}", &key[..20])))
}

/// 없으면 만든다. 만들다 만 것이 남지 않게 다 만든 다음에 제 이름을 준다.
pub(super) fn make(at: PathBuf, how: impl FnOnce(&Path) -> bool) -> Option<PathBuf> {
    if at.is_file() {
        return Some(at);
    }
    std::fs::create_dir_all(at.parent()?).ok()?;
    let part = at.with_extension(format!("{}.{}", token(6), ext(&at)));
    let ok = how(&part) && move_to(&part, &at).is_ok();
    let _ = std::fs::remove_file(&part);
    ok.then_some(at)
}

fn sound(from: &Path) -> Option<Found> {
    if !media::HERE {
        return None;
    }
    let (end, ctype, into): (_, _, fn(&Path, &Path) -> bool) =
        if from.metadata().ok()?.len() > LONG { ("m4a", "audio/mp4", media::m4a) } else { ("wav", "audio/wav", media::wav) };
    Some(Found { path: make(kept(from, end)?, |to| into(from, to))?, kind: "audio", ctype })
}

/// SVG 를 그린 PNG.
pub fn picture(svg: &Path) -> Option<PathBuf> {
    if !media::HERE {
        return None;
    }
    make(kept(svg, "png")?, |to| {
        let Some((sheet, w, h)) = squared(&String::from_utf8_lossy(&std::fs::read(svg).unwrap_or_default())) else { return media::drawn(svg, to, SIDE) };
        let one = to.with_extension("svg");
        let ok = std::fs::write(&one, sheet).is_ok() && media::drawn(&one, to, SIDE) && cut(to, w, h);
        let _ = std::fs::remove_file(&one);
        ok
    })
}

/// 훑어보기는 네모난 자리의 너비에 맞춰 그려서 긴 그림은 아래가 잘린다. 긴 변을 맞춘 네모 안에 넣고 그림이 차지하는 크기를 함께 준다.
/// 크기를 모르는 그림이면 None.
fn squared(svg: &str) -> Option<(String, u32, u32)> {
    let root = ROOT.find(svg).ok()??;
    let num = |re: &fancy_regex::Regex, n: usize| grp(&re.captures(root.as_str()).ok()??, n).parse::<f64>().ok().filter(|v| *v > 0.0);
    let (w, h) = num(&BOX, 1).zip(num(&BOX, 2)).or_else(|| num(&WIDE, 1).zip(num(&TALL, 1)))?;
    let scale = SIDE as f64 / w.max(h);
    let sized = sub(&PLACED, root.as_str(), |_| String::new()).replacen("<svg", &format!(r#"<svg width="{w}" height="{h}""#), 1);
    let sheet = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIDE}" height="{SIDE}" viewBox="0 0 {SIDE} {SIDE}"><g transform="scale({scale:.6})">{sized}{}</g></svg>"#,
        &svg[root.end()..]
    );
    let long = |v: f64| ((v * scale).round() as u32).clamp(1, SIDE);
    Some((sheet, long(w), long(h)))
}

/// 왼쪽 위의 w × h 만 남긴다. 네모의 변을 SIDE 로 보고 잰다.
fn cut(png: &Path, w: u32, h: u32) -> bool {
    let Ok(img) = image::open(png) else { return false };
    let side = img.width();
    let long = |v: u32| (v as u64 * side as u64 / SIDE as u64).max(1) as u32;
    img.crop_imm(0, 0, long(w), long(h)).save(png).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_keeps_its_shape_inside_a_square() {
        let (sheet, w, h) = squared(r#"<?xml version="1.0"?><svg viewBox="0 0 200 800" width='100%' style="x"><g width="3"/></svg>"#).unwrap();
        assert_eq!((w, h), (400, 1600));
        assert!(sheet.contains(r#"scale(2.000000)"><svg width="200" height="800" viewBox="0 0 200 800" style="x"><g width="3"/></svg></g></svg>"#), "{sheet}");
        assert_eq!(squared(r#"<svg width="300px" height="150">"#).map(|s| (s.1, s.2)), Some((1600, 800)));
        assert!(squared("<svg><path/></svg>").is_none() && squared("글").is_none());
    }

    #[test]
    fn only_what_needs_another_form_gets_one() {
        let video = tag(json!({"kind": "video", "url": "/jobs/3/file", "name": "a.mp4"}));
        let sound = |name: &str| tag(json!({"kind": "audio", "url": "/done/3/show/0", "name": name}))["play_url"].clone();
        assert_eq!(sound("a.mp3"), Value::Null);
        let webm = tag(json!({"kind":"video","url":"/jobs/3/file","name":"clip.WEBM"}));
        assert_eq!(webm["thumb"], Value::Null);
        assert_eq!(webm["url"], "/jobs/3/file");
        let here = |v: &str| if media::HERE { json!(v) } else { Value::Null };
        assert_eq!((video["thumb"].clone(), sound("a.AIFF")), (here("/done/3/thumb"), here("/done/3/show/0?play=1")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_sound_browsers_cannot_play_becomes_a_wav() {
        crate::temp::data("viewable");
        let got = sound(Path::new("/System/Library/Sounds/Basso.aiff")).unwrap();
        assert!(got.ctype == "audio/wav" && std::fs::read(&got.path).unwrap().starts_with(b"RIFF"));
    }
}

//! 글 덩이에 찾아 둔 사진과 영상을 끼우고, 영상과 링크가 든 줄을 알아본다.
use super::read::URL;
use super::{look, on};
use crate::util::st;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 답 하나에서 트는 영상
pub(super) const VIDEOS: usize = 2;

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\[([^\]\n]*)\]\(({URL})\)")).expect("고정 정규식"));
static SOLO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^\*{{0,2}}(?:\[([^\]\n]*)\]\(({URL})\)|<?({URL})>?)\*{{0,2}}\.?$")).expect("고정 정규식"));
static TUBE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"https?://(?:www\.|m\.)?(?:youtube\.com/(?:watch\?(?:[^\s&]+&)*v=|shorts/|live/)|youtu\.be/)([A-Za-z0-9_-]{11})").expect("고정 정규식")
});

/// 글에 든 영상의 이름표(유튜브의 열한 글자), 나온 차례로 하나씩.
pub(super) fn videos(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in TUBE.captures_iter(text) {
        if out.len() < VIDEOS && !out.contains(&c[1].to_string()) {
            out.push(c[1].into());
        }
    }
    out
}

/// 유튜브 주소가 있는 줄에 video, 줄 전체가 링크 하나면 link 를 단다.
pub fn links(blocks: &mut [Value]) {
    if !on() {
        return;
    }
    let mut seen: Vec<String> = vec![];
    for b in blocks.iter_mut().filter(|b| ["p", "li"].contains(&st(&b["t"]))) {
        let text = st(&b["text"]).trim().to_string();
        let solo = SOLO.captures(&text);
        let part = |i: usize| solo.as_ref().and_then(|c| c.get(i)).map_or("", |m| m.as_str());
        match TUBE.captures(&text) {
            Some(t) if seen.len() < VIDEOS && !seen.iter().any(|v| *v == t[1]) => {
                let label = LINK.captures_iter(&text).find(|c| c[2].contains(&t[1])).map(|c| c[1].to_string()).filter(|l| !l.is_empty());
                let url = format!("https://www.youtube.com/watch?v={}", &t[1]);
                b["video"] = json!({"url": url, "id": t[1], "title": label.unwrap_or("영상".into())});
                if solo.is_some() {
                    b["video"]["solo"] = json!(true);
                }
                seen.push(t[1].into());
            }
            None if solo.is_some() => {
                let url = if part(2).is_empty() { part(3) } else { part(2) };
                let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
                let site = host.strip_prefix("www.").unwrap_or(&host);
                let title = if part(1).is_empty() || part(1) == url { site } else { part(1) };
                b["link"] = json!({"url": url, "title": title, "site": site});
            }
            _ => {}
        }
    }
}

/// 찾아 둔 것 가운데 카드에 보일 칸
const SHOWN: [&str; 8] = ["photo", "src", "ratio", "addr", "tel", "map", "lat", "lon"];

/// 찾아 둔 것(seek 의 rich)을 끼운다. 카드의 모양은 사진이 있는지 보고 다시 고른다.
pub fn fill(blocks: &mut [Value], rich: &Value) {
    let mut n = 0; // 답에 나온 차례대로 센 것(read::entries)
    let mut put = |x: &mut Value| {
        for key in SHOWN {
            if let Some(v) = rich["items"][n].get(key).filter(|v| !v.is_null()) {
                x[key] = v.clone();
            }
        }
        n += 1;
        n - 1
    };
    for b in blocks {
        if let Some(items) = b.get_mut("items").and_then(Value::as_array_mut) {
            let mut pins = vec![];
            for x in items.iter_mut() {
                let n = put(x);
                if let Some(p) = rich["map"]["pins"].as_array().into_iter().flatten().find(|p| p["card"] == n) {
                    pins.push(json!({"no": pins.len() + 1, "name": x["name"], "x": p["x"], "y": p["y"], "lat": x["lat"], "lon": x["lon"]}));
                    x["no"] = json!(pins.len());
                }
            }
            let shape = look::choose(st(&b["kind"]), st(&b["ask"]), b["items"].as_array().map_or(&[], Vec::as_slice), false);
            b["look"] = json!(shape);
            let flip = shape == "flip"; // 사진만 보려는 답이다. 갈 곳은 사진을 누르면 나온다
            if flip || pins.len() == 1 {
                let unnumber = |x: &mut Value| drop(x.as_object_mut().and_then(|x| x.shift_remove("no")));
                b["items"].as_array_mut().into_iter().flatten().for_each(unnumber);
                // 하나뿐이면 번호가 필요 없다
            }
            if !flip && !pins.is_empty() {
                b["map"] = json!({"light": rich["map"]["light"], "dark": rich["map"]["dark"], "pins": pins});
            }
        } else if let Some(list) = b.get_mut("versus").and_then(Value::as_array_mut) {
            for x in list {
                put(x);
            }
        } else if let Some(id) = b["video"]["id"].as_str().map(String::from) {
            match rich["videos"][&id].as_object() {
                Some(v) => v.iter().for_each(|(key, v)| b["video"][key] = v.clone()),
                None => drop(b.as_object_mut().and_then(|b| b.shift_remove("video"))), // 찾아보니 없는 영상은 글로만 둔다
            }
        }
    }
}

/// Mac 판은 그림을 답에 딸린 차례(at 부터)로 가리켰다. 그것을 주소로 바꾼다. 지금 없는 그림은 뗀다.
pub fn carried(rich: &mut Value, urls: &[Value]) {
    let base = rich.as_object_mut().and_then(|r| r.shift_remove("at")).map_or(0, |v| crate::util::int(&v));
    let swap = |of: &mut Value, key: &str| {
        let Some(n) = of.get(key).and_then(Value::as_i64) else { return };
        match urls.get((base + n) as usize).filter(|u| !u.is_null()) {
            Some(url) => of[key] = url.clone(),
            None => drop(of.as_object_mut().and_then(|o| o.shift_remove(key))),
        }
    };
    rich["items"].as_array_mut().into_iter().flatten().for_each(|x| swap(x, "photo"));
    rich["videos"].as_object_mut().into_iter().flat_map(|v| v.values_mut()).for_each(|v| swap(v, "thumb"));
    if rich["map"].is_object() {
        ["light", "dark"].iter().for_each(|k| swap(&mut rich["map"], k));
        if rich["map"]["light"].is_null() || rich["map"]["dark"].is_null() {
            rich.as_object_mut().map(|r| r.shift_remove("map"));
        }
    }
}

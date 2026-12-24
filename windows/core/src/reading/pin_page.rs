//! 핀터레스트의 쪽과 새 글 목록에서 뽑는다. 자료는 쪽 안의 스크립트에 실려 오고, 없으면 미리 보기에 쓰라고 적어 둔 것을 쓴다.
use super::html::{self, Html};
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    ANSWER = r#"__PWS_RELAY_REGISTER_COMPLETED_REQUEST__\("[^"]*",\s*"#;
    PROPS = r#"(?s)<script[^>]*id="__PWS_(?:INITIAL_PROPS|DATA)__"[^>]*>(.*?)</script>"#;
    PICTURE = r"(?i)https://i\.pinimg\.com/(originals|1200x|736x|564x|474x)/[0-9a-f]{2}/[0-9a-f]{2}/[0-9a-f]{2}/([0-9a-f]{32})\.(?:jpg|jpeg|png|gif|webp)";
    SMALL = r"i\.pinimg\.com/\d+x\d*(?:_RS)?/";
    ITEM = r"(?s)<item>(.*?)</item>";
    LINK = r"(?s)<link>(.*?)</link>";
    TITLE = r"(?s)<title>(.*?)</title>";
    ABOUT = r"(?s)<description>(.*?)</description>";
    // 만든 사람이 쓰지 않은 핀에 핀터레스트가 채워 넣는 말
    FILLER = r"(?i)[^.。]*님이 찾은 핀입니다\.?|Pinterest에서 회원님만의 핀을 찾아 저장하세요\.?|This Pin was discovered by [^.]*\.?|Discover \(and save!\) your own Pins on Pinterest\.?";
}

#[derive(Debug, Default)]
pub(super) struct Pin {
    pub title: String,
    /// 첫 장이 대표 그림
    pub pictures: Vec<String>,
    /// (무엇, 그 글)
    facts: Vec<(&'static str, String)>,
}

#[derive(Debug, Default)]
pub(super) struct Board {
    pub title: String,
    facts: Vec<(&'static str, String)>,
}

/// 목록의 핀 하나
#[derive(Debug, PartialEq)]
pub(super) struct Item {
    pub title: String,
    pub url: String,
    pub picture: String,
}

fn lines(facts: &[(&str, String)]) -> String {
    facts.iter().filter(|f| !f.1.is_empty()).map(|(k, v)| format!("{k}: {v}\n")).collect()
}

impl Pin {
    pub fn lines(&self) -> String {
        lines(&self.facts)
    }
}

impl Board {
    pub fn lines(&self) -> String {
        lines(&self.facts)
    }
}

/// 비어 있지 않은 첫 글.
fn first(list: &[&Value], most: usize) -> String {
    list.iter().map(|v| html::words(st(v))).find(|s| !s.is_empty()).map(|s| head(&s, most)).unwrap_or_default()
}

fn names(v: &Value, most: usize, of: impl Fn(&Value) -> &str) -> String {
    v.as_array().into_iter().flatten().map(of).filter(|s| !s.is_empty()).take(most).collect::<Vec<_>>().join(", ")
}

/// 쪽에 실려 온 그 핀의 자료. 여러 번 나뉘어 오면 큰 것부터 채운다.
fn data(page: &str, id: &str) -> Value {
    let answers = ANSWER.find_iter(page).filter_map(|m| serde_json::Deserializer::from_str(&page[m.end()..]).into_iter::<Value>().next()?.ok());
    let mut pins: Vec<Map<String, Value>> = vec![];
    for answer in answers {
        for (name, q) in answer["data"].as_object().into_iter().flatten() {
            if let Some(d) = q["data"].as_object().filter(|d| name.starts_with("v3GetPinQuery") && d.contains_key("entityId")) {
                pins.push(d.clone());
            }
        }
    }
    // 목록에서 온 주소는 번호가 아닌 이름이라, 그럴 때는 쪽이 말하는 핀을 쓴다
    let own = pins.iter().any(|p| p["entityId"] == id);
    pins.retain(|p| !own || p["entityId"] == id);
    pins.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let mut all = Map::new();
    for (k, v) in pins.into_iter().flatten().filter(|(_, v)| truthy(v)) {
        all.entry(k).or_insert(v);
    }
    all.into()
}

pub(super) fn pin(page: &str, id: &str) -> Option<Pin> {
    let (d, h) = (data(page, id), Html::new(page));
    let title = first(&[&d["title"], &d["gridTitle"], &d["closeupUnifiedTitle"], &json!(h.title())], 300);
    let main = [st(&d["images_orig"]["url"]), st(&d["imageLargeUrl"]), &h.meta(&["og:image"])].into_iter().find(|u| !u.is_empty())?.to_string();
    let about = [&d["closeupUnifiedDescription"], &d["description"], &d["richMetadata"]["description"], &d["seoDescription"]];
    let about = FILLER.replace_all(&first(&about, 2000), " ").trim().to_string();
    let (board, by) = (&d["board"], first(&[&d["closeupUnifiedAttribution"]["fullName"], &d["nativeCreator"]["fullName"]], 80));
    let by = [by, first(&[&d["pinner"]["fullName"], &d["pinner"]["username"]], 80)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / ");
    let size = match (int(&d["images_orig"]["width"]), int(&d["images_orig"]["height"])) {
        (w, h) if w > 0 && h > 0 => format!("원본 {w}x{h}"),
        _ => String::new(),
    };
    let film = if truthy(&d["videos"]) { "영상 핀(그림은 표지)" } else { "" };
    let color = st(&d["dominantColor"]);
    let color = if color.is_empty() { String::new() } else { format!("대표 색 {color}") };
    let facts = vec![
        ("설명", about),
        ("그림 설명", first(&[&d["autoAltText"], &d["altText"]], 600)),
        ("핀터레스트가 붙인 낱말", names(&d["pinJoin"]["visualAnnotation"], 12, st)),
        ("분류", names(&d["pinJoin"]["seoBreadcrumbs"], 4, |b| st(&b["name"]))),
        ("만든 곳 / 저장한 사람", by),
        ("보드", first(&[&board["name"]], 80)),
        ("원래 출처", first(&[&d["link"], &d["trackedLink"]], 600)),
        ("정보", [color, size, film.into()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")),
    ];
    let mut pictures = vec![main];
    pictures.extend(others(&json!([d["carouselData"], d["storyPinData"]]).to_string(), &pictures[0]));
    Some(Pin { title, pictures, facts })
}

/// 넘겨 보는 핀의 나머지 그림. 같은 그림은 가장 큰 것 하나만.
fn others(raw: &str, main: &str) -> Vec<String> {
    let rank = |size: &str| ["474x", "564x", "736x", "1200x", "originals"].iter().position(|s| *s == size).unwrap_or(0);
    let mut best: Vec<(String, usize, String)> = vec![];
    for c in PICTURE.captures_iter(raw).filter(|c| !main.contains(&c[2])) {
        let new = (c[2].to_string(), rank(&c[1]), c[0].to_string());
        match best.iter_mut().find(|b| b.0 == new.0) {
            Some(b) if b.1 < new.1 => *b = new,
            Some(_) => {}
            None => best.push(new),
        }
    }
    best.into_iter().map(|b| b.2).collect()
}

pub(super) fn board(page: &str, key: &str) -> Board {
    let slug = format!("/{key}/");
    let info = PROPS.captures_iter(page).find_map(|c| find(&parse(&c[1]), &|v| v["url"] == slug.as_str() && v["name"].is_string())).unwrap_or_default();
    let count = int(&info["pin_count"]);
    let title = Html::new(page).title();
    let title = title.trim_end_matches(" on Pinterest").trim_start_matches("Pinterest 상의 ");
    Board {
        title: first(&[&info["name"], &json!(title)], 200),
        facts: vec![
            ("만든 사람", first(&[&info["owner"]["full_name"], &info["owner"]["username"]], 80)),
            ("설명", first(&[&info["description"]], 1000)),
            ("핀 수", if count > 0 { count.to_string() } else { String::new() }),
        ],
    }
}

/// 자료 어딘가에서 맞는 것 하나.
fn find(v: &Value, want: &dyn Fn(&Value) -> bool) -> Option<Value> {
    if v.is_object() && want(v) {
        return Some(v.clone());
    }
    match v {
        Value::Object(o) => o.values().find_map(|v| find(v, want)),
        Value::Array(a) => a.iter().find_map(|v| find(v, want)),
        _ => None,
    }
}

/// 새 글 목록. 작은 그림의 주소는 보기 좋은 크기로 바꾼다.
pub(super) fn items(feed: &str, most: usize) -> Vec<Item> {
    let one = |rx: &Regex, s: &str| rx.captures(s).map(|c| c[1].trim().to_string()).unwrap_or_default();
    let item = |c: regex::Captures| {
        let about = html::signs(&one(&ABOUT, &c[1]));
        let picture = about.split("src=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        let title = html::words(&html::signs(&one(&TITLE, &c[1])));
        let title = if title.is_empty() { html::words(&about) } else { title };
        Item { title: head(&title, 200), url: one(&LINK, &c[1]), picture: SMALL.replace(picture, "i.pinimg.com/736x/").into_owned() }
    };
    ITEM.captures_iter(feed).map(item).take(most).collect()
}

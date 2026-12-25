//! 답의 블록과 영상에 붙일 사진을 한꺼번에 찾는다. 답이 끝날 때 한 번이고, 때가 되면 찾은 만큼만 보인다.
use super::fill::videos;
use super::on;
use super::read::{entries, Card, Kind};
use super::spot::{self, Look, Spots};
use crate::prelude::*;
use crate::reading::net::{Web, TEXT};
use crate::reading::photos::{self, Pic};
use crate::threads::find;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 답 하나에 사진을 찾아 붙이는 카드
const CARDS: usize = 6;
/// 카드 하나에 견줘 보는 사진
const PICS: usize = 5;
const WAIT: Duration = Duration::from_secs(7);
/// 후보 사진의 속을 보는 때
const PEEK: Duration = Duration::from_secs(3);

/// 찾은 것: 답 아래에도 띄울 그림(talk.media, "in": "cards")과, 덩이에 끼울 것(fill).
pub struct Found {
    pub media: Vec<Value>,
    pub rich: Value,
}

/// 인터넷에 보내도 되는 말만 남기는 문. 둘째는 인터넷에서 찾은 말만 되는가.
pub type Gate<'a> = &'a dyn Fn(&str, bool) -> Option<String>;

/// 붙일 것이 없는 답이면 None.
pub fn enrich(web: &Web, ans: &str, gate: Gate) -> Option<Found> {
    enrich_with(web, ans, gate, spot::tool())
}

pub(super) fn enrich_with(web: &Web, ans: &str, gate: Gate, tool: Option<PathBuf>) -> Option<Found> {
    let (cards, tubes) = (entries(ans), videos(ans));
    if !on() || (cards.is_empty() && tubes.is_empty()) {
        return None;
    }
    let end = Instant::now() + WAIT;
    let asks = asks(&cards, gate);
    let pics: Vec<_> = asks.iter().map(|a| a.pic.clone().map(|q| later(web, move |w| photos::candidates(w, &q, PICS)))).collect();
    let plays: Vec<_> = tubes.into_iter().map(|id| (id.clone(), later(web, move |w| tube(w, &id)))).collect();
    let (at, names): (Vec<usize>, Vec<String>) = asks.iter().enumerate().filter_map(|(i, a)| Some((i, a.spot.clone()?))).unzip();
    let spots = tool.clone().filter(|_| !names.is_empty()).map(|t| {
        let names = names.clone();
        later(web, move |_| spot::find(&t, &names, end.saturating_duration_since(Instant::now())))
    });
    let rows: Vec<Vec<Pic>> = pics.into_iter().map(|p| p.and_then(|p| wait(&p, end)).unwrap_or_default()).collect();
    let (media, mut items) = put_photos(&cards, seen(tool.as_deref(), rows, end));
    let found = spots.and_then(|s| wait(&s, end)).unwrap_or_default();
    for (n, (i, name)) in at.iter().zip(&names).enumerate() {
        place(&mut items[*i], name, found.places.get(n).unwrap_or(&Value::Null));
    }
    let played = plays.iter().filter_map(|(id, p)| Some((id.clone(), wait(p, end)??))).collect::<Map<_, _>>();
    let mut rich = json!({"items": items, "videos": played});
    if let Some(map) = pinned(found, &at) {
        rich["map"] = map;
    }
    Some(Found { media, rich })
}

/// 카드마다 후보 사진과 그 속. 속을 볼 수 없으면 모두 0 이라 모양과 찾은 차례만으로 고른다.
fn seen(tool: Option<&Path>, rows: Vec<Vec<Pic>>, end: Instant) -> Vec<Vec<(Pic, Look)>> {
    let paths = || rows.iter().map(|r| r.iter().map(|p| p.path.clone()).collect()).collect::<Vec<Vec<PathBuf>>>();
    let choice = rows.iter().any(|r| r.len() > 1); // 고를 것이 있을 때만 본다
    let mut looks = tool.filter(|_| choice).map(|t| spot::look(t, &paths(), PEEK.min(end.saturating_duration_since(Instant::now())))).unwrap_or_default();
    looks.resize(rows.len(), vec![]);
    let pair = |(row, mut look): (Vec<Pic>, Vec<Look>)| {
        look.resize(row.len(), Look::default());
        row.into_iter().zip(look).collect()
    };
    rows.into_iter().zip(looks).map(pair).collect()
}

/// 카드마다 사진 한 장씩, 같은 사진은 한 번만 → (답에 딸릴 그림, 카드에 끼울 칸).
fn put_photos(cards: &[(Kind, Card)], rows: Vec<Vec<(Pic, Look)>>) -> (Vec<Value>, Vec<Value>) {
    let (mut media, mut used, mut items) = (vec![], vec![], vec![]);
    for ((kind, card), mut row) in cards.iter().zip(rows) {
        row.retain(|(p, _)| !used.contains(&p.path));
        let mut item = json!({});
        if let Some((pic, shown)) = best(row, *kind, card).and_then(|p| shown(&p.path, &card.name).map(|m| (p, m))) {
            item = json!({"photo": shown["url"], "src": pic.source, "ratio": (pic.ratio() * 1000.0).round() / 1000.0});
            used.push(pic.path);
            media.push(shown);
        }
        items.push(item);
    }
    (media, items)
}

fn place(item: &mut Value, name: &str, found: &Value) {
    for key in ["addr", "tel", "lat", "lon"] {
        if truthy(&found[key]) {
            item[key] = found[key].clone();
        }
    }
    item["map"] = json!(spot::link(name, found));
}

/// 지도의 핀이 가리키는 것을 찾은 차례에서 카드의 차례로 바꾼다.
fn pinned(found: Spots, at: &[usize]) -> Option<Value> {
    let mut map = found.map?;
    let pin = |p: &Value| Some(json!({"card": at.get(int(&p["i"]) as usize)?, "x": p["x"], "y": p["y"]}));
    map["pins"] = map["pins"].as_array()?.iter().filter_map(pin).collect();
    Some(map)
}

/// 카드 하나로 인터넷에 물을 말.
#[derive(Default)]
struct Ask {
    pic: Option<String>,
    spot: Option<String>,
}

fn asks(cards: &[(Kind, Card)], gate: Gate) -> Vec<Ask> {
    let mut left = CARDS;
    let ask = |(kind, card): &(Kind, Card)| {
        if card.find.is_empty() || left == 0 {
            return Ask::default();
        }
        left -= 1;
        // 일정에는 사용자의 병원과 학원도 적힌다. 인터넷에서 찾은 곳만 찾는다
        let plan = *kind == Kind::Plan;
        let may = |s: &str| gate(s, plan).or_else(|| gate(&card.name, plan));
        let place = matches!(kind, Kind::Place | Kind::Plan);
        Ask { pic: may(if *kind == Kind::Place { &card.name } else { &card.find }), spot: place.then(|| may(&card.find)).flatten() }
    };
    cards.iter().map(ask).collect()
}

/// 뒤에서 한다. 늦은 것을 기다리지 않게 결과는 문으로 받는다.
fn later<T: Send + 'static>(web: &Web, f: impl FnOnce(&Web) -> T + Send + 'static) -> Receiver<T> {
    let (out, got) = channel();
    let web = web.clone();
    App::thread("카드 사진 찾기", move || drop(out.send(f(&web)))); // 이미 떠났으면 버린다
    got
}

fn wait<T>(got: &Receiver<T>, end: Instant) -> Option<T> {
    got.recv_timeout(end.saturating_duration_since(Instant::now())).ok()
}

/// 후보 가운데 붙일 그림. 글자가 덮은 것, 사진이 아닌 것, 모양이 안 맞는 것, 곳인데 사람만 보이는 것은 뒤로, 나머지는 찾은 차례대로.
/// 포스터와 표지는 선 그림이 맞고 원래 글자가 있다.
fn best(rows: Vec<(Pic, Look)>, kind: Kind, card: &Card) -> Option<Pic> {
    static TALL: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)포스터|표지|책|poster|cover").expect("고정 정규식"));
    let tall = TALL.is_match(&card.find);
    let place = matches!(kind, Kind::Place | Kind::Plan);
    let cost = |(k, (p, [words, odd, people])): &(usize, (Pic, Look))| {
        let r = p.ratio();
        let (off, seen) = match tall {
            true => ((r - 0.7).abs() * 2.0, words.min(1.0)),
            false => ((0.9 - r).max(0.0) + (r - 2.0).max(0.0), (words * 4.0).min(1.0) + odd),
        };
        off.min(1.0) + seen + if place { *people } else { 0.0 } + *k as f64 * 0.08
    };
    rows.into_iter().enumerate().min_by(|a, b| cost(a).total_cmp(&cost(b))).map(|(_, (pic, _))| pic)
}

/// 받아 둔 그림을 답 아래에 띄우는 꼴로. 받아 둔 파일의 이름은 뜻 없는 글자라 이름을 새로 단다.
fn shown(path: &Path, name: &str) -> Option<Value> {
    let f = find::one(path)?;
    Some(json!({"kind": f["kind"], "url": f["url"], "thumb": f["thumb"], "name": format!("{name}.{}", ext(path)), "caption": name, "in": "cards"}))
}

/// 영상의 제목과 첫 장면. 없는 영상이면 None.
fn tube(web: &Web, id: &str) -> Option<Value> {
    let got = web.get(&format!("https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v={id}"), &TEXT).ok()?;
    let told: Value = serde_json::from_slice(&got.body).ok()?;
    let pic = ["maxresdefault", "hqdefault"].iter().find_map(|size| photos::fetch(web, &format!("https://i.ytimg.com/vi/{id}/{size}.jpg"), String::new()));
    let thumb = pic.and_then(|p| find::one(&p.path)).map(|f| f["url"].clone()).unwrap_or_default();
    let mut out = json!({});
    for (key, v) in [("title", json!(head(st(&told["title"]), 120))), ("by", json!(head(st(&told["author_name"]), 60))), ("thumb", thumb)] {
        if truthy(&v) {
            out[key] = v;
        }
    }
    Some(out)
}

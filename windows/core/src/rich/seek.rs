//! 답의 블록과 영상에 붙일 사진을 한꺼번에 찾는다. 답이 끝날 때 한 번이고, 때가 되면 찾은 만큼만 보인다.
use super::fill::videos;
use super::on;
use super::read::{entries, Card, Kind};
use crate::prelude::*;
use crate::reading::net::{Web, TEXT};
use crate::reading::photos::{self, Pic};
use crate::threads::find;
use regex::Regex;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 답 하나에 사진을 찾아 붙이는 카드
const CARDS: usize = 6;
/// 카드 하나에 견줘 보는 사진
const PICS: usize = 5;
const WAIT: Duration = Duration::from_secs(7);

/// 찾은 것: 답 아래에도 띄울 그림(talk.media, "in": "cards")과, 덩이에 끼울 것(fill).
pub struct Found {
    pub media: Vec<Value>,
    pub rich: Value,
}

/// 인터넷에 보내도 되는 말만 남기는 문. 둘째는 인터넷에서 찾은 말만 되는가.
pub type Gate<'a> = &'a dyn Fn(&str, bool) -> Option<String>;

/// 붙일 것이 없는 답이면 None.
pub fn enrich(web: &Web, ans: &str, gate: Gate) -> Option<Found> {
    let (cards, tubes) = (entries(ans), videos(ans));
    if !on() || (cards.is_empty() && tubes.is_empty()) {
        return None;
    }
    let end = Instant::now() + WAIT;
    let asks = asks(&cards, gate);
    let pics: Vec<_> = asks.iter().map(|a| a.pic.clone().map(|q| later(web, move |w| photos::candidates(w, &q, PICS)))).collect();
    let plays: Vec<_> = tubes.into_iter().map(|id| (id.clone(), later(web, move |w| tube(w, &id)))).collect();
    let (mut media, mut used, mut items) = (vec![], vec![], vec![]);
    for (((_, card), ask), pic) in cards.iter().zip(&asks).zip(pics) {
        let mut item = json!({});
        let mut rows = pic.and_then(|p| wait(&p, end)).unwrap_or_default();
        rows.retain(|p| !used.contains(&p.path));
        if let Some((pic, shown)) = best(rows, card).and_then(|p| shown(&p.path, &card.name).map(|m| (p, m))) {
            item = json!({"photo": shown["url"], "src": pic.source, "ratio": (pic.ratio() * 1000.0).round() / 1000.0});
            used.push(pic.path);
            media.push(shown);
        }
        if let Some(name) = &ask.spot {
            item["map"] = json!(format!("https://map.kakao.com/link/search/{}", url_part(name)));
        }
        items.push(item);
    }
    let played = plays.iter().filter_map(|(id, p)| Some((id.clone(), wait(p, end)??))).collect::<Map<_, _>>();
    Some(Found { media, rich: json!({"items": items, "videos": played}) })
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

/// 후보 가운데 붙일 그림: 모양이 안 맞는 것은 뒤로, 나머지는 찾은 차례대로. 포스터와 표지는 선 그림이 맞다.
fn best(rows: Vec<Pic>, card: &Card) -> Option<Pic> {
    static TALL: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)포스터|표지|책|poster|cover").expect("고정 정규식"));
    let tall = TALL.is_match(&card.find);
    let cost = |(k, p): &(usize, Pic)| {
        let r = p.ratio();
        let off = if tall { (r - 0.7).abs() * 2.0 } else { (0.9 - r).max(0.0) + (r - 2.0).max(0.0) };
        off.min(1.0) + *k as f64 * 0.08
    };
    rows.into_iter().enumerate().min_by(|a, b| cost(a).total_cmp(&cost(b))).map(|x| x.1)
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

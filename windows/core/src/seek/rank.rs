//! 찾은 것 하나의 꼴과, 여러 곳에서 온 것을 합치고 차례를 매기고 고르게 추리는 일.
use super::host;
use crate::prelude::*;
use crate::reading::{html, link};
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    KOREAN = "[가-힣]";
    WORD = r"[\p{L}\p{N}_]+";
    // 나라마다 따로 있는 이름. 가리키는 것은 같다
    LAND = r"^https://(?:[a-z]{2}|m)\.(pinterest|youtube|instagram)\.";
    CLICKED = r"[?&]utm_.*$";
    CODED = r"(?:%[EeCcDd][0-9A-Fa-f](?:%[89ABab][0-9A-Fa-f])+)+";
    HANGUL = "^[가-힣]+$";
    // 검색 도구가 글 제목 대신 준 사이트 이름
    SITE = r"^[\w-]+(?:\.[\w-]+)+$";
    YEAR = r"^\d{4}";
    VIDEO = r"(?:^|\.)(?:youtube\.com|vimeo\.com|tv\.naver\.com)$";
    PICS = r"(?:^|\.)(?:pinterest\.[a-z.]+|instagram\.com|dribbble\.com|behance\.net|awwwards\.com|notefolio\.net|mobbin\.com|land-book\.com|siteinspire\.com|apps\.apple\.com|threads\.com)$";
    PAPER = r"(?:^|\.)(?:doi\.org|arxiv\.org|eric\.ed\.gov|dbpia\.co\.kr|riss\.kr|kci\.go\.kr)$";
    TALK = r"(?:^|\.)(?:news\.ycombinator\.com|github\.com|news\.hada\.io|reddit\.com|lobste\.rs)$";
}

/// 찾은 것 하나.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    /// 무슨 글인지 한 줄
    pub say: String,
    pub date: String,
    /// 그곳에서 받은 관심(조회, 추천, 별)
    pub heat: f64,
    /// 사람이 읽는 그 숫자
    pub note: String,
}

impl Hit {
    pub fn new(title: &str, url: &str) -> Hit {
        Hit { title: head(&html::words(title), 160), url: url.trim().into(), ..Default::default() }
    }

    pub fn say(self, say: &str) -> Hit {
        Hit { say: head(&html::words(say), 300), ..self }
    }

    pub fn on(self, date: &str) -> Hit {
        Hit { date: head(date, 10), ..self }
    }

    pub fn hot(self, heat: f64, note: String) -> Hit {
        Hit { heat, note, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group {
    Web,
    Pics,
    Video,
    Paper,
    Talk,
}

pub const GROUPS: [(Group, &str); 5] =
    [(Group::Web, "글과 기사"), (Group::Pics, "눈으로 볼 자료"), (Group::Video, "영상"), (Group::Paper, "연구"), (Group::Talk, "개발자 이야기와 코드")];

/// 합친 줄.
#[derive(Clone, Debug)]
pub struct Row {
    pub hit: Hit,
    /// 나온 곳들
    pub from: Vec<String>,
    pub score: f64,
    pub group: Group,
}

pub fn korean(s: &str) -> bool {
    KOREAN.is_match(s)
}

/// 검색어의 낱말들.
pub fn words(q: &str) -> Vec<String> {
    let small = ["the", "and", "for", "with", "of", "in", "to"];
    WORD.find_iter(&q.to_lowercase()).map(|m| m.as_str().to_string()).filter(|w| w.chars().count() > 1 && !small.contains(&w.as_str())).collect()
}

/// 큰 수를 짧게: 12.3만, 45만, 1.2억.
pub fn short(n: f64) -> String {
    match n {
        n if n >= 1e8 => format!("{:.1}억", n / 1e8),
        n if n >= 1e5 => format!("{}만", (n / 1e4) as i64),
        n if n >= 1e4 => format!("{:.1}만", n / 1e4),
        n => (n as i64).to_string(),
    }
}

pub fn group_of(url: &str) -> Group {
    let h = host(url);
    match () {
        _ if h == "huggingface.co" && url.contains("/papers/") => Group::Paper,
        _ if VIDEO.is_match(&h) => Group::Video,
        _ if PICS.is_match(&h) => Group::Pics,
        _ if PAPER.is_match(&h) => Group::Paper,
        _ if TALK.is_match(&h) => Group::Talk,
        _ => Group::Web,
    }
}

/// 주소 속 한글은 읽히는 글자로(짧아진다). 어디서 눌렀는지 적는 꼬리는 뗀다.
fn plain(url: &str) -> String {
    let url = CLICKED.replace(url, "");
    CODED.replace_all(&url, |c: &Captures| Some(from_url(&c[0])).filter(|t| HANGUL.is_match(t)).unwrap_or_else(|| c[0].into())).into_owned()
}

/// 찾은 말이 얼마나 들었나(0~1). 검색어가 여럿이면 가장 가까운 것으로.
fn near(hit: &Hit, asks: &[Vec<String>]) -> f64 {
    let have = format!("{} {}", hit.title, hit.say).to_lowercase();
    let share = |ws: &Vec<String>| ws.iter().filter(|w| have.contains(w.as_str())).count() as f64 / ws.len() as f64;
    asks.iter().map(share).reduce(f64::max).unwrap_or(1.0)
}

/// 겹침을 합치고 차례를 매긴다. 저마다의 곳에서 앞에 나온 것, 여러 곳에서 나온 것, 그 안에서 관심을 많이 받은 것에
/// 찾던 말이 얼마나 들었는지를 곱하고, days 를 정했으면 새것을 앞세운다.
pub fn merge(lists: &[(String, Vec<Hit>)], queries: &[String], days: i64) -> Vec<Row> {
    let asks: Vec<Vec<String>> = queries.iter().map(|q| words(q)).filter(|w| !w.is_empty()).collect();
    let mut top: HashMap<&str, f64> = HashMap::new();
    for (place, hits) in lists {
        let most = top.entry(place).or_default();
        *most = hits.iter().fold(*most, |m, h| m.max(h.heat));
    }
    let (mut rows, mut at, mut same): (Vec<Row>, HashMap<String, usize>, HashMap<String, String>) = Default::default();
    for (place, hits) in lists {
        for (n, h) in hits.iter().enumerate().filter(|(_, h)| !h.title.is_empty()) {
            let key = LAND.replace(&link::norm(&h.url), "https://$1.").into_owned();
            if key.is_empty() {
                continue;
            }
            // 같은 사이트의 같은 제목은 주소가 달라도 하나다
            let mark = if h.title.chars().count() > 14 { format!("{}\n{}", host(&key), h.title.to_lowercase()) } else { key.clone() };
            let key = same.entry(mark).or_insert(key).clone();
            let i = *at.entry(key.clone()).or_insert_with(|| {
                rows.push(Row { hit: Hit { url: plain(&h.url), ..h.clone() }, from: vec![], score: 0.0, group: group_of(&key) });
                rows.len() - 1
            });
            add(&mut rows[i], h, n, place, top[place.as_str()]);
        }
    }
    let since = fmt("%Y-%m-%d", now() - days as f64 * 86400.0);
    for r in &mut rows {
        if days > 0 && YEAR.is_match(&r.hit.date) {
            r.score += if head(&format!("{}-01-01", r.hit.date), 10) >= since { 0.05 } else { -0.08 };
        }
        let near = near(&r.hit, &asks);
        r.score *= 0.15 + 0.85 * if r.hit.say.is_empty() { near.max(0.7) } else { near };
        // 제목만 온 것은 말이 안 겹쳐도 덜 깎는다
    }
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    rows
}

/// 같은 것이 place 에서 n 번째로도 나왔다.
fn add(r: &mut Row, h: &Hit, n: usize, place: &str, top: f64) {
    r.score += 1.0 / (8 + n) as f64;
    if !r.from.iter().any(|p| p == place) {
        r.from.push(place.into());
        r.score += if r.from.len() > 1 { 0.05 } else { 0.0 };
    }
    if h.heat > 0.0 {
        r.score += 0.06 * h.heat.ln_1p() / top.ln_1p();
    }
    for (have, more) in [(&mut r.hit.say, &h.say), (&mut r.hit.date, &h.date), (&mut r.hit.note, &h.note)] {
        if have.is_empty() {
            have.clone_from(more);
        }
    }
    if SITE.is_match(&r.hit.title) {
        r.hit.title.clone_from(&h.title);
    }
}

/// 한 사이트나 한 갈래가 다 차지하지 않게 고르게 추린다.
pub fn spread(rows: Vec<Row>, most: usize, kind: &str) -> Vec<Row> {
    let (mut sites, mut groups): (HashMap<String, usize>, HashMap<Group, usize>) = Default::default();
    let mut out = vec![];
    for r in rows {
        let host = host(&r.hit.url);
        let site = match host.split_once('.') {
            Some((front, rest)) if (front == "www" || front.len() == 2) && rest.contains('.') => rest,
            _ => &host,
        };
        let room = match r.group {
            _ if site == "apps.apple.com" => 3,
            Group::Video | Group::Pics => 6,
            _ => 4,
        };
        let cap = match r.group {
            Group::Video if kind == "design" => 5,
            Group::Video | Group::Talk => 10,
            Group::Pics => 16,
            Group::Paper => 8,
            Group::Web => most,
        };
        let (here, like) = (sites.entry(site.into()).or_default(), groups.entry(r.group).or_default());
        if *here >= room || *like >= cap {
            continue;
        }
        *here += 1;
        *like += 1;
        out.push(r);
        if out.len() == most {
            break;
        }
    }
    out
}

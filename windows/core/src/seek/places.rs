//! 누구나 물을 수 있게 열어 둔 검색 창구들.
use super::rank::{korean, short, words, Hit};
use super::set;
use crate::keybox;
use crate::prelude::*;
use crate::reading::html::signs;
use crate::reading::net::{Miss, Web, ANY};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration;

type Ask = fn(&Web, &str, i64) -> Result<Vec<Hit>, String>;

pub struct Open {
    /// 설정에 적는 이름
    pub id: &'static str,
    pub label: &'static str,
    pub ask: Ask,
    /// 맞는 검색어: ko·en 은 그 말로 된 것만, 그 밖은 정규식
    pub lang: &'static str,
}

pub const OPEN: [Open; 10] = [
    Open { id: "youtube", label: "유튜브", ask: youtube, lang: "" },
    Open { id: "hackernews", label: "Hacker News", ask: hackernews, lang: "en" },
    Open { id: "github", label: "GitHub", ask: github, lang: "en" },
    Open { id: "geeknews", label: "GeekNews", ask: geeknews, lang: "" },
    Open { id: "papers", label: "AI 논문 모음", ask: papers, lang: "en" },
    Open { id: "arxiv", label: "arXiv", ask: arxiv, lang: "en" },
    Open { id: "eric", label: "교육 연구(ERIC)", ask: eric, lang: "en" },
    Open { id: "crossref", label: "논문(Crossref)", ask: crossref, lang: "en" },
    Open { id: "apps", label: "App Store", ask: apps, lang: r"앱|\bapps?\b|화면|\bui\b|\bux\b|interface|onboarding" },
    Open { id: "wikipedia", label: "위키백과", ask: wikipedia, lang: "" },
];
/// 천천히 답하는 곳을 기다리는 시간
const SLOW: Duration = Duration::from_secs(15);

/// 그 말에 맞는 검색어인가.
pub fn fits(q: &str, lang: &str) -> bool {
    match lang {
        "" => true,
        "ko" => korean(q),
        "en" => !korean(q),
        shape => Regex::new(&format!("(?i){shape}")).is_ok_and(|rx| rx.is_match(q)),
    }
}

/// 못 받은 까닭.
fn why(m: Miss) -> String {
    match m {
        Miss::Status(n) => format!("지금은 요청을 받지 않아요({n})"),
        Miss::Slow | Miss::Down => "시간 안에 답하지 않았어요".into(),
        m => format!("읽지 못했어요({m})"),
    }
}

fn text(web: &Web, url: &str) -> Result<String, String> {
    web.get(url, &ANY).map(|g| String::from_utf8_lossy(&g.body).into_owned()).map_err(why)
}

fn json(web: &Web, url: &str) -> Result<Value, String> {
    text(web, url).map(|t| parse(&t))
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// 글이든 수든 글자로.
fn letters(v: &Value) -> String {
    v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() })
}

fn day(days_ago: i64) -> String {
    fmt("%Y-%m-%d", now() - days_ago as f64 * 86400.0)
}

/// 유튜브의 공식 창구에 묻는다. 키 하나로 하루 100번까지 찾는다.
fn tube(web: &Web, what: &str) -> Result<Vec<Value>, String> {
    let name = Some(st(&set()["youtube_key"]).to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "youtube".into());
    let key = keybox::value(&name).ok_or_else(|| format!("키 보관소에 YouTube Data API 키를 '{name}' 라는 이름으로 넣으면 여기서도 찾아요"))?;
    let got = json(web, &format!("https://www.googleapis.com/youtube/v3/{what}&key={}", url_part(&key)))?;
    Ok(list(&got["items"]).cloned().collect())
}

fn films(web: &Web, ids: &str) -> Result<Vec<Value>, String> {
    tube(web, &format!("videos?part=snippet,statistics,contentDetails&id={ids}"))
}

/// 영상의 길이("62:03"). 모르면 빈 글.
fn length(film: &Value) -> String {
    static LENGTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^P(?:(\d+)D)?T?(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$").unwrap());
    let long: i64 = LENGTH.captures(st(&film["contentDetails"]["duration"])).map_or(0, |c| {
        let part = |(i, long): (usize, i64)| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0) * long;
        [(1, 86400), (2, 3600), (3, 60), (4, 1)].map(part).iter().sum()
    });
    if long > 0 {
        format!("{}:{:02}", long / 60, long % 60)
    } else {
        String::new()
    }
}

fn youtube(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let found = tube(web, &format!("search?part=id&type=video&maxResults=8&q={}", url_part(q)))?;
    let ids: Vec<&str> = found.iter().map(|x| st(&x["id"]["videoId"])).filter(|id| !id.is_empty()).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let of = |x: &Value| {
        let (about, seen) = (&x["snippet"], letters(&x["statistics"]["viewCount"]).parse().unwrap_or(0.0));
        let views = if seen > 0.0 { format!("조회 {}", short(seen)) } else { String::new() };
        let note = [st(&about["channelTitle"]), &views, &length(x)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let hit = Hit::new(st(&about["title"]), &format!("https://youtube.com/watch?v={}", st(&x["id"])));
        hit.say(st(&about["description"])).on(st(&about["publishedAt"])).hot(seen, note)
    };
    Ok(films(web, &ids.join(","))?.iter().map(of).collect())
}

/// 영상 하나의 (제목, 채널·길이·설명 글). 열쇠가 없거나 없는 영상이면 None.
pub fn described(web: &Web, id: &str) -> Option<(String, String)> {
    let got = films(web, id).ok()?;
    let film = got.first()?;
    let about = &film["snippet"];
    let title = signs(st(&about["title"]));
    let day = Some(head(st(&about["publishedAt"]), 10)).filter(|d| !d.is_empty()).map(|d| format!("올린 날 {d}")).unwrap_or_default();
    let top = [&title, st(&about["channelTitle"]), &length(film), &day].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let say = Some(st(&about["description"]).trim()).filter(|s| !s.is_empty()).unwrap_or("없음");
    let text = format!("{top}\n\n(영상의 화면과 소리, 자막은 보지 못했고 유튜브 공식 창구에서 받은 설명 글이다.)\n\n[설명 글]\n{}", head(say, 4000));
    Some((title, text))
}

fn hackernews(web: &Web, q: &str, days: i64) -> Result<Vec<Hit>, String> {
    let since = if days > 0 { format!("&numericFilters=created_at_i%3E{}", now() as i64 - days * 86400) } else { String::new() };
    let d = json(web, &format!("https://hn.algolia.com/api/v1/search?tags=story&hitsPerPage=12&query={}{since}", url_part(q)))?;
    let of = |x: &Value| {
        let talk = format!("https://news.ycombinator.com/item?id={}", st(&x["objectID"]));
        let note = format!("추천 {} · 댓글 {}", int(&x["points"]), int(&x["num_comments"]));
        Hit::new(st(&x["title"]), x["url"].as_str().unwrap_or(&talk)).on(st(&x["created_at"])).hot(num(&x["points"]), note)
    };
    Ok(list(&d["hits"]).map(of).collect())
}

fn github(web: &Web, q: &str, days: i64) -> Result<Vec<Hit>, String> {
    let asked = format!("{q} pushed:>{}", day(if days > 0 { days } else { 365 }));
    let d = json(web, &format!("https://api.github.com/search/repositories?per_page=8&sort=stars&q={}", url_part(&asked)))?;
    let of = |x: &Value| {
        let stars = num(&x["stargazers_count"]);
        Hit::new(st(&x["full_name"]), st(&x["html_url"])).say(st(&x["description"])).on(st(&x["pushed_at"])).hot(stars, format!("별 {}", short(stars)))
    };
    Ok(list(&d["items"]).map(of).collect())
}

/// 글 목록(Atom)의 글 하나에서 꼬리표 안의 글.
fn inside(entry: &str, tag: &str) -> String {
    let found = Regex::new(&format!(r"(?s)<{tag}\b[^>]*>(?:<!\[CDATA\[)?(.*?)(?:\]\]>)?</{tag}>")).ok();
    found.and_then(|rx| rx.captures(entry).map(|c| signs(&c[1]))).unwrap_or_default()
}

fn entries(feed: &str) -> Vec<&str> {
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<entry\b[^>]*>(.*?)</entry>").unwrap());
    ENTRY.captures_iter(feed).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect()
}

/// 오늘 올라온 글의 목록이라 찾던 말이 반 넘게 든 것만.
fn geeknews(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<link\b[^>]*href=["']([^"']+)"#).unwrap());
    let (feed, words) = (text(web, "https://news.hada.io/rss/news")?, words(q));
    let of = |e: &&str| {
        let (title, say) = (inside(e, "title"), inside(e, "content"));
        let have = format!("{title} {say}").to_lowercase();
        let hits = words.iter().filter(|w| have.contains(w.as_str())).count();
        let url = signs(&HREF.captures(e)?[1]);
        (hits * 2 > words.len()).then(|| Hit::new(&title, &url).say(&say).on(&inside(e, "published")))
    };
    Ok(entries(&feed).iter().filter_map(of).take(8).collect())
}

fn papers(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let d = json(web, &format!("https://huggingface.co/api/papers/search?q={}", url_part(q)))?;
    let of = |x: &Value| {
        let p = if x["paper"].is_object() { &x["paper"] } else { x };
        let say = [st(&p["ai_summary"]), st(&p["summary"])].into_iter().find(|s| !s.is_empty()).unwrap_or("");
        let url = format!("https://huggingface.co/papers/{}", st(&p["id"]));
        Hit::new(st(&p["title"]), &url).say(say).on(st(&p["publishedAt"])).hot(num(&p["upvotes"]), format!("추천 {}", int(&p["upvotes"])))
    };
    Ok(list(&d).take(10).map(of).collect())
}

fn arxiv(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let asked = words(q).iter().take(5).map(|w| format!("all:{w}")).collect::<Vec<_>>().join(" AND ");
    let url = format!("https://export.arxiv.org/api/query?max_results=6&sortBy=relevance&search_query={}", url_part(&asked));
    let feed = text(&web.within(SLOW), &url)?;
    let of = |e: &&str| Hit::new(&inside(e, "title"), &inside(e, "id")).say(&inside(e, "summary")).on(&inside(e, "published"));
    Ok(entries(&feed).iter().map(of).collect())
}

fn eric(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let fields = "id,title,description,publicationdateyear,url";
    let d = json(web, &format!("https://api.ies.ed.gov/eric/?format=json&rows=8&fields={fields}&search={}", url_part(q)))?;
    let of = |x: &Value| {
        let url = format!("https://eric.ed.gov/?id={}", st(&x["id"]));
        Hit::new(st(&x["title"]), &url).say(st(&x["description"])).on(&letters(&x["publicationdateyear"]))
    };
    Ok(list(&d["response"]["docs"]).map(of).collect())
}

fn crossref(web: &Web, q: &str, days: i64) -> Result<Vec<Hit>, String> {
    let fields = "title,URL,abstract,issued,is-referenced-by-count";
    let since = day(if days > 0 { days } else { 1100 });
    let url = format!("https://api.crossref.org/works?rows=6&select={fields}&query.bibliographic={}&filter=from-pub-date:{since}", url_part(q));
    let d = json(&web.within(SLOW), &url)?;
    let of = |x: &Value| {
        let date = list(&x["issued"]["date-parts"][0]).filter_map(Value::as_i64).map(|n| format!("{n:02}")).collect::<Vec<_>>().join("-");
        let cited = &x["is-referenced-by-count"];
        Hit::new(st(&x["title"][0]), st(&x["URL"])).say(st(&x["abstract"])).on(&date).hot(num(cited), format!("인용 {}", int(cited)))
    };
    Ok(list(&d["message"]["items"]).map(of).collect())
}

fn apps(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let land = if korean(q) { "kr" } else { "us" };
    let d = json(web, &format!("https://itunes.apple.com/search?entity=software&limit=6&country={land}&term={}", url_part(q)))?;
    let of = |x: &Value| {
        let (stars, people, shots) = (num(&x["averageUserRating"]), num(&x["userRatingCount"]), list(&x["screenshotUrls"]).count());
        let url = st(&x["trackViewUrl"]).split('?').next().unwrap_or("");
        let note = format!("별점 {stars:.1} ({}명) · 화면 사진 {shots}장", short(people));
        Hit::new(st(&x["trackName"]), url).say(st(&x["description"])).on(st(&x["currentVersionReleaseDate"])).hot(people, note)
    };
    Ok(list(&d["results"]).map(of).collect())
}

fn wikipedia(web: &Web, q: &str, _: i64) -> Result<Vec<Hit>, String> {
    let lang = if korean(q) { "ko" } else { "en" };
    let base = format!("https://{lang}.wikipedia.org");
    let d = json(web, &format!("{base}/w/api.php?action=query&list=search&srlimit=4&format=json&srsearch={}", url_part(q)))?;
    let of = |x: &Value| {
        let title = st(&x["title"]);
        Hit::new(title, &format!("{base}/wiki/{}", url_part(&title.replace(' ', "_")))).say(st(&x["snippet"])).on(st(&x["timestamp"]))
    };
    Ok(list(&d["query"]["search"]).map(of).collect())
}

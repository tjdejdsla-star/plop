//! 링크 하나를 읽는다(server/linkmemo.py 의 fetch_link·web_read·yt_meta). 열쇠나 로그인 없이 누구나 볼 수 있는 만큼만 읽고, 못 읽은 것은 그렇다고 적는다.
use super::html::Html;
use super::link::{self, Kind};
use super::net::{Got, Web, TEXT};
use crate::os;
use crate::prelude::*;

/// 본문을 남기는 길이
const BODY: usize = 2200;
const NO_FILM: &str = "영상은 보지 못했고 제목과 설명 글만 읽었어요.";
const NO_FILM_NOR_WORDS: &str = "영상은 보지 못했고 제목만 읽었어요.";

/// 읽은 것.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    /// 사이트나 만든 이
    pub from: String,
    /// 설명 글
    pub about: String,
    /// 본문 앞부분
    pub body: String,
    /// 대표 그림의 주소
    pub picture: Option<String>,
    /// 다 읽지 못했으면 무엇을 못 읽었는지
    pub lack: Option<&'static str>,
}

/// 읽는다. 못 읽었으면 까닭("열리지 않음 (404)").
pub fn page(web: &Web, url: &str) -> Result<Page, String> {
    long(web, url, BODY)
}

/// 본문을 most 글자까지 읽는다.
pub fn long(web: &Web, url: &str, most: usize) -> Result<Page, String> {
    match Kind::of(url) {
        Kind::Youtube => film(web, url),
        kind => {
            let got = web.get(url, &TEXT).map_err(|m| m.to_string())?;
            if let Some(why) = wall(kind, &got.url) {
                return Err(why.into());
            }
            story(&got, most).ok_or_else(|| "공개된 글이 비어 있음".into())
        }
    }
}

/// 로그인하라는 쪽으로 넘겨졌나. 그 쪽의 제목을 글의 제목으로 적지 않는다.
fn wall(kind: Kind, url: &str) -> Option<&'static str> {
    let path = link::parse(url)?.path().to_lowercase();
    match kind {
        Kind::Instagram if path.starts_with("/accounts/") || path.starts_with("/challenge") => Some("인스타그램은 로그인해야 보이는 게시물"),
        Kind::Gdoc if path.contains("/signin") || path.contains("servicelogin") => Some("로그인해야 보이는 구글 문서"),
        _ => None,
    }
}

fn story(got: &Got, most: usize) -> Option<Page> {
    let text = decoded(got);
    if !got.ctype.contains("html") && !text.trim_start().starts_with('<') {
        let first = text.lines().map(one_line).find(|l| !l.is_empty())?;
        return Some(Page { title: head(&first, 100), from: link::site(&got.url), body: head(text.trim(), most), ..Default::default() });
    }
    let h = Html::new(&text);
    let site = h.meta(&["og:site_name"]);
    let page = Page {
        title: head(&h.title(), 140),
        from: if site.is_empty() { link::site(&got.url) } else { head(&site, 48) },
        about: head(&h.meta(&["og:description", "description", "twitter:description"]), 400),
        body: h.body(most),
        picture: whole(&got.url, &h.meta(&["og:image:secure_url", "og:image", "twitter:image", "twitter:image:src", "image_src"])),
        lack: None,
    };
    (!page.title.is_empty() || !page.about.is_empty() || page.body.chars().count() >= 30).then_some(page)
}

/// 쪽에 적힌 주소를 온전한 주소로.
pub fn whole(page: &str, at: &str) -> Option<String> {
    let at = link::parse(page)?.join(at).ok().filter(|_| !at.is_empty())?;
    matches!(at.scheme(), "http" | "https").then(|| at.into())
}

/// 글자표를 머리말이나 쪽에서 찾아 푼다. 오래된 한국어 쪽은 아직 EUC-KR 이다.
pub fn decoded(got: &Got) -> String {
    let front = String::from_utf8_lossy(&got.body[..got.body.len().min(2048)]).to_lowercase();
    let korean = ["euc-kr", "ks_c_5601", "cp949", "windows-949"];
    let named = |s: &str| s.split("charset=").nth(1).map(|c| c.trim_start_matches(['"', '\'']).to_string());
    let table = named(&got.ctype).or_else(|| named(&front)).unwrap_or_default();
    let old = korean.iter().any(|k| table.starts_with(k)).then(|| os::cp949(&got.body)).flatten();
    old.unwrap_or_else(|| String::from_utf8_lossy(got.body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&got.body)).into_owned())
}

/// 유튜브 영상의 제목, 만든 이, 그림. 누구나 물을 수 있는 자리(oEmbed)에서 읽는다.
pub fn named(web: &Web, url: &str) -> Result<Page, String> {
    let ask = format!("https://www.youtube.com/oembed?format=json&url={}", url_part(&watch(url)));
    let got = web.get(&ask, &TEXT).map_err(|m| m.to_string())?;
    let d = parse(&decoded(&got));
    let title = head(&one_line(st(&d["title"])), 140);
    if title.is_empty() {
        return Err("영상 정보가 비어 있음".into());
    }
    Ok(Page {
        title,
        from: Some(head(&one_line(st(&d["author_name"])), 60)).filter(|a| !a.is_empty()).unwrap_or("YouTube".into()),
        picture: Some(st(&d["thumbnail_url"]).to_string()).filter(|p| !p.is_empty()),
        ..Page::default()
    })
}

fn watch(url: &str) -> String {
    link::norm(url).replacen("https://youtube", "https://www.youtube", 1)
}

/// 영상 쪽의 설명 글까지. 자막은 열쇠 없이 받을 수 없다.
fn film(web: &Web, url: &str) -> Result<Page, String> {
    let p = named(web, url)?;
    let about = web.get(&watch(url), &TEXT).ok().map(|g| words_of_film(&decoded(&g))).unwrap_or_default();
    Ok(Page {
        lack: Some(if about.is_empty() { NO_FILM_NOR_WORDS } else { NO_FILM }),
        about: head(&one_line(&about), 400),
        body: head(about.trim(), BODY),
        ..p
    })
}

/// 영상 쪽에 담긴 설명 글. 온전한 것은 스크립트 안에 있고, 없으면 짧게 줄인 것을 쓴다.
fn words_of_film(page: &str) -> String {
    const KEY: &str = "\"shortDescription\":";
    let inside = page.find(KEY).and_then(|i| serde_json::Deserializer::from_str(&page[i + KEY.len()..]).into_iter::<String>().next()?.ok());
    inside.unwrap_or_else(|| Html::new(page).meta(&["og:description", "description"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(ctype: &str, body: &[u8]) -> Got {
        Got { url: "https://news.example/a/b?x=1".into(), ctype: ctype.into(), body: body.into() }
    }

    #[test]
    fn a_page_gives_its_title_words_and_picture() {
        let p = story(&got(
            "text/html; charset=utf-8",
            "<meta property=og:title content='봄 나들이'><meta property=og:image content='../p.jpg'><meta property=og:site_name content=소식><article>걷기 좋은 곳</article>".as_bytes(),
        ), BODY)
        .unwrap();
        assert_eq!((p.title.as_str(), p.from.as_str(), p.body.as_str()), ("봄 나들이", "소식", "걷기 좋은 곳"));
        assert_eq!(p.picture.as_deref(), Some("https://news.example/p.jpg"));
        assert_eq!(story(&got("text/plain", "\n첫 줄\n둘째".as_bytes()), BODY).unwrap().title, "첫 줄");
        assert_eq!(story(&got("text/html", b"<p></p>"), BODY), None);
        assert_eq!(whole("https://a.kr/x", "javascript:alert(1)"), None);
    }

    #[test]
    fn a_login_wall_is_not_the_story() {
        assert!(wall(Kind::Instagram, "https://www.instagram.com/accounts/login/?next=/p/abc/").is_some());
        assert!(wall(Kind::Instagram, "https://www.instagram.com/p/abcdef/").is_none());
    }

    #[test]
    fn the_whole_description_of_a_film_is_found_in_its_script() {
        let page = r#"<meta name="description" content="짧은…"><script>var x={"shortDescription":"첫 줄\n둘째 \"줄\"","a":1}</script>"#;
        assert_eq!(words_of_film(page), "첫 줄\n둘째 \"줄\"");
        assert_eq!(words_of_film("<meta name=description content=짧은>"), "짧은");
    }
}

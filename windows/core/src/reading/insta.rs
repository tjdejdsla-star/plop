//! 인스타그램 게시물(server/instagram.py). 남의 사이트에 붙이라고 내놓은 공개 퍼가기 쪽만 읽는다. 비공개와 로그인해야 보이는 것은 못 읽는다.
use super::html::{self, Html};
use super::link::{self, Kind};
use super::net::{Miss, Web, LONG};
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// 받아 두는 그림. 넘겨 보는 게시물이 가장 길어도 열 장 안팎이다
const PICTURES: usize = 10;
const WORDS: usize = 4000;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    POST = r"(?i)^/(?:[\w.]{1,30}/)?(?:p|reel|reels|tv)/([\w-]{5,40})";
    // 앱의 공유 단추가 주는 짧은 주소. 따라가야 게시물이 나온다
    SHARE = r"(?i)^/share/";
    CONTEXT = r#""contextJSON":("(?:[^"\\]|\\.)*")"#;
    CAPTION = r#"(?s)class="Caption"[^>]*>(.*?)</div>"#;
    NAME = r#"class="UsernameText"[^>]*>([^<]{1,40})<"#;
    COVER = r#"class="EmbeddedMediaImage"[^>]*src="([^"]+)""#;
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Post {
    by: String,
    words: String,
    pictures: Vec<String>,
    film: bool,
}

pub(super) fn told(web: &Web, url: &str) -> String {
    match read(web, url) {
        Ok(text) => format!(
            "plop 이 로그인 없이 공개 퍼가기 페이지에서 게시물 글을 읽고 그림을 받아 두었다. 주소를 다시 열지 말고(로그인 벽에 막힌다), \
             '받아 둔 그림' 파일을 직접 열어 보고 답한다. 여러 장이면 차례대로 모두 본다(카드뉴스처럼 글이 그림에 있으면 그 글도 읽는다). \
             첫 줄에는 누가 올린 무엇에 대한 게시물인지. 셋째 자리에는 부탁에 맞게 쓸 점 두세 가지. {}",
            super::quoted("인스타그램", &text)
        ),
        Err(why) => format!(
            "plop 이 이 게시물을 미리 읽지 못했다({why}). 인스타그램은 로그인 없이 열리지 않는 경우가 많으니 주소를 다시 열어 보려고 \
             애쓰지 말고, 첫 줄에 못 읽었다고 밝히고 화면을 찍어 보내 달라고 한 줄로 말한다. 짐작해 채우지 않는다."
        ),
    }
}

fn read(web: &Web, url: &str) -> Result<String, String> {
    let code = code(web, url)?;
    super::kept(&super::folder(Kind::Instagram, &code), |folder| {
        let got = web.get(&format!("https://www.instagram.com/p/{code}/embed/captioned/"), &LONG).map_err(|m| said(&m))?;
        let post = post(&String::from_utf8_lossy(&got.body)).ok_or("로그인해야 보이거나 비공개인 게시물")?;
        let files: Vec<_> =
            post.pictures.iter().take(PICTURES).enumerate().filter_map(|(n, u)| super::fetch(web, u, ours, folder, &format!("{:02}", n + 1))).collect();
        Ok(post.text(&code, &super::files(&files)))
    })
}

/// 게시물의 이름표. 짧은 공유 주소는 따라가 본다.
fn code(web: &Web, url: &str) -> Result<String, String> {
    let of = |url: &str| link::parse(url).filter(|u| !SHARE.is_match(u.path())).and_then(|u| POST.captures(u.path()).map(|c| c[1].to_string()));
    if let Some(code) = of(url) {
        return Ok(code);
    }
    let end = web.get(url, &LONG).map_err(|m| said(&m))?.url;
    of(&end).ok_or_else(|| "공유 주소가 게시물로 이어지지 않음".into())
}

fn said(m: &Miss) -> String {
    match m {
        Miss::Status(404) => "없는 게시물이거나 비공개 (404)".into(),
        Miss::Status(429) => "인스타그램이 잠시 막음, 조금 뒤에 다시 (429)".into(),
        m => m.to_string(),
    }
}

fn ours(host: &str) -> bool {
    host.ends_with(".cdninstagram.com") || host.ends_with(".fbcdn.net")
}

/// 퍼가기 쪽에서 게시물을 찾는다. 자료 덩이가 있으면 그것을, 모양이 바뀌었으면 눈에 보이는 글을 쓴다.
pub(super) fn post(page: &str) -> Option<Post> {
    let inside = CONTEXT.captures(page).map(|c| parse(st(&parse(&c[1])))).unwrap_or_default();
    let m = &inside["gql_data"]["shortcode_media"];
    let kids = m["edge_sidecar_to_children"]["edges"].as_array().into_iter().flatten().map(|k| &k["node"]["display_url"]);
    let mut p = Post {
        by: st(&m["owner"]["username"]).into(),
        words: head(st(&m["edge_media_to_caption"]["edges"][0]["node"]["text"]).trim(), WORDS),
        pictures: kids.chain([&m["display_url"]]).map(st).filter(|u| !u.is_empty()).map(String::from).collect(),
        film: m["is_video"] == true,
    };
    let one = |rx: &Regex| rx.captures(page).map(|c| c[1].to_string());
    if p.by.is_empty() {
        p.by = one(&NAME).map(|n| html::words(&n)).unwrap_or_default();
    }
    if p.words.is_empty() {
        let words = one(&CAPTION).map(|c| Html::new(&c).body(WORDS)).unwrap_or_default();
        p.words = words.strip_prefix(&p.by).unwrap_or(&words).trim().into();
    }
    if p.pictures.is_empty() {
        p.pictures = one(&COVER).map(|u| html::words(&u)).into_iter().collect();
    }
    // 넘겨 보는 게시물의 표지는 첫 장과 같다
    let mut seen = std::collections::HashSet::new();
    p.pictures.retain(|u| link::parse(u).is_some_and(|u| ours(u.host_str().unwrap_or(""))) && seen.insert(u.clone()));
    (!p.words.is_empty() || !p.pictures.is_empty()).then_some(p)
}

impl Post {
    fn text(&self, code: &str, files: &str) -> String {
        let kind = match () {
            _ if self.film => "영상 게시물(표지 그림만 받음)",
            _ if self.pictures.len() > 1 => "사진 여러 장 게시물",
            _ => "게시물",
        };
        let by = if self.by.is_empty() { "알 수 없음" } else { &self.by };
        let words = if self.words.is_empty() { String::new() } else { format!("글:\n{}\n", self.words) };
        format!("주소: https://www.instagram.com/p/{code}/\n올린 계정: @{by}\n종류: {kind}\n{words}{files}")
    }
}

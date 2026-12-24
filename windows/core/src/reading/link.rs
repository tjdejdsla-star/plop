//! 주소 다루기(server/linkmemo.py 의 find_urls·norm_url·classify_kind, server/dropin.py 의 classify): 글에서 찾고, 무엇인지 알아보고, 같은 것을 가린다.
use crate::prelude::*;
use crate::talk::ATT_MARK;
use regex::Regex;
use std::sync::LazyLock;
use url::{form_urlencoded, Url};

/// 담은 것의 종류.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Youtube,
    Instagram,
    Pinterest,
    Web,
    Pdf,
    Gdoc,
    Note,
}

const KINDS: [(Kind, &str, &str); 7] = [
    (Kind::Youtube, "youtube", "유튜브"),
    (Kind::Instagram, "instagram", "인스타그램"),
    (Kind::Pinterest, "pinterest", "핀터레스트"),
    (Kind::Web, "web", "웹 링크"),
    (Kind::Pdf, "pdf", "PDF"),
    (Kind::Gdoc, "gdoc", "구글 문서"),
    (Kind::Note, "note", "메모"),
];

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    URL = r#"(?i)https?://[^\s<>"'`]+"#;
    VIDEO = r"(?i)(?:youtube\.com/(?:watch\?(?:[^\s#]*&)?v=|shorts/|live/|embed/|v/)|youtu\.be/)([A-Za-z0-9_-]{11})(?:$|[^A-Za-z0-9_-])";
    INSTAGRAM = r"(?i)^/(?:share/|[\w.]{1,30}/)?(?:p|reel|reels|tv)/[\w-]{5,40}|^/share/[\w-]{5,40}";
    DRIVE = r"(?i)^https?://(?:docs\.google\.com/(?:document|spreadsheets|presentation)|drive\.google\.com/)";
    // 어디서 눌렀는지를 적는 꼬리. 가리키는 글은 같다
    TRACK = r"(?i)^(?:utm_|fbclid|gclid|igshid|igsh|ref$|ref_src|si$|feature$|pp$|share_id)";
}

/// 다른 조각에 알려 주는 주소의 모습.
pub struct Link {
    pub url: String,
    /// 같은 글인지 가리는 꼴
    pub key: String,
    pub site: String,
    pub film: bool,
}

/// 열 수 있는 주소의 모습. http 나 https 가 아니면 None.
pub fn look(url: &str) -> Option<Link> {
    let url = trim(url);
    parse(url)?;
    Some(Link { url: url.into(), key: norm(url), site: site(url), film: video(url).is_some() })
}

impl Kind {
    pub fn of(url: &str) -> Kind {
        let Some(u) = parse(url) else { return Kind::Note };
        let host = u.host_str().unwrap_or("");
        let is = |name: &str| host == name || host.ends_with(&format!(".{name}"));
        match () {
            _ if VIDEO.is_match(url) => Kind::Youtube,
            _ if host == "pin.it" || host.split('.').any(|p| p == "pinterest") => Kind::Pinterest,
            _ if (is("instagram.com") || is("instagr.am")) && INSTAGRAM.is_match(u.path()) => Kind::Instagram,
            _ if u.path().to_lowercase().ends_with(".pdf") => Kind::Pdf,
            _ if DRIVE.is_match(url) => Kind::Gdoc,
            _ => Kind::Web,
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        KINDS.iter().find(|k| k.1 == name).map(|k| k.0)
    }

    pub fn name(self) -> &'static str {
        KINDS.iter().find(|k| k.0 == self).map_or("web", |k| k.1)
    }

    pub fn label(self) -> &'static str {
        KINDS.iter().find(|k| k.0 == self).map_or("링크", |k| k.2)
    }
}

/// 주소 끝에 붙어 온 문장부호를 뗀다. 짝이 맞는 괄호는 주소의 것이다(위키백과).
pub fn trim(url: &str) -> &str {
    let mut u = url.trim();
    while let Some(last) = u.chars().last() {
        let loose = match last {
            ')' => u.matches(')').count() > u.matches('(').count(),
            ']' => u.matches(']').count() > u.matches('[').count(),
            '}' => u.matches('}').count() > u.matches('{').count(),
            c => ".,;:!?。，、".contains(c),
        };
        if !loose {
            break;
        }
        u = &u[..u.len() - last.len_utf8()];
    }
    u
}

pub fn parse(url: &str) -> Option<Url> {
    Url::parse(trim(url)).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
}

/// 글에 든 주소들(첨부 글은 빼고, 같은 것은 한 번).
pub fn find(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in URL.find_iter(said(text)) {
        let u = trim(m.as_str());
        if parse(u).is_some() && !out.iter().any(|o| o == u) {
            out.push(u.into());
        }
    }
    out
}

/// 주소를 뺀 나머지 말.
pub fn rest(text: &str) -> String {
    one_line(&URL.replace_all(said(text), " "))
}

fn said(text: &str) -> &str {
    text.split(ATT_MARK).next().unwrap_or("")
}

/// 유튜브 영상 번호.
pub fn video(url: &str) -> Option<String> {
    VIDEO.captures(url).map(|c| c[1].to_string())
}

/// 사이트 이름. 한글 주소는 한글로 보인다.
pub fn site(url: &str) -> String {
    let host = parse(url).and_then(|u| u.host_str().map(url::quirks::domain_to_unicode)).unwrap_or_default();
    head(host.strip_prefix("www.").unwrap_or(&host), 48)
}

/// 같은 링크를 알아보는 꼴. 유튜브는 영상 번호만, 나머지는 추적 꼬리와 www, 끝 빗금을 뗀다.
pub fn norm(url: &str) -> String {
    if let Some(id) = video(url) {
        return format!("https://youtube.com/watch?v={id}");
    }
    let Some(u) = parse(url) else { return String::new() };
    let host = u.host_str().unwrap_or("");
    let host = match host.strip_prefix("www.").unwrap_or(host) {
        "instagr.am" | "m.instagram.com" => "instagram.com",
        h => h,
    };
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    let path = Some(u.path().trim_end_matches('/')).filter(|p| !p.is_empty()).unwrap_or("/");
    let query = form_urlencoded::Serializer::new(String::new()).extend_pairs(u.query_pairs().filter(|(k, _)| !TRACK.is_match(k))).finish();
    let mark = if query.is_empty() { "" } else { "?" };
    format!("https://{host}{port}{path}{mark}{query}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_found_without_the_marks_around_them() {
        assert_eq!(find("이거 봐 (https://a.kr/x). 그리고 https://a.kr/x, https://b.kr/y?z=1!"), ["https://a.kr/x", "https://b.kr/y?z=1"]);
        assert_eq!(find("https://ko.wikipedia.org/wiki/러스트_(언어)"), ["https://ko.wikipedia.org/wiki/러스트_(언어)"]);
        assert_eq!(find(&format!("봐 줘{ATT_MARK}- 문서: https://a.kr")), Vec::<String>::new());
        assert_eq!(rest("이거 봐 https://a.kr/x 좋더라"), "이거 봐 좋더라");
    }

    #[test]
    fn the_same_link_is_known_by_one_shape() {
        for u in ["https://youtu.be/abcdefghijk?si=xx", "https://m.youtube.com/watch?app=x&v=abcdefghijk&t=30", "https://www.youtube.com/shorts/abcdefghijk"] {
            assert_eq!(norm(u), "https://youtube.com/watch?v=abcdefghijk", "{u}");
        }
        assert_eq!(norm("http://www.a.kr/글/?utm_source=x&b=1#c"), norm("https://a.kr/%EA%B8%80?b=1"));
        assert_ne!(norm("https://a.kr/x?id=1"), norm("https://a.kr/x?id=2"));
        assert_eq!(norm("ftp://a.kr"), "");
    }

    #[test]
    fn a_kind_comes_from_the_place() {
        let of = |u: &str| Kind::of(u).name();
        assert_eq!(of("https://youtu.be/abcdefghijk"), "youtube");
        assert_eq!(of("https://www.youtube.com/@channel"), "web");
        assert_eq!(of("https://www.instagram.com/reel/Cabcdef123/?igsh=1"), "instagram");
        assert_eq!(of("https://instagram.com/someone"), "web");
        assert_eq!(of("https://kr.pinterest.com/pin/123/"), "pinterest");
        assert_eq!(of("https://a.kr/%EB%AC%B8%EC%84%9C.PDF?x=1"), "pdf");
        assert_eq!(of("https://docs.google.com/document/d/1/edit"), "gdoc");
        assert_eq!(of("그냥 글"), "note");
        assert_eq!(site("https://www.한글.kr/x"), "한글.kr");
    }
}

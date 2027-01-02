//! 웹 쪽에서 제목, 설명, 대표 그림, 본문 앞부분을 뽑는다(server/linkmemo.py 의 _meta·_strip_html).
//! 모양을 다 푸는 해석기가 아니다: 앞쪽만 보고, 닫히지 않은 꼬리표가 많아도 한 번만 훑는다.
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// 훑는 앞부분(바이트)
const LOOK: usize = 400_000;
/// 글이 아닌 덩이
const SKIP: [&str; 9] = ["script", "style", "noscript", "svg", "nav", "footer", "header", "aside", "template"];

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    META = r"(?is)<(?:meta|link)\b[^>]*>";
    PAIR = r#"(?s)([a-zA-Z][\w:.-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#;
    TITLE = r"(?is)<title\b[^>]*>(.*?)</title>";
    MAIN = r"(?i)<(article|main)\b[^>]*>";
    OPEN = r"(?i)<(script|style|noscript|svg|nav|footer|header|aside|template)\b[^>]*>";
    MAIL_SKIP = r"(?i)<(script|style|head|template)\b[^>]*>";
    BREAK = r"(?i)<(?:br|p|div|li|h[1-6]|tr)\b[^>]*>";
    TAG = r"(?s)<!--.*?-->|<[^>]*>";
    SIGN = r"&(?:#(\d{1,7})|#[xX]([0-9a-fA-F]{1,6})|([a-zA-Z]{2,8}));";
}

pub struct Html<'a> {
    text: &'a str,
    /// (이름, 값) 차례대로
    meta: Vec<(String, String)>,
}

impl Html<'_> {
    pub fn new(page: &str) -> Html<'_> {
        let text = front(page, LOOK);
        Html { text, meta: META.find_iter(text).filter_map(|m| pair(m.as_str())).collect() }
    }

    /// 앞에 적은 이름부터 찾은 값.
    pub fn meta(&self, names: &[&str]) -> String {
        names.iter().find_map(|n| self.meta.iter().find(|(k, _)| k == n)).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    pub fn title(&self) -> String {
        let own = self.meta(&["og:title", "twitter:title"]);
        if own.is_empty() {
            TITLE.captures(self.text).map(|c| one_line(&signs(&c[1]))).unwrap_or_default()
        } else {
            own
        }
    }

    /// 본문 앞부분. 본문 자리를 적어 둔 쪽이면 거기만.
    pub fn body(&self, most: usize) -> String {
        let main = MAIN.captures(self.text).and_then(|c| {
            let from = c.get(0)?.end();
            let to = find_close(self.text, &c[1], from)?;
            Some(&self.text[from..to])
        });
        let kept = BREAK.replace_all(&without_blocks(main.unwrap_or(self.text), &OPEN, &SKIP), "\n").into_owned();
        let kept = signs(&TAG.replace_all(&kept, " "));
        let lines: Vec<String> = kept.lines().map(one_line).filter(|l| l.chars().count() >= 2).collect();
        head(&lines.join("\n"), most)
    }
}

fn front(s: &str, most: usize) -> &str {
    let mut end = s.len().min(most);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `<meta property=… content=…>` 와 `<link rel=… href=…>` 의 이름과 값.
fn pair(tag: &str) -> Option<(String, String)> {
    let all: Vec<(String, String)> = PAIR
        .captures_iter(tag)
        .map(|c| (c[1].to_lowercase(), c.get(2).or(c.get(3)).or(c.get(4)).map(|m| m.as_str().to_string()).unwrap_or_default()))
        .collect();
    let get = |k: &str| all.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let name = ["property", "name", "itemprop", "rel"].iter().find_map(|k| get(k))?.to_lowercase();
    let value = one_line(&signs(&get("content").or_else(|| get("href"))?));
    (!value.is_empty()).then_some((name, value))
}

/// 닫는 꼬리표의 자리(대소문자는 가리지 않는다).
fn find_close(s: &str, name: &str, from: usize) -> Option<usize> {
    let want = format!("</{}", name.to_ascii_lowercase());
    let bytes = s.as_bytes();
    (from..s.len().saturating_sub(want.len() - 1)).find(|&i| bytes[i] == b'<' && bytes[i..i + want.len()].eq_ignore_ascii_case(want.as_bytes()))
}

/// `<nav>…</nav>` 같은 덩이를 뺀다. 닫히지 않은 것은 여는 꼬리표만 빼고, 그 이름은 다시 찾지 않는다(찾을 때마다 끝까지 훑어 느려진다).
fn without_blocks(s: &str, open: &Regex, skip: &[&str]) -> String {
    let (mut out, mut at) = (String::with_capacity(s.len()), 0);
    let mut open_ended: Vec<&str> = vec![];
    while let Some(c) = open.captures_at(s, at) {
        let (all, name) = (c.get(0).map_or(at..at, |m| m.range()), c[1].to_ascii_lowercase());
        let name = skip.iter().find(|k| **k == name).copied().unwrap_or("");
        out.push_str(&s[at..all.start]);
        out.push(' ');
        let close = if open_ended.contains(&name) { None } else { find_close(s, name, all.end) };
        at = match close {
            Some(i) => s[i..].find('>').map_or(s.len(), |n| i + n + 1),
            None if ["script", "style"].contains(&name) => return out, // 앞쪽만 받아 끝이 잘린 코드. 나머지는 글이 아니다
            None => {
                open_ended.push(name);
                all.end
            }
        };
    }
    out.push_str(&s[at..]);
    out
}

/// 보낼 메일은 웹 미리보기와 달리 한 글자, 머리말과 서명도 끝까지 남긴다.
pub(crate) fn mail_text(html: &str) -> String {
    let visible = without_blocks(html, &MAIL_SKIP, &["script", "style", "head", "template"]);
    let lines = BREAK.replace_all(&visible, "\n");
    lines.lines().map(words).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// 짧은 조각에서 꼬리표를 떼고 한 줄로.
pub fn words(s: &str) -> String {
    one_line(&signs(&TAG.replace_all(s, " ")))
}

/// `&amp;` `&#39;` 같은 것을 글자로.
pub fn signs(s: &str) -> String {
    let named = |n: &str| {
        Some(match n {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => " ",
            "middot" => "·",
            "bull" => "•",
            "hellip" => "…",
            "mdash" => "—",
            "ndash" => "–",
            "lsquo" => "‘",
            "rsquo" => "’",
            "ldquo" => "“",
            "rdquo" => "”",
            "laquo" => "«",
            "raquo" => "»",
            "times" => "×",
            "copy" => "©",
            "reg" => "®",
            "trade" => "™",
            _ => return None,
        })
    };
    SIGN.replace_all(s, |c: &regex::Captures| {
        let code = c.get(1).and_then(|m| m.as_str().parse().ok()).or_else(|| u32::from_str_radix(c.get(2)?.as_str(), 16).ok());
        match (code, c.get(3)) {
            (Some(n), _) => char::from_u32(n).filter(|c| *c != '\0').map(String::from).unwrap_or_default(),
            (None, Some(m)) => named(m.as_str()).map_or_else(|| c[0].to_string(), String::from),
            _ => c[0].to_string(),
        }
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_a_page_says_about_itself_come_first() {
        let h = Html::new(
            r#"<title>창 제목</title><META content='Don&#39;t "stop"' property="og:title"><meta name=description content="첫 줄&nbsp;설명">
               <link href="/a.png" rel="image_src"><meta property="og:image" content="">"#,
        );
        assert_eq!(h.title(), "Don't \"stop\"");
        assert_eq!(h.meta(&["og:description", "description"]), "첫 줄 설명");
        assert_eq!(h.meta(&["og:image", "image_src"]), "/a.png");
        assert_eq!(Html::new("<title>\n 창 &amp; 문 </title>").title(), "창 & 문");
        assert_eq!(Html::new("<meta property=\"og:title\" content=\"It's fine\">").title(), "It's fine");
    }

    #[test]
    fn only_the_story_is_read() {
        let h = Html::new("<nav>메뉴</nav><main><h1>제목</h1><script>x<b></script><p>본문 <b>한</b> 줄<br>둘째 줄</main><footer>아래</footer>");
        assert_eq!(h.body(100), "제목\n본문 한 줄\n둘째 줄");
        assert_eq!(Html::new("<p>가나다<!-- 숨긴 말 --></p>").body(100), "가나다");
        assert_eq!(Html::new("<p>글이에요</p><script>var a = 1;").body(100), "글이에요");
    }

    #[test]
    fn unclosed_tags_do_not_slow_it_down() {
        let bad = format!("{}<p>끝 글", "<nav>".repeat(60_000));
        let t = std::time::Instant::now();
        assert_eq!(Html::new(&bad).body(50), "끝 글");
        assert!(t.elapsed().as_secs() < 3, "{:?}", t.elapsed());
    }
}

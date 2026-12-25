//! 검색 도구가 준 거쳐 가는 주소를 진짜 주소로 바꾼다(server/reallink.py). Gemini 의 검색 결과는 며칠 뒤면 열리지 않는 긴 주소로 온다.
use super::net::Web;
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);
const MOST: usize = 12;
static VIA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https://vertexaisearch\.cloud\.google\.com/grounding-api-redirect/[\w=-]+").unwrap());
// 글의 표시를 깨뜨릴 글자가 든 주소로는 바꾸지 않는다
static REAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^https?://[^\s<>()"'\[\]\\]+$"#).unwrap());

pub fn fix(web: &Web, text: &str) -> String {
    upto(web, text, MOST)
}

/// 주소를 most 개까지 바꾼다.
pub fn upto(web: &Web, text: &str, most: usize) -> String {
    let mut urls: Vec<&str> = VIA.find_iter(text).map(|m| m.as_str()).collect();
    urls.sort_unstable();
    urls.dedup();
    urls.truncate(most);
    let real: HashMap<&str, String> = std::thread::scope(|on| {
        let asked: Vec<_> = urls.iter().map(|url| (*url, on.spawn(|| web.leads(url, WAIT)))).collect();
        let safe = |to: &String| to.len() <= 600 && REAL.is_match(to);
        asked.into_iter().filter_map(|(url, a)| Some((url, a.join().ok()?.filter(safe)?))).collect()
    });
    VIA.replace_all(text, |c: &Captures| real.get(&c[0]).cloned().unwrap_or_else(|| c[0].into())).into_owned()
}

#[cfg(test)]
mod tests {
    use super::super::site::{answer, go, Site};

    #[test]
    fn a_link_that_passes_through_becomes_the_real_one() {
        let site = Site::new(|_, path| if path.ends_with("AbC-_9==") { go("https://a.kr/real") } else { answer("404 Not Found", "", b"") });
        let via = "https://vertexaisearch.cloud.google.com/grounding-api-redirect/AbC-_9==";
        let said = format!("[가게]({via}) [모르는 곳]({via}x) [그대로](https://b.kr/a)");
        assert_eq!(super::fix(&site.web(), &said), format!("[가게](https://a.kr/real) [모르는 곳]({via}x) [그대로](https://b.kr/a)"));
    }
}

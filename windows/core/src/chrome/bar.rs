//! 손대지 않는 곳. 이 컴퓨터의 plop 화면에서는 Chrome 이 보낸 것이 사람의 것으로 보여, 일이 제 허용 카드를 스스로 누를 수 있다.
//! AI 를 돌리는 Claude 의 화면(claude.ai)도 같아서, 열고 읽을 수는 있어도 누르거나 적지 않는다.
use crate::prelude::*;
use crate::{conf, link};

/// 주인이 제 도메인으로 연 plop, 폰처럼 이어 쓰는 웹 plop, 그 중계.
pub fn hosts() -> Vec<String> {
    let conf = conf::get();
    let relay = link::relay::address();
    let relay = relay.split_once("://").map_or("", |(_, h)| h).split(['/', ':']).next().unwrap_or("").to_string();
    let web = relay.split_once('.').map(|(_, rest)| format!("link.{rest}"));
    let own = conf["access"]["hosts"].as_array().into_iter().flatten().map(|h| st(h).trim().to_lowercase());
    own.chain(web).chain([relay]).filter(|h| !h.is_empty()).collect()
}

fn name(u: &url::Url) -> String {
    u.host_str().unwrap_or("").trim_end_matches('.').to_lowercase()
}

/// 열지도 읽지도 않는다. 확장(worker.js 의 barred)과 같은 셈.
pub fn barred(url: &str, hosts: &[String]) -> bool {
    let Ok(u) = url::Url::parse(url) else { return true };
    let host = name(&u);
    let inside = match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_unspecified(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unspecified() || ip.to_ipv4_mapped().is_some(),
        _ => host == "localhost" || host.ends_with(".localhost"),
    };
    inside || hosts.contains(&host)
}

/// 누르거나 적지 않는다. 확장(worker.js 의 handsoff)과 같은 셈.
pub fn handsoff(url: &str) -> bool {
    url::Url::parse(url).map_or(true, |u| format!(".{}", name(&u)).ends_with(".claude.ai"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screens_of_claude_are_only_read() {
        for url in ["https://claude.ai/code/x", "https://claude.ai/%63ode", "https://claude.ai//code", "https://WWW.claude.ai./chat/1", "아무 글"] {
            assert!(handsoff(url), "{url}");
        }
        for url in ["https://notclaude.ai/", "https://claude.ai.example.com/", "https://shop.example.com/claude.ai"] {
            assert!(!handsoff(url), "{url}");
        }
    }

    #[test]
    fn the_screens_of_plop_are_not_opened_under_any_name() {
        let own = ["plop.example.com".to_string()];
        for url in [
            "http://127.0.0.1:8787/",
            "http://localhost:8787/",
            "http://LOCALHOST./",
            "http://a.localhost/",
            "http://[::1]:8787/",
            "http://[::ffff:127.0.0.1]/",
            "http://0.0.0.0:8787/",
            "http://2130706433/",
            "http://0x7f.1/",
            "https://plop.example.com/",
            "아무 글",
        ] {
            assert!(barred(url, &own), "{url}");
        }
        for url in ["https://shop.example.com/", "https://claude.ai/chat/1", "https://localhost.example.com/"] {
            assert!(!barred(url, &own), "{url}");
        }
    }
}

//! 손대지 않는 곳. 이 컴퓨터의 plop 화면에서는 Chrome 이 보낸 것이 사람의 것으로 보여, 일이 제 허용 카드를 스스로 누를 수 있다.
//! AI 를 돌리는 Claude 의 화면(claude.ai)도 같아서, 열고 읽을 수는 있어도 누르거나 적지 않는다.
use crate::prelude::*;
use crate::{conf, link, os, peers};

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

/// 이 컴퓨터 자신을 가리키는 이름인가. 숫자는 어떻게 적었든(127.1, 0x7f000001) url 이 한 꼴로 읽는다.
fn inside(u: &url::Url) -> bool {
    match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_unspecified(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unspecified() || ip.to_ipv4_mapped().is_some(),
        _ => name(u) == "localhost" || name(u).ends_with(".localhost"),
    }
}

/// 열지도 읽지도 않는다. 확장(worker.js 의 barred)과 같은 셈.
pub fn barred(url: &str, hosts: &[String]) -> bool {
    let Ok(u) = url::Url::parse(url) else { return true };
    inside(&u) || hosts.contains(&name(&u))
}

/// 누르거나 적지 않는다. 확장(worker.js 의 handsoff)과 같은 셈.
pub fn handsoff(url: &str) -> bool {
    url::Url::parse(url).map_or(true, |u| format!(".{}", name(&u)).ends_with(".claude.ai"))
}

/// 사용자가 정하고 답하는 화면.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Own {
    Plop,
    Claude,
}

/// plop 의 화면으로 들어오는 문들. 만든 웹을 시험하는 이 컴퓨터의 다른 포트는 여기 들지 않는다.
#[derive(Default)]
pub struct Doors {
    pub ports: Vec<u16>,
    pub hosts: Vec<String>,
    /// 이 컴퓨터의 이름
    pub me: String,
}

impl Doors {
    pub fn now(app: &A) -> Doors {
        let ports = [Some(app.port()), peers::screen::port(app), Some(link::NEAR)];
        let hosts = hosts().into_iter().filter(|h| !["localhost", "127.0.0.1", "[::1]"].contains(&h.as_str())).collect();
        Doors { ports: ports.into_iter().flatten().filter(|p| *p > 0).collect(), hosts, me: os::host_name().unwrap_or_default() }
    }

    /// 이 주소가 누구의 화면인가. 읽을 수 없는 주소는 plop 으로 본다.
    pub fn own(&self, url: &str) -> Option<Own> {
        if url.is_empty() {
            return None;
        }
        let Ok(u) = url::Url::parse(url) else { return Some(Own::Plop) };
        let host = name(&u);
        // 이 포트면 이름을 어떻게 적었든 이 컴퓨터일 수 있다
        if u.port().is_some_and(|p| self.ports.contains(&p)) || self.hosts.contains(&host) {
            return Some(Own::Plop);
        }
        let mine = || inside(&u) || !self.me.is_empty() && (host == self.me || host.strip_suffix(".local") == Some(&self.me));
        if matches!(u.port(), None | Some(80 | 443)) && mine() {
            return Some(Own::Plop);
        }
        handsoff(url).then_some(Own::Claude)
    }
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

    /// 자세한 꼴은 permissions/chrome/tests/own.rs 가 본다.
    #[test]
    fn the_doors_are_where_this_plop_stands() {
        let _d = crate::temp::data("bar-doors");
        conf::save(json!({"access": {"hosts": ["Plop.example.com", "localhost"]}})).unwrap();
        let p = crate::testing::Plop::new();
        p.app.opened_at(4111);
        let doors = Doors::now(&p.app);
        for url in ["http://127.0.0.1:4111/", "http://a.example.com:4111/", "https://plop.example.com/", "http://localhost/", "http://10.0.0.2:47821/"] {
            assert_eq!(doors.own(url), Some(Own::Plop), "{url}");
        }
        assert_eq!((doors.own("http://localhost:3000/"), doors.own("https://claude.ai/x"), doors.own("")), (None, Some(Own::Claude), None));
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

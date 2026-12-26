//! 바깥 글을 받아 오는 손(server/linkmemo.py 의 _host_safe·web_read). 남이 준 주소는 모두 이 손으로만 연다.
//!
//! 남이 준 주소를 대신 여는 일이라 안쪽으로는 가지 않는다: 이 PC, 공유기, 같은 망의 다른 컴퓨터, 클라우드가 자기 정보를 두는 자리.
//! 이름을 먼저 물어 확인하고 나중에 이으면 그 사이 답이 바뀔 수 있어서, 이을 번호를 정하는 그 자리(Names)에서 거른다.
use super::link;
use std::fmt;
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::{Host, Url};

/// 다른 곳으로 넘겨지는 것을 따라가는 횟수
const HOPS: usize = 5;
/// 주소 하나를 여는 데 쓰는 시간 모두
const WAIT: Duration = Duration::from_secs(12);
/// 봇이면 빈 쪽을 주는 곳이 많아 브라우저처럼 여쭌다
#[cfg(not(target_os = "macos"))]
const WHO: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
#[cfg(target_os = "macos")]
const WHO: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// 위키는 거꾸로 브라우저인 척하면 막는다
const PLOP: &str = "plop/1.0 (photo lookup)";
const WIKI: [&str; 2] = [".wikipedia.org", ".wikimedia.org"];
/// 집과 회사 안에서만 쓰는 이름의 끝
const INSIDE: [&str; 8] = [".localhost", ".local", ".internal", ".intranet", ".lan", ".home", ".corp", ".home.arpa"];

/// 받을 것.
pub struct Want {
    types: &'static [&'static str],
    accept: &'static str,
    most: usize,
    /// 넘치면 앞부분만이라도 쓴다
    part: bool,
}

pub const TEXT: Want = Want {
    types: &["text/html", "text/plain", "application/xhtml", "application/json"],
    accept: "text/html,application/xhtml+xml,text/plain;q=0.8,*/*;q=0.5",
    most: 1536 * 1024,
    part: true,
};
/// 자료를 쪽 안에 통째로 실어 보내는 곳
pub const LONG: Want = Want { most: 8 * 1024 * 1024, ..TEXT };
/// 새 글 목록(RSS)
pub const FEED: Want = Want {
    types: &["application/rss+xml", "application/xml", "text/xml"],
    accept: "application/rss+xml,application/xml,*/*;q=0.5",
    most: 4 * 1024 * 1024,
    part: false,
};
/// 무엇이든: 검색 창구가 주는 자료
pub const ANY: Want = Want { types: &[""], accept: "*/*", most: 3 * 1024 * 1024, part: true };
/// 통째로 있어야 쓸 수 있는 파일
pub const FILE: Want = Want { most: 30_000_000, part: false, ..ANY };
pub const PICTURE: Want = Want { types: &["image/"], accept: "image/webp,image/png,image/jpeg,image/gif", most: 8 * 1024 * 1024, part: false };

pub struct Got {
    /// 넘겨진 끝의 주소
    pub url: String,
    pub ctype: String,
    pub body: Vec<u8>,
}

/// 받지 못한 까닭. 화면에 그대로 보인다.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Miss {
    /// 안쪽 주소이거나 이상한 주소
    Barred,
    /// 안쪽이나 이상한 곳으로 넘겨짐
    Astray,
    Kind(String),
    Status(u16),
    Slow,
    Down,
    Big,
}

impl fmt::Display for Miss {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Miss::Barred => f.write_str("열 수 없는 주소"),
            Miss::Astray => f.write_str("열 수 없는 주소로 이동"),
            Miss::Kind(t) => write!(f, "글 페이지가 아님 ({t})"),
            Miss::Status(n) => write!(f, "열리지 않음 ({n})"),
            Miss::Slow => f.write_str("연결 실패 (너무 오래 걸림)"),
            Miss::Down => f.write_str("연결 실패"),
            Miss::Big => f.write_str("너무 큼"),
        }
    }
}

// ---------------------------------------------------------------- 어디까지가 바깥인가
/// 바깥 인터넷의 번호인가.
fn outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => outside4(ip),
        IpAddr::V6(ip) => outside6(ip),
    }
}

fn outside4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let inside = matches!(
        (a, b, c),
        (0 | 10 | 127 | 224..=255, _, _)
            | (100, 64..=127, _) // 통신사와 VPN(Tailscale) 안쪽
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 168, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
    );
    !inside
}

fn outside6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let last4 = Ipv4Addr::from(((s[6] as u32) << 16) | s[7] as u32);
    if ip.to_ipv4_mapped().is_some() || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return outside4(last4); // v6 만 쓰는 망(휴대전화)은 v4 번호를 이렇게 싸서 준다
    }
    let shared = (0x2000..0x4000).contains(&s[0]);
    let special = (s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8)) || s[0] == 0x2002 || (s[0] == 0x3fff && s[1] < 0x1000);
    shared && !special
}

fn allowed(u: &Url) -> bool {
    let place = match u.host() {
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            d.contains('.') && !INSIDE.iter().any(|end| d.ends_with(end))
        }
        Some(Host::Ipv4(ip)) => outside4(ip),
        Some(Host::Ipv6(ip)) => outside6(ip),
        None => false,
    };
    let door = u.port_or_known_default().is_some_and(|p| matches!(p, 80 | 443) || p >= 1024);
    place && door && u.username().is_empty() && u.password().is_none()
}

/// 이름을 번호로 바꾸며 안쪽 번호를 거른다. 하나라도 안쪽이면 받지 않는다.
#[derive(Debug, Default)]
struct Names {
    ask: DefaultResolver,
    /// 시험할 때 바깥 이름을 모두 이리로
    stand_in: Option<SocketAddr>,
}

impl Resolver for Names {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        if let Some(at) = self.stand_in {
            let mut one = self.empty();
            one.push(at);
            return Ok(one);
        }
        let all = self.ask.resolve(uri, config, timeout)?;
        if all.iter().all(|a| outside(a.ip())) {
            Ok(all)
        } else {
            Err(ureq::Error::Io(io::Error::new(io::ErrorKind::PermissionDenied, "안쪽 주소")))
        }
    }
}

// ---------------------------------------------------------------- 받기
#[derive(Clone)]
pub struct Web {
    agent: ureq::Agent,
    /// 가짜 웹 서버는 https 를 하지 못한다
    plain: bool,
    wait: Duration,
    /// 어느 쪽을 보다가 여는가(그림 서버가 묻기도 한다)
    from: Option<String>,
}

/// 눌러 보는 점검이 가짜 웹 서버를 두는 문. 번호만 받아 이 컴퓨터 밖으로는 돌릴 수 없다.
fn stand_in() -> Option<SocketAddr> {
    Some(([127, 0, 0, 1], std::env::var("PLOP_FAKE_WEB").ok()?.parse().ok()?).into())
}

impl Default for Web {
    fn default() -> Web {
        Web::to(stand_in())
    }
}

impl Web {
    pub(crate) fn to(stand_in: Option<SocketAddr>) -> Web {
        let config = Config::builder()
            .http_status_as_error(false)
            .proxy(None) // 거쳐 가는 곳이 대신 이으면 어디로 이었는지 볼 수 없다
            .max_redirects(0)
            .max_redirects_will_error(false)
            .max_idle_connections(0)
            .timeout_connect(Some(Duration::from_secs(6)))
            .user_agent(WHO)
            .build();
        let names = Names { stand_in, ..Default::default() };
        Web { agent: ureq::Agent::with_parts(config, DefaultConnector::default(), names), plain: stand_in.is_some(), wait: WAIT, from: None }
    }

    pub fn within(&self, wait: Duration) -> Web {
        Web { wait, ..self.clone() }
    }

    pub fn from(&self, page: &str) -> Web {
        Web { from: Some(page.into()), ..self.clone() }
    }

    /// 주소 하나를 연다. 넘겨질 때마다 처음부터 다시 확인한다.
    pub fn get(&self, url: &str, want: &Want) -> Result<Got, Miss> {
        let end = Instant::now() + self.wait;
        let mut at = link::parse(url).ok_or(Miss::Barred)?;
        let mut cookies = Cookies::default(); // 쿠키를 주고 다시 부르는 곳이 있다. 이번 한 번만 들고 있다
        for hop in 0..=HOPS {
            let barred = if hop == 0 { Miss::Barred } else { Miss::Astray };
            if !allowed(&at) {
                return Err(barred);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Miss::Slow);
            }
            let r = self.ask(&at, want, &cookies, left).map_err(|e| miss(&e, barred))?;
            let to = r.headers().get("location").and_then(|v| std::str::from_utf8(v.as_bytes()).ok()).map(String::from);
            match to.filter(|_| r.status().is_redirection()) {
                Some(to) => {
                    cookies.keep(&at, r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()));
                    at = at.join(&to).map_err(|_| Miss::Astray)?;
                }
                None => return take(r, at.as_str(), want),
            }
        }
        Err(Miss::Astray)
    }

    fn ask(&self, at: &Url, want: &Want, cookies: &Cookies, left: Duration) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        let mut ask = self.agent.get(self.door(at)).config().timeout_global(Some(left)).build();
        let who = if WIKI.iter().any(|end| at.host_str().is_some_and(|h| h.ends_with(end))) { PLOP } else { "" };
        for (name, v) in [("cookie", cookies.of(at)), ("referer", self.from.clone().unwrap_or_default()), ("user-agent", who.into())] {
            if !v.is_empty() {
                ask = ask.header(name, v);
            }
        }
        ask.header("accept", want.accept).header("accept-language", "ko-KR,ko;q=0.9,en;q=0.8").call()
    }

    fn door(&self, at: &Url) -> String {
        let mut at = at.clone();
        at.set_fragment(None);
        if self.plain {
            at.as_str().replacen("https://", "http://", 1)
        } else {
            at.into()
        }
    }

    /// 이 주소가 넘기는 곳. 따라가지는 않는다.
    pub fn leads(&self, url: &str, wait: Duration) -> Option<String> {
        let at = link::parse(url).filter(allowed)?;
        let r = self.agent.head(self.door(&at)).config().timeout_global(Some(wait)).build().call().ok()?;
        let to = r.headers().get("location").filter(|_| r.status().is_redirection())?;
        std::str::from_utf8(to.as_bytes()).ok().map(String::from)
    }
}

/// 넘겨지는 동안 받은 쿠키: (받은 이름, 쿠키의 이름, 값). 준 곳에만 돌려준다.
#[derive(Default)]
struct Cookies(Vec<(String, String, String)>);

impl Cookies {
    fn keep<'a>(&mut self, at: &Url, given: impl Iterator<Item = &'a str>) {
        let host = at.host_str().unwrap_or("");
        for line in given {
            let Some((name, value)) = line.split(';').next().and_then(|p| p.split_once('=')) else { continue };
            let (host, name) = (host.to_string(), name.trim().to_string());
            self.0.retain(|(h, n, _)| (h, n) != (&host, &name));
            self.0.push((host, name, value.trim().into()));
        }
    }

    fn of(&self, at: &Url) -> String {
        let mine = self.0.iter().filter(|(h, ..)| at.host_str() == Some(h));
        mine.map(|(_, n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")
    }
}

fn miss(e: &ureq::Error, barred: Miss) -> Miss {
    match e {
        ureq::Error::Io(e) if e.kind() == io::ErrorKind::PermissionDenied => barred,
        ureq::Error::Timeout(_) => Miss::Slow,
        ureq::Error::BadUri(_) => barred,
        _ => Miss::Down,
    }
}

fn take(r: ureq::http::Response<ureq::Body>, url: &str, want: &Want) -> Result<Got, Miss> {
    if !r.status().is_success() {
        return Err(Miss::Status(r.status().as_u16()));
    }
    let ctype = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    if !ctype.is_empty() && !want.types.iter().any(|t| ctype.starts_with(t)) {
        return Err(Miss::Kind(ctype.split(';').next().unwrap_or("").trim().into()));
    }
    let mut body = vec![];
    // 작게 눌러 보낸 것이 풀리며 끝없이 커지기도 해서 푼 뒤의 크기를 잰다
    let mut from = r.into_body().into_with_config().limit(u64::MAX).reader().take(want.most as u64 + 1);
    from.read_to_end(&mut body).map_err(|e| if e.kind() == io::ErrorKind::TimedOut { Miss::Slow } else { Miss::Down })?;
    if body.len() > want.most {
        if !want.part {
            return Err(Miss::Big);
        }
        body.truncate(want.most);
    }
    Ok(Got { url: url.into(), ctype, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(u: &str) -> bool {
        Url::parse(u).is_ok_and(|u| allowed(&u))
    }

    #[test]
    fn inside_places_are_never_opened() {
        for u in [
            "http://127.0.0.1/",
            "http://127.1/",
            "http://2130706433/",
            "http://0x7f.0.0.1/",
            "http://0/",
            "http://10.0.0.5/",
            "http://172.20.1.1/",
            "http://192.168.0.1/admin",
            "http://169.254.169.254/latest/meta-data",
            "http://100.100.1.1/",
            "http://[::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[64:ff9b::a00:1]/",
            "http://[fe80::1]/",
            "http://[fd00::1]/",
            "http://[2002:7f00:1::]/",
            "http://localhost:8080/",
            "http://localhost./",
            "http://nas/",
            "http://printer.local/",
            "http://metadata.google.internal/",
            "http://user:pw@a.kr/",
            "http://a.kr:22/",
        ] {
            assert!(!ok(u), "{u}");
        }
        for u in ["https://a.kr/x", "http://8.8.8.8/", "http://[2606:4700::1111]/", "http://a.kr:8080/", "https://한글.kr/"] {
            assert!(ok(u), "{u}");
        }
    }

    #[test]
    fn a_name_that_leads_inside_is_refused_where_it_is_looked_up() {
        // 이름만 보아서는 모르는 것을 번호로 바꾼 뒤에 거른다
        let web = Web::to(None);
        let r = web.ask(&Url::parse("http://localhost:9/").unwrap(), &TEXT, &Cookies::default(), Duration::from_secs(3));
        assert_eq!(r.map(|_| ()).map_err(|e| miss(&e, Miss::Barred)), Err(Miss::Barred));
    }
}

//! 회사나 학교 망에서 밖으로 나갈 때 거쳐 가는 프록시(server/prefs.py).
//! 사람이 환경 변수로 둔 것, 설정에 적은 것, 이 PC 에 정해 둔 것 차례로 고른다. plop 이 하는 부름과 plop 이 띄우는 프로그램(AI, git)이 함께 따른다.
//! 자동 구성 스크립트(PAC)는 읽지 않는다. 그런 망에서는 주소를 설정에 적는다.
use crate::os;
use crate::prelude::*;
use parking_lot::Mutex;
use regex::Regex;
use std::process::Command;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use ureq::{Proxy, ProxyProtocol};

/// 프록시를 적어 두는 환경 변수. 앞의 것부터 본다.
const NAMES: [&str; 6] = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"];
/// 프록시를 거치지 않을 곳을 적어 두는 환경 변수.
const EXCEPT: [&str; 2] = ["NO_PROXY", "no_proxy"];
/// 띄우는 프로그램에 물려줄, 거치지 않을 곳: 이 PC 와 같은 망 안의 기계.
const NEAR: &str = "localhost,127.0.0.1,::1,.local,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
/// 이 PC 에 정해 둔 것을 다시 읽기까지. 노트북은 망을 옮기면 바뀐다.
const KEEP: Duration = Duration::from_secs(60);

/// NEAR 와 같은 곳을 우리가 부를 때 쓰는 꼴로.
fn near() -> impl Iterator<Item = String> {
    let middle = (16..32).map(|n| format!("172.{n}.*"));
    ["localhost", "127.*", "[::1]", "*.local", "10.*", "192.168.*"].into_iter().map(String::from).chain(middle)
}

/// 사람이 둔 환경 변수. 시험은 이 PC 의 것을 따르지 않는다.
fn env(names: &[&str]) -> Option<String> {
    let set = |n: &&str| std::env::var(n).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    names.iter().filter(|_| !cfg!(test)).find_map(set)
}

/// http://주소:포트 꼴이면 그것. 이름과 비밀번호가 든 주소는 받지 않는다(설정 파일에 비밀을 적지 않는다).
fn address(s: &str) -> Option<String> {
    static FORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://[A-Za-z0-9.\-]+(:\d{1,5})?/?$").unwrap());
    let s = s.trim();
    FORM.is_match(s).then(|| s.trim_end_matches('/').to_string())
}

/// 이 PC 에 정해 둔 것: 주소와, 거치지 않을 곳들.
type Set = (String, Vec<String>);

/// 운영체제가 적어 둔 글에서 https 에 쓸 것.
fn from_system(set: &os::Proxy) -> Option<Set> {
    let all: Vec<&str> = set.at.split([';', ' ']).filter(|s| !s.is_empty()).collect();
    let named = |kind: &str| all.iter().find_map(|s| s.strip_prefix(kind));
    let at = named("https=").or_else(|| named("http=")).or_else(|| all.iter().copied().find(|s| !s.contains('=')))?;
    let except = set.except.split([';', ',', ' ']).filter(|s| !s.is_empty() && *s != "<local>").map(String::from);
    Some((address(&if at.contains("://") { at.to_string() } else { format!("http://{at}") })?, except.collect()))
}

fn manual() -> Option<String> {
    address(st(&conf::get()["proxy"]))
}

fn system() -> Option<Set> {
    static SEEN: Mutex<Option<(Instant, Option<Set>)>> = Mutex::new(None);
    {
        let mut seen = SEEN.lock();
        let old = match &*seen {
            Some((at, p)) if at.elapsed() < KEEP => return p.clone(),
            other => other.as_ref().and_then(|(_, p)| p.clone()),
        };
        // 읽느라 프로그램을 띄우기도 하고(macOS) 띄우는 길도 여기를 본다. 그동안은 아까 것으로 답한다
        *seen = Some((Instant::now(), old));
    }
    let now = if cfg!(test) { None } else { os::proxy().and_then(|set| from_system(&set)) };
    *SEEN.lock() = Some((Instant::now(), now.clone()));
    now
}

/// 지금 쓰는 프록시와, 그것을 정한 곳(env, manual, system).
fn now() -> Option<(String, &'static str)> {
    let own = env(&NAMES).map(|p| (p, "env"));
    own.or_else(|| manual().map(|p| (p, "manual"))).or_else(|| system().map(|(p, _)| (p, "system")))
}

/// plop 이 하는 부름이 거쳐 갈 프록시. 이 PC 와 같은 망 안으로는 바로 간다.
pub fn way() -> Option<Proxy> {
    let p = Proxy::new(&now()?.0).ok()?;
    if !matches!(p.protocol(), ProxyProtocol::Http | ProxyProtocol::Https) {
        return None; // socks 로 나가는 길은 없다
    }
    let mut b = Proxy::builder(p.protocol()).host(p.host()).port(p.port());
    if let Some(name) = p.username() {
        b = b.username(name);
    }
    if let Some(word) = p.password() {
        b = b.password(word);
    }
    near().chain(except()).fold(b, |b, host| b.no_proxy(&host)).build().ok()
}

/// 사람이 거치지 말라고 정해 둔 곳들. 프록시처럼 환경 변수가 먼저다.
fn except() -> Vec<String> {
    match env(&EXCEPT) {
        Some(own) => own.split([',', ' ']).filter(|s| !s.is_empty()).map(String::from).collect(),
        None => system().map(|(_, e)| e).unwrap_or_default(),
    }
}

/// 띄우는 프로그램에 물려줄 환경 변수. 사람이 둔 환경 변수는 저절로 물려받는다.
pub fn lent() -> Vec<(&'static str, String)> {
    let Some((url, by)) = now() else { return vec![] };
    let mut out = vec![];
    if by != "env" {
        out.extend(["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"].map(|n| (n, url.clone())));
    }
    if env(&EXCEPT).is_none() {
        let to = for_programs(&except());
        out.extend(EXCEPT.map(|n| (n, to.clone())));
    }
    out
}

/// 거치지 않을 곳을 다른 프로그램이 알아듣는 꼴로. 앞머리만 적은 것(10.*)은 옮길 말이 없어 뺀다.
fn for_programs(except: &[String]) -> String {
    let own = except.iter().map(|e| e.strip_prefix('*').unwrap_or(e)).filter(|e| !e.is_empty() && !e.contains('*'));
    [NEAR].into_iter().chain(own).collect::<Vec<_>>().join(",")
}

/// 띄울 프로그램에 물려준다. 그 프로그램에 따로 정해 준 것은 그대로 둔다.
pub fn lend(cmd: &mut Command) {
    let own: Vec<_> = cmd.get_envs().map(|(k, _)| k.to_ascii_lowercase()).collect();
    for (k, v) in lent() {
        if !own.iter().any(|o| o.eq_ignore_ascii_case(k)) {
            cmd.env(k, v);
        }
    }
}

/// 화면에 보일 꼴. 환경 변수에는 이름과 비밀번호가 함께 적혀 있기도 하다.
fn bare(url: &str) -> String {
    Proxy::new(url).map(|p| format!("{}://{}:{}", p.uri().scheme_str().unwrap_or("http"), p.host(), p.port())).unwrap_or_default()
}

fn shown() -> Value {
    let (mine, system) = (manual(), system().map(|(p, _)| p));
    let via = match (&mine, &system) {
        (Some(_), _) => "manual",
        (None, Some(_)) => "system",
        _ => "",
    };
    let using = now().map(|(url, by)| if by == "env" { bare(&url) } else { url }).unwrap_or_default();
    json!({"proxy": mine.or(system.clone()).unwrap_or_default(), "via": via, "system": system.unwrap_or_default(), "using": using})
}

fn r_see(_: &A, _: &Rq) -> Res {
    Ok(shown().into())
}

fn r_set(_: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let to = match &d["proxy"] {
        Value::Null => Value::Null,
        Value::String(s) if s.is_empty() => Value::Null,
        v => address(st(v)).map(Value::from).ok_or_else(|| Bad::new(400, "proxy 는 http://주소:포트 형식이에요."))?,
    };
    conf::save(json!({"proxy": to})).map_err(|e| Bad::new(500, e))?;
    Ok(shown().into())
}

pub const PIECE: Piece = Piece {
    name: "proxy",
    routes: |r| {
        r.get("/settings/proxy", r_see);
        r.post("/settings/proxy", r_set);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outside::agent;
    use crate::{temp, testing};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    #[test]
    fn what_the_system_wrote_is_read_in_every_shape() {
        let read = |at: &str, except: &str| from_system(&os::Proxy { at: at.into(), except: except.into() });
        for (text, want) in [
            ("proxy.example:8080", Some("http://proxy.example:8080")),
            ("http=a.example:80;https=b.example:81", Some("http://b.example:81")),
            ("ftp=a.example:80 http=http://c.example:82/", Some("http://c.example:82")),
            ("socks=s.example:1080", None),
            ("name:word@proxy.example:8080", None),
            ("", None),
        ] {
            assert_eq!(read(text, "").map(|s| s.0).as_deref(), want, "{text}");
        }
        let (_, except) = read("proxy.example:8080", "*.corp.example;10.1.*;<local>;wiki").unwrap();
        assert_eq!(except, ["*.corp.example", "10.1.*", "wiki"]);
        assert_eq!(for_programs(&except), format!("{NEAR},.corp.example,wiki"));
    }

    #[test]
    fn the_written_address_is_kept_shown_and_taken_back() {
        let _d = temp::data("proxy");
        let p = testing::Plop::new();
        let none = json!({"proxy": "", "via": "", "system": "", "using": ""});
        assert_eq!(p.call("GET", "/settings/proxy", Value::Null), Ok(none.clone()));
        for bad in [json!("proxy.example:8080"), json!("http://name:word@proxy.example:1"), json!("socks5://a:1"), json!(8080)] {
            assert_eq!(p.call("POST", "/settings/proxy", json!({"proxy": bad})), Err(400), "{bad}");
        }
        let at = "http://proxy.example:8080";
        let set = json!({"proxy": at, "via": "manual", "system": "", "using": at});
        assert_eq!(p.call("POST", "/settings/proxy", json!({"proxy": format!("{at}/")})), Ok(set));
        assert_eq!(p.call("POST", "/settings/proxy", json!({"proxy": null})), Ok(none));
        assert!(way().is_none() && lent().is_empty());
    }

    #[test]
    fn a_call_goes_through_the_proxy_but_a_near_one_does_not() {
        let _d = temp::data("proxy");
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        conf::save(json!({"proxy": format!("http://{}", door.local_addr().unwrap())})).unwrap();
        let asked = std::thread::spawn(move || {
            let mut s = BufReader::new(door.accept().unwrap().0);
            let mut first = String::new();
            s.read_line(&mut first).unwrap();
            let _ = s.into_inner().write_all(b"HTTP/1.1 502 x\r\nContent-Length: 0\r\n\r\n");
            first
        });
        let calls = agent(0, Duration::from_secs(5));
        assert!(calls.get("http://away.example/x").call().is_err());
        assert_eq!(asked.join().unwrap().trim(), "CONNECT away.example:80 HTTP/1.1");
        let (near, _) = testing::web(|_, _| (200, json!({})));
        assert_eq!(calls.get(near).call().unwrap().status(), 200);
        let away = way().unwrap();
        for (host, straight) in [("192.168.0.7", true), ("172.20.1.1", true), ("[::1]", true), ("nas.local", true), ("172.40.1.1", false), ("a.example", false)]
        {
            assert_eq!(away.is_no_proxy(&format!("http://{host}/").parse().unwrap()), straight, "{host}");
        }
    }

    #[test]
    fn programs_inherit_it_unless_they_have_their_own() {
        let _d = temp::data("proxy");
        conf::save(json!({"proxy": "http://proxy.example:8080"})).unwrap();
        let mut cmd = Command::new("x");
        cmd.env("https_proxy", "http://own.example:1");
        lend(&mut cmd);
        let got = |k: &str| cmd.get_envs().find(|(n, _)| *n == k).and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned());
        assert_eq!(got("https_proxy").as_deref(), Some("http://own.example:1"));
        assert_eq!(got("HTTP_PROXY").as_deref(), Some("http://proxy.example:8080"));
        assert!(got("NO_PROXY").unwrap().starts_with("localhost,127.0.0.1"));
    }

    #[test]
    fn a_word_in_the_environment_is_not_shown() {
        assert_eq!(bare("http://name:word@proxy.example:8080"), "http://proxy.example:8080");
        assert_eq!(bare("socks5://proxy.example"), "socks5://proxy.example:1080");
    }
}

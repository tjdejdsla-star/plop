//! 명령이 어느 주소를 읽고 어디로 보내는지.
use super::shell::opts::{self, Act};
use super::shell::progs::{self, has, params, sub};
use super::shell::{Prog, Scan};
use regex::Regex;
use std::sync::LazyLock;

pub static HOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:https?://)?((?:[a-z0-9-]+\.)+[a-z0-9-]+|localhost|\[::1\])(?::(?:\d+|\$\w+|\$\{\w+\}))?(?:/|$|\?|\$)").unwrap());

/// 읽거나 보내는 주소의 이름들.
pub fn hosts(res: &Scan) -> Vec<String> {
    let mut out: Vec<String> = res
        .progs
        .iter()
        .filter(|p| has(progs::WEB, &p.name))
        .flat_map(|p| p.args.iter())
        .filter_map(|a| HOST.captures(a).map(|c| c[1].to_lowercase()))
        .filter(|h| !h.ends_with(".json") && !h.ends_with(".html") && !h.ends_with(".txt") && !h.ends_with(".zip"))
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn local(hosts: &[String]) -> bool {
    !hosts.is_empty() && hosts.iter().all(|h| matches!(h.as_str(), "127.0.0.1" | "localhost" | "0.0.0.0" | "[::1]"))
}

/// 코드 글에 적힌 주소가 모두 이 PC 안의 것인가(하나도 없으면 아니다).
pub fn own_urls(text: &str) -> bool {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)https?://([^/:\s'\x22`]*)").unwrap());
    let all: Vec<String> = URL.captures_iter(text).map(|c| c[1].to_lowercase()).collect();
    local(&all) && !super::words::MAIL_CODE.is_match(text)
}

/// 화면에 적을 주소의 이름. 머리말이나 브라우저 이름처럼 선택에 딸린 값은 주소로 읽지 않는다. 모르면 빈 글.
pub fn place(p: &Prog) -> String {
    let host = |word: &String| {
        let name = super::card::host(word);
        // 변수가 섞인 주소는 어디인지 모른다
        (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "._-".contains(c))).then_some(name)
    };
    let (options, mut words) = opts::given(&p.name, &p.args);
    words.extend(options.into_iter().filter(|o| o.name == "url").map(|o| o.value));
    if matches!(p.name.as_str(), "curl" | "wget") {
        // 주소를 여럿 적을 수 있다. 본문이나 머리말에 들어 있는 주소는 받는 곳이 아니다.
        let mut names = vec![];
        for name in words.iter().filter(|w| w.contains("://") || HOST.is_match(w)).filter_map(host) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        return if local(&names) { names[0].clone() } else { crate::util::cut(&names.join(", "), 120) };
    }
    if words.is_empty() {
        words = progs::plain(&p.args).into_iter().map(String::from).collect();
    }
    let url = words.iter().find(|a| a.contains("://")).or_else(|| words.iter().find(|a| HOST.is_match(a)));
    url.and_then(host).unwrap_or_default()
}

/// 적힌 선택만 보아도 보내는 명령인가. 앞 명령에서 이어 받는 글은 sends 가 함께 본다.
pub fn posts(p: &Prog) -> bool {
    declared(p) || form(p, false) || opts::given(&p.name, &p.args).0.iter().any(gives)
}

/// 인터넷에 읽기만이 아니라 보내는가.
pub fn web_sends(res: &Scan) -> bool {
    res.progs.iter().enumerate().any(|(k, p)| has(progs::WEB, &p.name) && sends(res, k, p))
}

/// 줄의 k 번째 프로그램이 보내는가. 이어 받는 글까지 본다.
pub fn sends(res: &Scan, k: usize, p: &Prog) -> bool {
    posts(p) || form(p, fed(res, k))
}

pub fn fed(res: &Scan, k: usize) -> bool {
    res.pipes.contains_key(&k) || res.takes.iter().any(|t| t.at == k) || res.docs.iter().any(|d| d.0 == k)
}

fn declared(p: &Prog) -> bool {
    static FORM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(-d.*|--data\S*|-F.*|--form\S*|-T.*|--upload-file.*|--json.*|--post-data.*|--post-file.*|--body-\S*)$").unwrap());
    static VERB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(-X|--request=|--method=)?(POST|PUT|PATCH|DELETE)$").unwrap());
    let a = params(&p.args);
    let ps = a.get(&["method", "custommethod"]).is_some_and(|m| !matches!(m.to_lowercase().as_str(), "get" | "head" | "options"))
        || a.named.iter().any(|(n, _)| ["body", "infile", "form"].iter().any(|f| n.len() >= 2 && f.starts_with(n.as_str())))
        || a.get(&["transfertype"]).is_some_and(|t| t.to_lowercase().starts_with("upload"));
    let native = p.name.starts_with("invoke-") || p.name == "start-bitstransfer";
    ps || p.args.iter().any(|x| VERB.is_match(x)) || !native && p.args.iter().any(|x| FORM.is_match(x))
}

/// 이 옵션이 무엇을 실어 보내는가. 파일에 적힌 설정이나 주소를 따르는 것은 무엇을 보낼지 몰라 보내는 것으로 친다.
fn gives(o: &opts::Opt) -> bool {
    let v = o.value.as_str();
    match (o.act, o.name) {
        (Act::Send | Act::Auth, _) => true,
        (Act::Look, "request" | "method") => !matches!(v.to_lowercase().as_str(), "" | "get" | "head" | "options"),
        (Act::Look, "header" | "proxy-header" | "url") => v.starts_with('@'),
        (Act::Look, "url-query") => v.contains('@'),
        (Act::Look, "cookie") => !v.is_empty() && !v.contains('='),
        (Act::Look, "execute") => v.contains('=') && !v.trim_start().starts_with("robots"),
        _ => false,
    }
}

/// http(httpie)는 주소 뒤에 칸=값, 칸@파일 을 적거나 글을 이어 받으면 보낸다. lynx 는 옵션으로 보낸다.
fn form(p: &Prog, fed: bool) -> bool {
    static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.\[\]-]+(?::?=[^=]|:?=$|:?=?@)").unwrap());
    match p.name.as_str() {
        "http" | "https" => {
            fed || p.args.iter().any(|a| a.starts_with('@') || a.starts_with("--raw") || a.starts_with("--session") || !a.starts_with('-') && FIELD.is_match(a))
        }
        "lynx" => p.args.iter().any(|a| a.starts_with("-post") || a.starts_with("-cmd_script")),
        _ => false,
    }
}

/// 반복문에서 값이 달라져도 보내는 곳이 모두 이 컴퓨터인가. 조합이 많거나 불확실하면 묻는다.
fn every_request(words: &[Vec<String>], check: impl Fn(&[String]) -> bool) -> bool {
    let mut size = 1;
    for values in words {
        size *= values.len();
        if size == 0 || size > 48 {
            return false;
        }
    }
    (0..size).all(|mut n| {
        let args = words
            .iter()
            .map(|v| {
                let arg = v[n % v.len()].clone();
                n /= v.len();
                arg
            })
            .collect::<Vec<_>>();
        check(&args)
    })
}

fn near(a: &str) -> bool {
    static HERE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(r"(?i)^(?:https?://)?(?:127\.0\.0\.1|0\.0\.0\.0|localhost|\[::1\])", r"(?::(?:\d+(?:\$\w+)?|\$\w+|\$\{\w+\}))?(?:/|\?|$)")).unwrap()
    });
    HERE.is_match(a)
}

/// 적힌 목적지로 곧장 가는지 알 수 없으면 그 주소에 대한 이전 허락을 쓰지 않는다.
fn detour(name: &str, options: &[opts::Opt]) -> bool {
    let mut follows = name == "wget";
    for o in options {
        match (o.act, o.name) {
            (Act::Follow | Act::Auth | Act::Via, _) | (Act::Send, "config" | "input-file" | "netrc-file") => return true,
            (Act::Look, "execute") if gives(o) => return true,
            (Act::Look, "url") if o.value.starts_with('@') => return true,
            (Act::Look, "max-redirect") => follows = o.value != "0",
            _ => {}
        }
    }
    follows
}

pub fn indirect(res: &Scan) -> bool {
    res.progs.iter().enumerate().any(|(k, p)| {
        if !has(progs::WEB, &p.name) || !sends(res, k, p) {
            return false;
        }
        match p.name.as_str() {
            "curl" | "wget" => detour(&p.name, &opts::given(&p.name, &p.args).0),
            "http" | "https" => p.args.iter().any(|a| {
                a.starts_with("--proxy")
                    || a.starts_with("--follow")
                    || a.starts_with("--session")
                    || a.starts_with('-') && !a.starts_with("--") && a.contains('F')
            }),
            "invoke-webrequest" | "invoke-restmethod" => params(&p.args).get(&["proxy", "websession"]).is_some(),
            _ => false,
        }
    })
}

fn direct(res: &Scan, name: &str, args: &[String]) -> bool {
    let (options, rest) = opts::given(name, args);
    if detour(name, &options) {
        return false;
    }
    let mut target = false;
    for o in options {
        match (o.act, o.name) {
            (Act::Look, "url") if !near(&o.value) => return false,
            (Act::Look, "url") => target = true,
            _ => {}
        }
    }
    for word in rest {
        if near(&word) {
            target = true;
        } else if !header_only(res, &word) {
            return false;
        }
    }
    target
}

/// 한 변수에 담아 둔 정적인 머리말 한 쌍은 주소가 아니다.
fn header_only(res: &Scan, word: &str) -> bool {
    static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:-H|--header)\s+[\w-]+:[\w./+;-]+$").unwrap());
    let Some(name) = word.strip_prefix('$') else { return false };
    if !res.known.contains(name) {
        return false;
    }
    let said = res.spelled(word);
    said.len() > 1 && said[1..].iter().all(|s| HEADER.is_match(s))
}

/// 섞어 적은 여러 요청에서 파일과 목적지는 그 요청 안에서 짝짓는다.
pub fn stays(res: &Scan, all_local: bool) -> bool {
    res.progs.iter().enumerate().filter(|(_, p)| has(progs::WEB, &p.name)).all(|(k, p)| {
        let explicit = declared(p) || form(p, fed(res, k));
        if !explicit && !opts::given(&p.name, &p.args).0.iter().any(gives) {
            return true;
        }
        if explicit && !all_local {
            return false;
        }
        if !matches!(p.name.as_str(), "curl" | "wget") {
            return all_local && p.args.iter().any(|a| near(a));
        }
        let here = |args: &[String]| direct(res, &p.name, args);
        res.requests.get(&k).map_or_else(|| here(&p.args), |words| every_request(words, here))
    })
}

pub fn web_only(res: &Scan) -> bool {
    res.progs.iter().any(|p| has(progs::WEB, &p.name))
        && res.progs.iter().all(|p| progs::reads(p) || has(progs::WEB, &p.name))
        && res.writes.iter().all(|w| super::place::sink(&w.path))
}

/// 이 인자가 다른 명령의 결과나 값이 무엇인지 알 수 없는 변수를 싣고 있는가.
pub fn carries(arg: &str, res: &Scan) -> bool {
    static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{?(?:env:)?([A-Za-z_]\w*|.)|%([A-Za-z_]\w*)%|!([A-Za-z_]\w*)!").unwrap());
    arg.contains("$()") || arg.contains("/dev/fd/") || VAR.captures_iter(arg).any(|c| !(1..=3).filter_map(|k| c.get(k)).any(|m| res.known.contains(m.as_str())))
}

/// 다른 컴퓨터의 자리(사용자@컴퓨터:길). 한 글자는 드라이브(C:)라 사용자가 붙었을 때만 친다.
pub static REMOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[\w.-]+@(?P<a>[\w.-]+)|(?P<b>[\w.-]{2,})):").unwrap());

pub fn remote_host(arg: &str) -> Option<String> {
    let c = REMOTE.captures(arg)?;
    c.name("a").or_else(|| c.name("b")).map(|m| m.as_str().to_string())
}

/// 화면에 띄우는 프로그램에 웹 주소를 주었으면 그 자리.
pub fn opens_page(p: &Prog) -> Option<String> {
    has(progs::APPS, &p.name).then(|| p.args.iter().find_map(|a| HOST.captures(a)))?.map(|c| c[1].to_lowercase())
}

/// 앱을 여는 것은 여는 앱과 여는 자리마다 따로 기억한다. 무엇을 하는지 알 수 없으면 None(매번 묻기).
pub fn app_sig(p: &Prog) -> Option<String> {
    if let Some(sig) = super::mac::app_sig(p) {
        return sig;
    }
    if let Some(host) = opens_page(p) {
        return Some(format!("화면:열기 {host}"));
    }
    if p.name == "start-process" {
        let a = params(&p.args);
        let what = a.get(&["filepath"]).or_else(|| a.pos.iter().find(|x| !x.is_empty() && !x.starts_with('/')).cloned()).unwrap_or_default();
        return Some(format!("화면:열기 {}", super::shell::base(&what)));
    }
    Some(format!("화면:{}", sub(p)))
}

/// 인자에 적힌 다른 컴퓨터의 나눔 폴더(\\\\컴퓨터\\…).
pub fn shares(res: &Scan) -> Vec<String> {
    static SHARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:.*filesystem::)?[\\/]{2}([\w.-]*\w[\w.@-]*)[\\/]").unwrap());
    let mut all: Vec<String> =
        res.progs.iter().flat_map(|p| &p.args).filter_map(|a| SHARE.captures(a)).map(|c| format!("읽기:\\\\{}", c[1].to_lowercase())).collect();
    all.dedup();
    all
}

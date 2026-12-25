//! 명령이 어느 주소를 읽고 어디로 보내는지.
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

/// 인터넷에 읽기만이 아니라 보내는가.
pub fn web_sends(res: &Scan) -> bool {
    static FORM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(-d.*|--data\S*|-F.*|--form\S*|-T.*|--upload-file.*|--json.*|--post-data.*|--post-file.*|--body-\S*)$").unwrap());
    static VERB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(-X|--request=|--method=)?(POST|PUT|PATCH|DELETE)$").unwrap());
    res.progs.iter().any(|p: &Prog| {
        if !has(progs::WEB, &p.name) {
            return false;
        }
        let a = params(&p.args);
        let ps = a.get(&["method", "custommethod"]).is_some_and(|m| !matches!(m.to_lowercase().as_str(), "get" | "head" | "options"))
            || a.named.iter().any(|(n, _)| ["body", "infile", "form"].iter().any(|f| n.len() >= 2 && f.starts_with(n.as_str())))
            || a.get(&["transfertype"]).is_some_and(|t| t.to_lowercase().starts_with("upload"));
        let native = p.name.starts_with("invoke-") || p.name == "start-bitstransfer";
        ps || p.args.iter().any(|x| VERB.is_match(x)) || !native && p.args.iter().any(|x| FORM.is_match(x))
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

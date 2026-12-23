//! 명령이 어느 주소를 읽고 어디로 보내는지.
use super::shell::progs::{self, has, params};
use super::shell::{Prog, Scan};
use regex::Regex;
use std::sync::LazyLock;

pub static HOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:https?://)?((?:[a-z0-9-]+\.)+[a-z0-9-]+|localhost|\[::1\])(?::\d+)?(?:/|$|\?)").unwrap());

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

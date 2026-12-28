//! 프로그램에 준 옵션을 하나씩 읽는다. 짧은 것은 한 글자씩 풀고(-sLo 파일), 긴 것은 앞부분만 적어도 그것으로 본다.
use super::progs::{git_args, has, plain, Names};
use super::Prog;
use regex::Regex;
use std::sync::LazyLock;
use Act::*;

/// 옵션 하나가 하는 일.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// 값에 적힌 파일에 쓴다
    Write,
    /// 값에 적힌 명령을 돌린다
    Run,
    /// 이 옵션부터 뒤에 적은 낱말들을 명령으로 돌린다
    Rest,
    /// 바깥으로 보낸다
    Send,
    /// 다른 길로 돌아간다(프록시, 이름 바꿔치기)
    Via,
    /// 응답에 적힌 주소를 다시 따른다
    Follow,
    /// 따로 지정하지 않은 인증 파일을 읽는다
    Auth,
    /// 값을 보아야 아는 것
    Look,
    /// 읽기만 하지 않는다
    Odd,
}

struct Kit {
    /// 값을 받는 짧은 옵션
    takes: &'static str,
    /// 값을 받는 긴 옵션 가운데 marks 에 없고 자주 쓰는 것
    longs: Names,
    /// 눈여겨볼 옵션: 하는 일, 짧은 이름, 긴 이름들
    marks: &'static [(Act, char, &'static str)],
    /// 눈여겨볼 옵션의 앞부분과 글자가 같지만 따로 있는 것
    own: Names,
}

/// 짧은 이름이 없는 옵션
const NO: char = '\0';
const NONE: Names = Names(&[]);

const CURL: Kit = Kit {
    takes: "AbcCdDeEFHKmoPQrtTuUwxXyYz",
    longs: Names(&[
        "max-time connect-timeout retry retry-delay retry-max-time user-agent user cacert capath cert cert-type key key-type pass range referer",
        "limit-rate max-redirs max-filesize keepalive-time keepalive-cnt unix-socket abstract-unix-socket interface ciphers tls-max tls13-ciphers",
        "proto proto-default proto-redir speed-limit speed-time noproxy proxy-user time-cond continue-at local-port dns-servers aws-sigv4",
        "oauth2-bearer pinnedpubkey parallel-max happy-eyeballs-timeout-ms expect100-timeout request-target rate create-file-mode",
    ]),
    marks: &[
        (Send, 'd', "data data-raw data-binary data-ascii data-urlencode json"),
        (Send, 'F', "form form-string"),
        (Send, 'T', "upload-file"),
        (Send, 'K', "config"),
        (Send, 'Q', "quote"),
        (Send, NO, "variable etag-compare mail-from mail-rcpt netrc-file"),
        (Follow, 'L', "location location-trusted follow"),
        (Auth, 'n', "netrc netrc-optional"),
        (Look, 'X', "request"),
        (Look, 'H', "header proxy-header"),
        (Look, 'b', "cookie"),
        (Look, 'w', "write-out"),
        (Look, NO, "url url-query"),
        (Via, 'x', "proxy preproxy socks4 socks4a socks5 socks5-hostname resolve connect-to doh-url"),
        (Write, 'o', "output output-dir"),
        (Write, 'D', "dump-header"),
        (Write, 'c', "cookie-jar"),
        (Write, NO, "trace trace-ascii stderr libcurl hsts alt-svc etag-save ssl-sessions"),
    ],
    own: Names(&["head"]),
};
const WGET: Kit = Kit {
    takes: "aABDeiIlnoOPQRtTUwX",
    longs: Names(&["timeout tries wait waitretry header user-agent user password level quota accept reject domains referer base limit-rate"]),
    marks: &[
        (Send, 'i', "input-file"),
        (Send, NO, "post-data post-file body-data body-file config load-cookies"),
        (Look, 'e', "execute"),
        (Look, NO, "method"),
        (Look, NO, "max-redirect"),
        (Run, NO, "use-askpass"),
        (Write, 'o', "output-file"),
        (Write, 'O', "output-document"),
        (Write, 'a', "append-output"),
        (Write, 'P', "directory-prefix"),
        (Write, NO, "save-cookies warc-file rejected-log hsts-file"),
    ],
    own: NONE,
};
const AWK: Kit = Kit {
    takes: "FvfilEpod",
    longs: Names(&["field-separator assign"]),
    marks: &[
        (Odd, 'f', "file"),
        (Odd, 'i', "include"),
        (Odd, 'l', "load"),
        (Odd, 'E', "exec"),
        (Odd, 'D', "debug"),
        (Write, 'o', "pretty-print"),
        (Write, 'p', "profile"),
        (Write, 'd', "dump-variables"),
    ],
    own: NONE,
};

fn kit(name: &str, args: &[String]) -> Option<Kit> {
    let simple = |takes, marks| Some(Kit { takes, longs: NONE, marks, own: NONE });
    match name {
        "curl" => Some(CURL),
        "wget" => Some(WGET),
        "awk" | "gawk" => Some(AWK),
        "sort" => simple("kotTS", &[(Write, 'o', "output"), (Run, NO, "compress-program")]),
        "base64" => simple("biow", &[(Write, 'o', "output")]),
        "tree" => simple("LPIHTo", &[(Write, 'o', "output"), (Odd, 'R', "")]),
        "file" => simple("eFfmP", &[(Odd, 'C', "compile")]),
        "fd" => simple("dtecEjCSo", &[(Rest, 'x', "exec"), (Rest, 'X', "exec-batch")]),
        "bat" => simple("lHmr", &[(Run, NO, "pager")]),
        "ag" => simple("ABCgGmpW", &[(Run, NO, "pager")]),
        "man" => simple("CLMmSsEpP", &[(Run, 'P', "pager")]),
        "less" | "more" => {
            simple("bhjkoOpPtTxyzD", &[(Write, 'o', "log-file"), (Write, 'O', "LOG-FILE"), (Odd, 'k', "lesskey-file lesskey-src lesskey-content")])
        }
        "git" => match *plain(args).first()? {
            "grep" => simple("ABCefmO", &[(Run, 'O', "open-files-in-pager")]),
            "ls-remote" => simple("o", &[(Run, NO, "exec upload-pack")]),
            "clone" => simple("bocju", &[(Run, 'u', "upload-pack")]),
            "fetch" | "pull" => simple("joXs", &[(Run, NO, "upload-pack")]),
            "push" => simple("o", &[(Run, NO, "exec receive-pack")]),
            "rebase" => simple("xsXC", &[(Run, 'x', "exec")]),
            "diff" | "log" | "show" | "whatchanged" | "stash" | "reflog" => simple("GOSUln", &[(Write, NO, "output"), (Odd, NO, "ext-diff")]),
            _ => None,
        },
        _ => None,
    }
}

/// 준 옵션 하나. at 은 그 옵션이 적힌 자리.
#[derive(Debug)]
pub struct Opt {
    pub act: Act,
    pub name: &'static str,
    pub value: String,
    pub at: usize,
}

/// 눈여겨볼 옵션들과, 옵션도 그 값도 아닌 낱말들. 모르는 프로그램이면 낱말은 비어 있다.
pub fn given(name: &str, args: &[String]) -> (Vec<Opt>, Vec<String>) {
    let (mut opts, mut rest) = (vec![], vec![]);
    let cut = if name == "git" { git_args(args) } else { args.to_vec() };
    let lead = args.len() - cut.len();
    let Some(kit) = kit(name, &cut) else { return (opts, rest) };
    let next = |k: usize| cut.get(k + 1).cloned().unwrap_or_default();
    let mut k = 0;
    while k < cut.len() {
        let a = cut[k].as_str();
        let at = lead + k;
        k += 1;
        if a == "--" {
            rest.extend_from_slice(&cut[k..]);
            break;
        }
        if let Some(long) = a.strip_prefix("--").filter(|l| !l.is_empty()) {
            let (word, glued) = long.split_once('=').map_or((long, None), |(w, v)| (w, Some(v.to_string())));
            // curl 은 --expand-data 처럼 앞에 붙여 변수를 펼친다
            let word = word.strip_prefix("expand-").filter(|_| name == "curl").unwrap_or(word);
            let all = || kit.marks.iter().flat_map(|(act, _, names)| names.split(' ').map(move |n| (*act, n))).filter(|(_, n)| !n.is_empty());
            let hits: Vec<_> = match all().find(|(_, n)| *n == word) {
                Some(hit) => vec![hit],
                None if has(kit.own, word) || has(kit.longs, word) => vec![],
                None => all().filter(|(_, n)| n.starts_with(word)).collect(),
            };
            let valued = !hits.is_empty() && hits.iter().all(|(act, _)| !matches!(act, Odd | Auth | Follow)) || has(kit.longs, word);
            let value = glued.clone().unwrap_or_else(|| if valued { next(k - 1) } else { String::new() });
            opts.extend(hits.into_iter().map(|(act, name)| Opt { act, name, value: value.clone(), at }));
            k += usize::from(valued && glued.is_none());
        } else if let Some(shorts) = a.strip_prefix('-').filter(|s| !s.is_empty() && *s != "-") {
            for (i, c) in shorts.char_indices() {
                let takes = kit.takes.contains(c);
                let glued = &shorts[i + c.len_utf8()..];
                // git grep -O 의 값은 붙여 적은 것만이다
                let apart = takes && glued.is_empty() && !(name == "git" && c == 'O');
                let value = if apart { next(k - 1) } else { glued.to_string() };
                if let Some((act, _, names)) = kit.marks.iter().find(|m| m.1 == c) {
                    let value = if matches!(act, Auth | Follow) { String::new() } else { value };
                    opts.push(Opt { act: *act, name: names.split(' ').next().unwrap_or(""), value, at });
                }
                k += usize::from(apart);
                if takes || c == 'x' && name == "fd" || c == 'X' && name == "fd" {
                    break;
                }
            }
        } else {
            rest.push(a.to_string());
        }
    }
    (opts, rest)
}

/// 이 프로그램의 옵션 가운데 읽기만 하는 것을 벗어나는 것이 있는가.
pub fn acts(name: &str, args: &[String]) -> bool {
    given(name, args).0.iter().any(|o| matches!(o.act, Write | Run | Rest | Odd))
}

/// 옵션에 적어 돌리게 하는 명령들. 낱말로 적은 것은 낱말 그대로, 한 줄 글이면 낱말 하나다.
pub fn runs(name: &str, args: &[String]) -> Vec<Vec<String>> {
    let end = |k: usize| args[k..].iter().position(|a| a == ";").map_or(args.len(), |n| k + n);
    let of = |o: Opt| match o.act {
        Run => Some(vec![o.value]),
        Rest => {
            let from = (o.at + 1).min(args.len());
            // --exec rm 처럼 떨어져 있으면 값은 뒤에 적은 낱말들의 첫째다
            let glued = args.get(from) != Some(&o.value) || args[o.at].ends_with(&o.value);
            let first = (glued && !o.value.is_empty()).then_some(o.value);
            Some(first.into_iter().chain(args[from..end(from)].iter().cloned()).collect())
        }
        _ => None,
    };
    // git -c core.pager='…' 처럼 그 자리에서만 바꾸는 설정
    let lead = if name == "git" { args.len() - git_args(args).len() } else { 0 };
    let set = args[..lead].iter().zip(args.iter().skip(1)).filter(|(a, _)| *a == "-c").filter_map(|(_, v)| v.split_once('='));
    let set = set.filter(|(n, _)| runs_kept(n)).filter_map(|(_, v)| kept(v)).map(|t| vec![t.to_string()]);
    given(name, args).0.into_iter().filter_map(of).filter(|w| w.iter().any(|t| !t.trim().is_empty())).chain(set).collect()
}

/// 여기에 담은 글을 다른 프로그램이 명령으로 돌리는 환경 변수와 git 설정인가.
pub fn runs_kept(name: &str) -> bool {
    static KEPT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:(?:git_|bat_|man|system_)?pager|git_external_diff|(?:git_|git_sequence_)?editor|visual|lessopen|lessclose|git_ssh(?:_command)?|(?:git|ssh)_askpass|alias\..+|(?:.+\.)?(?:pager|editor|\w*command|cmd|helper|external|textconv|clean|smudge|process|driver|program|askpass|uploadpack|receivepack)|pager\..+)$").unwrap()
    });
    KEPT.is_match(name)
}

/// 그렇게 담은 글에서 돌릴 명령. 늘 쓰는 보기 프로그램과 ssh 는 그 프로그램이 하던 일이라 따로 보지 않는다.
pub fn kept(text: &str) -> Option<&str> {
    const USUAL: Names = Names(&["ssh less more cat delta true false : code vim vi nano osxkeychain store cache manager"]);
    let text = text.trim_start_matches(['!', '|', '-']).trim();
    let mut words = text.split_whitespace();
    let first = super::base(words.next().unwrap_or(""));
    // cat 파일 처럼 여는 것을 적었으면 본다
    let calm = first == "ssh" || words.all(|w| w.starts_with('-'));
    let usual = calm && has(USUAL, &first) && !text.contains([';', '|', '&', '$', '`', '\n', '+', '<', '>']);
    (!usual && !text.is_empty()).then_some(text)
}

/// 옵션으로 적은, 쓰는 파일들. - 는 화면이다.
pub fn writes(p: &Prog) -> Vec<String> {
    let of = |o: Opt| (o.act == Write && !matches!(o.value.as_str(), "" | "-")).then_some(o.value);
    given(&p.name, &p.args).0.into_iter().filter_map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_shortened_names_are_told_apart() {
        let of = |line: &str| {
            let words: Vec<String> = line.split(' ').map(String::from).collect();
            let (opts, rest) = given(&words[0], &words[1..]);
            (opts.into_iter().map(|o| format!("{} {}", o.name, o.value).trim_end().to_owned()).collect::<Vec<_>>().join(", "), rest.join(" "))
        };
        let both = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(of("curl -sSLo a.html -A -d x.example"), both("location, output a.html", "x.example"));
        assert_eq!(of("curl --max-time 5 --outp a --head x.example"), both("output a, output-dir a", "x.example"));
        assert_eq!(of("wget -nv -Pdl --method=PUT x.example"), both("directory-prefix dl, method PUT", "x.example"));
        assert_eq!(of("git -C a log --output=b c"), both("output b", "log c"));
        assert_eq!(of("sort -k2 -uob a"), both("output b", "a"));
        let run = |line: &str| {
            let words: Vec<String> = line.split(' ').map(String::from).collect();
            runs(&words[0], &words[1..])
        };
        for line in ["fd a -x wc -l", "fd a -xwc -l", "fd a --exec wc -l", "fd a --exec=wc -l", "fd a -Hx wc -l ; -x"] {
            assert_eq!(run(line)[0], ["wc", "-l"], "{line}");
        }
    }
}

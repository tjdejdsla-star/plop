//! 명령이 밖으로 내보내는 것과 그것이 가는 곳. 파일은 이름만, 글은 앞부분만 적고 비밀번호와 키는 옮겨 적지 않는다.
use super::*;
use crate::permissions::shell::opts::{self, Act};
use crate::permissions::shell::progs::params;
use crate::permissions::shell::{Prog, Scan};
use crate::permissions::web;

/// 명령에서 읽어 낸 보낼 것.
#[derive(Default)]
struct Load {
    files: Vec<String>,
    /// 명령에 적힌 글
    texts: Vec<String>,
    /// 변수나 앞 명령의 결과처럼 돌려 봐야 아는 내용
    made: bool,
    login: bool,
    /// 따로 적어 둔 설정을 따라 보내는 것
    dark: bool,
}

/// 보내는 프로그램이 줄의 어디에 있는가.
struct Spot<'a> {
    res: &'a Scan,
    k: usize,
}

impl Load {
    fn text(&mut self, at: &Spot<'_>, v: &str) {
        static KEPT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)(?:^|[^\w-])(?:[\w-]*(?:password|passwd|passcode|api[-_]?key|token|secret|credential)|pass|pwd?|pin|otp|auth)[\x22']?\s*[:=]")
                .unwrap()
        });
        if web::carries(v, at.res) {
            self.made = true;
        } else if KEPT.is_match(v) {
            self.login = true;
        } else {
            self.texts.push(v.into());
        }
    }

    fn file(&mut self, at: &Spot<'_>, path: &str) {
        match path.trim() {
            "-" | "/dev/stdin" => self.fed(at),
            "" => {}
            f if web::carries(f, at.res) => self.made = true,
            f => self.files.push(name(f)),
        }
    }

    /// 앞 명령이나 파일에서 이어 받아 보내는 것.
    fn fed(&mut self, at: &Spot<'_>) {
        if let Some(t) = at.res.takes.iter().find(|t| t.at == at.k) {
            self.files.push(name(&t.path));
        } else if let Some(d) = at.res.docs.iter().find(|d| d.0 == at.k) {
            self.text(at, d.1.trim_end());
        } else {
            self.made = true;
        }
    }

    /// curl 과 wget 의 선택 하나.
    fn option(&mut self, at: &Spot<'_>, o: &opts::Opt) {
        let v = o.value.as_str();
        let value = v.split_once('=').map_or(v, |x| x.1);
        match (o.act, o.name) {
            (_, "data-raw" | "post-data" | "body-data" | "form-string") => self.text(at, v),
            (_, "upload-file" | "post-file" | "body-file") => self.file(at, v),
            (_, "form") => match value.strip_prefix(['@', '<']) {
                Some(files) => files.split(';').next().unwrap_or("").split(',').for_each(|f| self.file(at, f)),
                None => self.text(at, v),
            },
            (_, "data-urlencode") => match v.split_once('@').filter(|x| !x.0.contains('=')) {
                Some((_, f)) => self.file(at, f),
                None => self.text(at, v.trim_start_matches('=')),
            },
            (_, "data" | "data-binary" | "data-ascii" | "json") => match v.strip_prefix('@') {
                Some(f) => self.file(at, f),
                None => self.text(at, v),
            },
            (Act::Auth, _) => self.login = true,
            (Act::Send, _) => self.dark = true,
            (_, "header" | "proxy-header") if v.starts_with('@') => self.dark = true,
            (_, "header" | "proxy-header") => self.login |= signs(v),
            (_, "cookie") => self.login |= if v.contains('=') { signs(&format!("cookie-{v}")) } else { !v.is_empty() && !passing(v) },
            _ => {}
        }
    }

    /// httpie 가 주소 뒤에 적는 칸들.
    fn fields(&mut self, at: &Spot<'_>, p: &Prog) {
        static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^([\w.\[\]-]*)(:=@|=@|==|:=|=|@|:)(.*)$").unwrap());
        let words = p.args.iter().filter(|a| !a.starts_with('-')).skip_while(|a| a.chars().all(|c| c.is_ascii_uppercase())).skip(1);
        for c in words.filter_map(|a| FIELD.captures(a)) {
            match &c[2] {
                ":=@" | "=@" | "@" => self.file(at, c[3].split(';').next().unwrap_or("")),
                "=" | ":=" => self.text(at, &format!("{}={}", &c[1], &c[3])),
                ":" => self.login |= signs(&c[0]),
                _ => {}
            }
        }
        if web::fed(at.res, at.k) {
            self.fed(at);
        }
    }

    /// 윈도우의 Invoke-WebRequest 와 파일 옮기기.
    fn native(&mut self, at: &Spot<'_>, p: &Prog) {
        let a = params(&p.args);
        if let Some(f) = a.get(&["infile", "source"]) {
            self.file(at, &f);
        }
        if let Some(b) = a.get(&["body"]) {
            self.text(at, &b);
        }
        self.made |= a.get(&["form"]).is_some();
        self.login |= a.get(&["credential", "token"]).is_some() || a.get(&["headers"]).is_some_and(|h| h.split(['{', ';']).any(signs));
    }

    fn told(self, first: &str) -> String {
        let mut out = vec![first.to_string(), list(&self.files), letter(&self.texts)];
        if self.made {
            out.push("실행할 때 정해지는 내용".into());
        }
        if self.login {
            out.push("로그인 정보".into());
        }
        out.retain(|s| !s.is_empty());
        if self.dark {
            out.push(if out.is_empty() { UNSEEN } else { "그 밖의 내용" }.into());
        }
        or(out.join(", "), "내용 없이 요청만")
    }
}

/// 누구인지 밝히는 값인가: 로그인 머리말, 열쇠, 로그인된 쿠키.
fn signs(v: &str) -> bool {
    static AUTH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^[\s'\x22]*(?:(?:proxy-)?authorization|cookie|(?:x-)?[\w-]*(?:api-?key|token|auth|session|secret|sid)[\w-]*)[\s'\x22]*[:=]").unwrap()
    });
    AUTH.is_match(v)
}

/// k 번째 프로그램이 인터넷으로 보내는 것.
pub fn what(res: &Scan, k: usize, p: &Prog) -> String {
    static LOGIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:-u.*|--user(?:=.*)?|--(?:http-|proxy-)?(?:user|password)(?:=.*)?|--oauth2-bearer.*|--auth(?:=.*)?)$").unwrap());
    let (at, mut load) = (Spot { res, k }, Load::default());
    if matches!(p.name.as_str(), "http" | "https") {
        load.fields(&at, p);
    } else if p.name.starts_with("invoke-") || p.name == "start-bitstransfer" {
        load.native(&at, p);
    } else {
        opts::given(&p.name, &p.args).0.iter().for_each(|o| load.option(&at, o));
    }
    load.login |= p.args.iter().any(|a| LOGIN.is_match(a));
    let gone = p.args.iter().any(|a| matches!(a.trim_start_matches("-X").trim_start_matches("--request="), "DELETE" | "delete"));
    load.told(if gone { "삭제 요청" } else { "" })
}

/// 다른 컴퓨터와 파일을 주고받는 명령. 마지막 자리가 이 컴퓨터면 보내는 것이 아니라 받아 오는 것이다.
pub(super) fn transfer(p: &Prog) -> Option<(&'static str, Plain)> {
    static AFAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/\\]{2,}:").unwrap());
    let far = |a: &str| AFAR.is_match(a) || p.name == "sftp" && a.contains('@');
    let place = |a: &str| host(if a.contains("://") { a } else { a.split(':').next().unwrap_or(a) });
    let named = |all: &[&str]| list(&all.iter().map(|a| name(a.rsplit(':').next().unwrap_or(a))).collect::<Vec<_>>());
    let words = words(p);
    let (to, from) = words.split_last()?;
    let sync = p.name == "rsync";
    let gone = sync
        && p.args.iter().take_while(|a| *a != "--").any(|a| {
            matches!(
                a.as_str(),
                "--del"
                    | "--delete"
                    | "--delete-before"
                    | "--delete-during"
                    | "--delete-delay"
                    | "--delete-after"
                    | "--delete-excluded"
                    | "--delete-missing-args"
            )
        });
    let source = sync && p.args.iter().take_while(|a| *a != "--").any(|a| a == "--remove-source-files");
    let local = !far(to) && !from.iter().any(|a| far(a));
    if local && matches!(p.name.as_str(), "scp" | "pscp") && !from.is_empty() {
        let line = rows(&[("파일", &named(from)), ("복사할 곳", to)], "");
        return Some(("파일 복사하기", Plain::cmd(30, "파일을 복사해도 될까요?", line)));
    }
    let dry = |a: &str| {
        a == "--dry-run"
            || a.strip_prefix('-')
                .is_some_and(|flags| !flags.starts_with('-') && flags.split(['e', 'f', 'B', 'M', 'T']).next().is_some_and(|v| v.contains('n')))
    };
    if sync && p.args.iter().take_while(|a| *a != "--").any(|a| dry(a)) {
        let p = Plain::cmd(10, "동기화할 항목을 확인해도 될까요?", rows(&[("대상", to)], "파일은 바뀌지 않아요."));
        return Some(("동기화할 항목 확인하기", if local { p } else { p.out() }));
    }
    let deleting = "폴더 동기화하고 파일 지우기";
    if source || gone && !far(to) {
        let note =
            stack(&[if gone { "받는 곳에만 있던 파일은 지워져요." } else { "" }.into(), if source { "복사한 원본 파일도 지워져요." } else { "" }.into()]);
        let line = rows(&[("가져올 곳", &from.join(", ")), ("복사할 곳", to)], &note);
        let p = Plain::cmd(93, "폴더를 동기화하고 파일을 지워도 될까요?", line);
        return Some((deleting, if local { p } else { p.out() }));
    }
    if far(to) {
        let last = if gone { "받는 곳에만 있던 파일은 지워져요." } else { SENT };
        let what = or(named(from), UNSEEN);
        let mut destination = place(to);
        if gone {
            if let Some((_, path)) = to.rsplit_once(':').filter(|(_, path)| !path.is_empty() && !path.starts_with("//")) {
                destination.push_str(&format!(" · {}", crate::store::scrub(path, 100)));
            }
        }
        let card =
            Plain::cmd(if gone { 93 } else { 88 }, "다른 컴퓨터로 보내도 될까요?", rows(&[("받는 곳", &destination), ("보내는 내용", &what)], last)).out();
        return Some((if gone { deleting } else { "다른 컴퓨터로 파일 보내기" }, card));
    }
    let there = from.iter().find(|a| far(a))?;
    let line = rows(&[("가져올 곳", &place(there)), ("가져올 파일", &named(from))], "");
    Some(("다른 컴퓨터에서 파일 가져오기", Plain::cmd(88, "다른 컴퓨터에서 파일을 가져와도 될까요?", line).out()))
}

/// 선택과 선택에 딸린 값을 뺀 나머지.
fn words(p: &Prog) -> Vec<&str> {
    static COPY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-[A-Za-z0-9]*[iPoFcJlSDX]$").unwrap());
    static TALK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-[A-Za-z0-9]*[iPoFcJlSDXbBRs]$").unwrap());
    static SYNC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:-[A-Za-z]*[efBMT]|--(?:rsh|filter|(?:ex|in)clude(?:-from)?|files-from|port|bwlimit|chmod|chown|log-file|password-file|temp-dir|partial-dir|backup-dir|suffix|timeout|(?:max|min)-size|rsync-path|out-format|(?:compare|copy|link)-dest|block-size|info|debug))$").unwrap()
    });
    let valued = match p.name.as_str() {
        "rsync" => &SYNC,
        "sftp" => &TALK,
        _ => &COPY,
    };
    let mut skip = false;
    let mut out = vec![];
    for a in &p.args {
        if std::mem::take(&mut skip) {
            continue;
        }
        if a.starts_with('-') && a.len() > 1 {
            skip = valued.is_match(a);
        } else {
            out.push(a.as_str());
        }
    }
    out
}

/// 속을 다 읽지 못한 명령 글에 적힌 바깥 주소. 어디로 가는지 짐작할 실마리라 둘까지만 적는다.
pub fn written(cmd: &str) -> String {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)https?://([\w-]+(?:\.[\w-]+)+)").unwrap());
    let mut seen: Vec<String> = vec![];
    for c in URL.captures_iter(cmd) {
        let at = c[1].to_lowercase();
        if !web::local(std::slice::from_ref(&at)) && !seen.contains(&at) {
            seen.push(at);
        }
    }
    let more = if seen.len() > 2 { format!(" 외 {}곳", seen.len() - 2) } else { String::new() };
    format!("{}{more}", seen.iter().take(2).cloned().collect::<Vec<_>>().join(", "))
}

/// 밖으로 나간 것은 거두어들이기 어렵다는 한마디
pub const SENT: &str = "보낸 것은 되돌리기 어려워요.";

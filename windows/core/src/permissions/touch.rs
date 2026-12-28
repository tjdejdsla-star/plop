//! 명령이 어느 파일을 만들고 옮기고 고치는지 찾는다. cd 를 따라가며 상대 길을 풀고, 알 수 없으면 unknown.
use super::place::{sink, Ground, Spot};
use super::runs::there;
use super::shell::opts::{self, Act};
use super::shell::progs::{self, params, plain};
use super::shell::{Prog, Scan, JOIN};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Default, Debug)]
pub struct Touch {
    pub paths: Vec<Spot>,
    /// 어디에 쓰는지 알 수 없는 것이 있다
    pub unknown: bool,
    /// 파일 일만 하는 명령인가
    pub pure: bool,
}

/// 프로그램 하나가 쓰는 자리(글 그대로).
#[derive(Default)]
struct Hits {
    raw: Vec<String>,
    unknown: bool,
    impure: bool,
}

static SLASH_FLAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^//?-?[A-Za-z?]{1,8}(:.*)?$").unwrap());

/// 윈도우 프로그램의 인자에서 /y 같은 표시를 뺀다.
fn native(args: &[String]) -> Vec<String> {
    args.iter().filter(|a| !SLASH_FLAG.is_match(a)).cloned().collect()
}

pub fn chmod_simple(args: &[String]) -> bool {
    static OK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([ugoa]*[+-][rwx]+|[0-7]{3})$").unwrap());
    let rest = plain(args);
    rest.len() >= 2 && rest.len() == args.len() && OK.is_match(rest[0]) && !matches!(rest[0], "777" | "666")
}

/// 앞의 것들에서 마지막 자리로 옮기거나 베낀다.
fn onto(rest: Vec<String>, moves: bool, h: &mut Hits) {
    if rest.len() < 2 {
        h.unknown = true;
        return;
    }
    let last = rest.len() - 1;
    h.raw.push(rest[last].clone());
    if moves {
        h.raw.extend(rest[..last].iter().cloned());
    }
}

fn many(v: Option<String>) -> Vec<String> {
    v.into_iter().flat_map(|s| s.split(JOIN).map(str::to_string).collect::<Vec<_>>()).collect()
}

/// PowerShell 의 파일 명령들. 매개변수 이름으로 적은 자리와 차례로 적은 자리를 함께 본다.
fn cmdlet(p: &Prog, h: &mut Hits) {
    let a = params(&p.args);
    let path = ["path", "literalpath", "filepath", "pspath", "lp"];
    let nth = |k: usize| a.pos.get(k).cloned();
    match p.name.as_str() {
        "copy-item" | "move-item" | "rename-item" => {
            let named_path = a.get(&path);
            let from = named_path.clone().or_else(|| nth(0));
            let to = a.get(&["destination", "newname"]).or_else(|| nth(if named_path.is_some() { 0 } else { 1 }));
            h.unknown |= from.is_none() || to.is_none() && p.name != "copy-item";
            if p.name == "rename-item" {
                // 새 이름은 같은 폴더 안의 이름이다
                let dir = from.as_deref().map_or("", |f| f.rsplit_once(['/', '\\']).map_or("", |(d, _)| d));
                let new = to.unwrap_or_default();
                h.raw.push(if dir.is_empty() || new.contains(['/', '\\']) { new } else { format!("{dir}/{new}") });
            } else {
                h.raw.extend(many(to.or(Some(".".into()))));
            }
            if p.name != "copy-item" {
                h.raw.extend(many(from));
            }
        }
        "new-item" => {
            // -Name 은 값을 받는다(다른 명령에서는 표시라 params 가 값을 떼지 않는다)
            let named = p.args.iter().position(|x| x.eq_ignore_ascii_case("-name")).and_then(|k| p.args.get(k + 1)).cloned();
            let mut pos = a.pos.clone();
            pos.retain(|x| Some(x) != named.as_ref());
            let dirs = many(a.get(&path).or_else(|| pos.first().cloned()));
            match named {
                Some(n) if dirs.is_empty() => h.raw.push(n),
                Some(n) => h.raw.extend(dirs.iter().map(|d| format!("{d}/{n}"))),
                None => h.raw.extend(dirs),
            }
            let link = a.get(&["itemtype", "type"]).is_some_and(|t| ["symboliclink", "junction", "hardlink"].contains(&t.to_lowercase().as_str()));
            if link {
                h.raw.extend(many(a.get(&["value", "target"]))); // 링크로 이으면 저쪽을 고치는 길이 된다
                h.unknown |= a.get(&["value", "target"]).is_none();
            }
            h.unknown |= h.raw.is_empty();
        }
        "expand-archive" | "compress-archive" => {
            h.raw.extend(many(a.get(&["destinationpath"]).or_else(|| nth(1)).or(Some(".".into()))));
        }
        // set-content, add-content, out-file, clear-content, export-*, tee-object …
        _ => {
            let to = many(a.get(&path).or_else(|| nth(0)));
            h.unknown |= to.is_empty();
            h.raw.extend(to);
        }
    }
}

/// 내려받아 파일로 적는 것.
fn fetched(p: &Prog, h: &mut Hits) {
    static BIG_O: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-[a-zA-Z]*O[a-zA-Z]*$").unwrap());
    let after = |k: usize| p.args.get(k + 1).cloned();
    h.raw.extend(opts::writes(p));
    // 받은 것을 어디에 적을지 글 속에 적는 것
    h.unknown |= opts::given(&p.name, &p.args).0.iter().any(|o| o.act == Act::Look && o.name == "write-out" && o.value.contains("%output{"));
    match p.name.as_str() {
        "wget" => {
            let out =
                p.args.iter().enumerate().find(|(_, a)| matches!(a.as_str(), "-O" | "--output-document" | "-OutFile" | "-outfile")).and_then(|(k, _)| after(k));
            let dir = p.args.iter().enumerate().find(|(_, a)| matches!(a.as_str(), "-P" | "--directory-prefix")).and_then(|(k, _)| after(k));
            h.raw.push(out.or(dir).unwrap_or(".".into()));
            h.raw.retain(|x| x != "-");
        }
        "invoke-webrequest" | "invoke-restmethod" => h.raw.extend(many(params(&p.args).get(&["outfile"]))),
        "start-bitstransfer" => {
            let a = params(&p.args);
            h.raw.extend(many(a.get(&["destination"]).or_else(|| a.pos.get(1).cloned()).or(Some(".".into()))));
        }
        _ => {
            for (k, a) in p.args.iter().enumerate() {
                match a.as_str() {
                    "-o" | "--output" | "--output-dir" | "-D" | "--dump-header" | "-c" | "--cookie-jar" | "--trace" | "--trace-ascii" => h.raw.extend(after(k)),
                    _ if a.to_lowercase().starts_with("-outf") => h.raw.extend(after(k)),
                    "-O" | "--remote-name" | "-J" | "--remote-name-all" => h.raw.push(".".into()),
                    _ if a.starts_with("--output=") => h.raw.push(a["--output=".len()..].into()),
                    _ if a.starts_with("-o") && !a.starts_with("--") && a.len() > 2 => h.raw.push(a[2..].into()),
                    _ if BIG_O.is_match(a) => h.raw.push(".".into()),
                    _ => {}
                }
            }
            h.raw.retain(|x| x != "-");
        }
    }
}

fn one(p: &Prog) -> Hits {
    let mut h = Hits::default();
    let rest: Vec<String> = plain(&p.args).into_iter().map(str::to_string).collect();
    match p.name.as_str() {
        "mkdir" | "md" | "touch" | "tee" => h.raw.extend(params_or(p, native(&rest))),
        "chmod" if chmod_simple(&p.args) => h.raw.extend(rest.into_iter().skip(1)),
        "cp" | "install" | "ditto" => {
            let to = p.args.iter().position(|a| a == "-t" || a == "--target-directory").and_then(|k| p.args.get(k + 1));
            match to {
                Some(t) => h.raw.push(t.clone()),
                None => onto(rest, false, &mut h),
            }
        }
        "mv" => {
            let to = p.args.iter().position(|a| a == "-t" || a == "--target-directory");
            if to.is_some() {
                h.raw.extend(rest);
            } else {
                onto(rest, true, &mut h);
            }
        }
        "ln" => h.raw.extend(rest), // 이은 저쪽도 고칠 수 있게 된다
        "mklink" => h.raw.extend(native(&rest)),
        "copy" | "xcopy" => {
            let mut rest = native(&rest);
            if rest.len() == 1 {
                rest.push(".".into());
            }
            onto(rest, false, &mut h)
        }
        "robocopy" => h.raw.extend(native(&rest).into_iter().skip(1).take(1)),
        "move" => onto(native(&rest), true, &mut h),
        "ren" | "rename" => {
            let r = native(&rest);
            let dir = r.first().and_then(|f| f.rsplit_once(['/', '\\'])).map_or(String::new(), |(d, _)| format!("{d}/"));
            h.unknown |= r.len() < 2;
            h.raw.extend(r.first().cloned());
            h.raw.extend(r.get(1).map(|n| format!("{dir}{n}")));
        }
        "attrib" => h.raw.extend(native(&rest).into_iter().filter(|a| !a.starts_with('+'))),
        "sed" | "perl"
            if p.args.iter().any(|a| a.starts_with("-i") || a.starts_with("--in-place") || a == "-pi" || a.starts_with("-pi"))
                && !p.args.iter().any(|a| a.contains("system")) =>
        {
            let scripted = p.args.iter().any(|a| a == "-e" || a == "-f" || a.starts_with("--expression"));
            h.impure = p.name == "perl";
            h.raw.extend(rest.into_iter().filter(|a| !a.is_empty()).skip(if scripted { 0 } else { 1 }));
        }
        "curl" | "wget" | "invoke-webrequest" | "invoke-restmethod" | "start-bitstransfer" => fetched(p, &mut h),
        "[file]" => h.unknown = true,
        "stop-transcript" => {}
        n if progs::has(progs::FILERS, n) && n != "chmod" => cmdlet(p, &mut h),
        _ if progs::reads(p) => {}
        _ => {
            h.raw.extend(opts::writes(p));
            h.impure = true;
        }
    }
    h
}

/// mkdir -Path x 처럼 PowerShell 식으로 적은 것도 받는다.
fn params_or(p: &Prog, rest: Vec<String>) -> Vec<String> {
    let a = params(&p.args);
    match a.get(&["path", "filepath", "literalpath"]) {
        Some(v) if !v.is_empty() => many(Some(v)),
        _ => rest.into_iter().flat_map(|r| r.split(JOIN).map(str::to_string).collect::<Vec<_>>()).collect(),
    }
}

pub fn is_cd(p: &Prog) -> bool {
    matches!(p.name.as_str(), "cd" | "chdir" | "pushd" | "popd" | "set-location" | "push-location" | "pop-location")
}

/// 지금 폴더를 따라간다. 갈라져 돌거나 바깥으로 나간 적이 있으면, 지나온 모든 폴더에서 풀어 본다
/// (cd 가 실패하면 앞 폴더에 그대로 남아 엉뚱한 곳에 쓴다).
pub struct Walk<'a> {
    g: &'a Ground,
    seen: Vec<Option<Spot>>,
    /// 자리를 알 수 없는 cd 가 갔을 만한 폴더. 스크립트를 찾아 읽을 때만 쓴다
    maybe: Vec<Spot>,
    split: bool,
    shifty: bool,
}

impl<'a> Walk<'a> {
    pub fn new(g: &'a Ground, res: &Scan, cwd: &Spot) -> Self {
        let split = res.forked || res.progs.iter().any(|p| p.deep && is_cd(p));
        Walk { g, seen: vec![Some(cwd.clone())], maybe: vec![], split, shifty: res.shifty }
    }

    pub fn go(&mut self, p: &Prog) {
        if !is_cd(p) {
            return;
        }
        let a = params(&p.args);
        let to = a.get(&["path", "literalpath"]).or_else(|| native(&plain(&p.args).into_iter().map(str::to_string).collect::<Vec<_>>()).first().cloned());
        let now = match &to {
            Some(t) if t != "-" && !p.name.starts_with("pop") => self.spots(t, false).and_then(|mut v| v.pop()),
            None if matches!(p.name.as_str(), "cd") => Some(self.g.home.clone()),
            _ => None,
        };
        // cd "$(git rev-parse --show-toplevel)/sub" && bash a.sh: 어디인지 몰라도 그럴 만한 폴더의 a.sh 는 본다
        if let (None, Some(t)) = (&now, to) {
            let near = self.close(&t, Path::is_dir);
            self.maybe.extend(near);
        }
        self.seen.push(now);
    }

    pub fn here(&self) -> Option<&Spot> {
        self.seen.last().and_then(Option::as_ref)
    }

    /// 처음 자리와 cd 로 지나온 폴더들. 갔을 만한 곳도 든다: 읽어 볼 곳을 고를 때만 쓸 것.
    pub fn been(&self) -> impl Iterator<Item = &Spot> {
        self.seen.iter().flatten().chain(&self.maybe)
    }

    /// 자리를 믿을 수 없을 때 속이라도 볼 자리들: 적힌 그대로, 그리고 모르는 앞을 뗀 나머지를 지나온 폴더와 집에서.
    pub fn near(&self, raw: &str) -> Vec<Spot> {
        self.close(raw, there)
    }

    fn close(&self, raw: &str, there: fn(&Path) -> bool) -> Vec<Spot> {
        static LEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^.*(?:\$\{[^}]*\}|\$\w+|~[+-]|\))/+").unwrap());
        let tail = if LEAD.is_match(raw) { LEAD.replace(raw, "") } else { raw.rsplit('/').next().unwrap_or(raw).into() };
        let dirs = self.been().chain([&self.g.home]);
        let named = dirs.filter(|_| !tail.is_empty()).filter_map(|d| self.g.spot(Some(d), &tail)).filter(|s| there(Path::new(&s.show)));
        self.g.spot(self.here(), raw).into_iter().chain(named).collect()
    }

    /// 글로 적힌 길이 가리킬 수 있는 자리들. 하나라도 모르면 None.
    pub fn spots(&self, raw: &str, deep: bool) -> Option<Vec<Spot>> {
        if raw.contains(['*', '?']) && raw.contains("..") || super::shell::braces(raw) || self.shifty && raw.contains(['~', '$', '%']) {
            return None;
        }
        // bash 는 ~+ 와 ~- 를 지금 폴더와 앞 폴더로 펼친다. 윈도우에서는 그런 이름의 폴더로 보일 수 있다
        if raw.strip_prefix("~+").or(raw.strip_prefix("~-")).is_some_and(|t| t.is_empty() || t.starts_with(['/', '\\'])) {
            return None;
        }
        let fixed = raw.starts_with(['/', '~', '\\']) || raw.get(1..3).is_some_and(|t| t == ":\\" || t == ":/");
        let out_there = self.seen.iter().flatten().any(|c| !self.g.in_work(c)) || self.seen.iter().any(Option::is_none);
        if fixed || !(self.split || deep || out_there) {
            return self.g.spot(self.here(), raw).map(|s| vec![s]);
        }
        self.seen.iter().map(|c| self.g.spot(c.as_ref(), raw)).collect()
    }
}

pub fn touches(g: &Ground, res: &Scan, cwd: &Spot) -> Touch {
    let mut out = Touch { pure: true, ..Touch::default() };
    let mut walk = Walk::new(g, res, cwd);
    let put = |walk: &Walk, raw: &str, deep: bool, out: &mut Touch| {
        if sink(raw) {
            return;
        }
        match walk.spots(raw, deep) {
            Some(v) => out.paths.extend(v),
            None => out.unknown = true,
        }
    };
    for (k, p) in res.progs.iter().enumerate() {
        res.writes.iter().filter(|w| w.at == k).for_each(|w| put(&walk, &w.path, w.deep, &mut out));
        walk.go(p);
        let h = one(p);
        out.unknown |= h.unknown;
        out.pure &= !h.impure;
        h.raw.iter().for_each(|r| put(&walk, r, p.deep, &mut out));
    }
    let n = res.progs.len();
    res.writes.iter().filter(|w| w.at >= n).for_each(|w| put(&walk, &w.path, w.deep, &mut out));
    out
}

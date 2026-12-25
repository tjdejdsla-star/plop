//! 명령이 돌리는 글 가운데 runs 가 보지 않는 것을 찾는다: 다른 프로그램이 열어 돌리는 파일(open a.command, swift a.swift, find -exec sh),
//! 이 명령이 방금 바꿔 놓은 파일(cp a.sh b.sh; sh b.sh), 다른 명령이 내놓은 글(sh -c "$(cat a.sh)", printf … | osascript).
use super::super::chrome::name::{has, rx};
use super::super::glob::{fits, glob, wild};
use super::super::place::{Ground, Spot};
use super::super::runs::{self, there, Aim};
use super::super::shell::progs::{git_args, plain, reads, Names, CODERS, HOSTS, SHELLS, WEB, WRAPPERS};
use super::super::shell::{Prog, Scan};
use super::super::touch::is_cd;
use crate::util::ext;
use std::path::PathBuf;

/// 한 명령에서 속을 볼 파일 수
const MANY: usize = 40;
/// 옮기거나 베끼는 것
const MOVERS: Names = Names(&["cp mv ln install ditto rsync gcp gmv dd copy move copy-item move-item"]);
/// 무엇을 내놓을지 글로 알 수 없는 것: 내려받기, 풀기, 붙여넣기, 코드
const DARK: Names = Names(&["base64 openssl xxd uudecode gunzip gzip zcat gzcat bzcat xzcat unzip tar bsdtar 7z scp sftp ssh pbpaste aria2c rev tr"]);
/// 글로 적은 코드를 받아 돌리는 것
const BUILDS: Names = Names(&["swift swiftc clang gcc cc go rustc"]);
const SCRIPTS: &[&str] = &["sh", "bash", "zsh", "command", "tool", "applescript", "py", "rb", "pl", "js"];
/// 무엇을 돌리는지 짐작할 때 보지 않는 글과 자료
const PAPERS: &[&str] = &["md", "log", "json", "jsonl", "txt", "html", "css", "csv", "patch", "diff", "plist", "yml", "yaml", "toml", "lock", "xml", "svg"];
/// 스크립트를 받아도 돌리지는 않는 것
const TENDS: Names = Names(&["shellcheck shfmt code cursor subl vim nvim vi nano emacs mate xed zip gh prettier xattr codesign chmod touch"]);
const SOURCES: &[&str] = &["swift", "m", "mm", "c", "cc", "cpp", "go", "rs"];

rx! {
    // 읽어 내지 못한 글이 다른 데서 온 글을 돌리거나, 이름을 펼쳐서 부르는가
    TURNS = r#"\beval\b|\bosascript\b|(?<![\w./-])(?:/[\w./-]*/)?(?:ba|z|da|k)?sh\b|(?:^|[;&|({\n]\s*)(?:source|\.)\s|\{\}|(?:^|[;&|({\n]\s*)[^\s;&|(){}=]*(?:[*?$`{]|\[(?!\s|\[))|\b(?:python3?|node|perl|ruby)\s+-\w*[ce]\s+["']?[$`]"#;
    // 껍질과 언어 프로그램이 켜지면서 읽는 파일과, 다른 프로그램이 불러 쓰는 것
    FIRST = r#"(?<![\w$])(?:BASH_ENV|ENV|ZDOTDIR|PYTHONSTARTUP|NODE_OPTIONS|PERL5OPT|RUBYOPT|(?:GIT_|MAN)?PAGER|(?:GIT_)?EDITOR|VISUAL|BROWSER|LESSOPEN|GIT_\w*(?:SSH|ASKPASS|DIFF)\w*)=["']?([^;&|"'\n]+)"#;
    // 내려받은 글을 그대로 돌리는 것: sh -c "$(curl …)", eval "$X", source <(curl …)
    PULLS = r#"(?:^|[^\w-])(?:(?:ba|z|da|k)?sh\s+(?:-\w+\s+)*-\w*c|eval|source|\.|(?:ba|z|da|k)?sh)\s+["']?(?:<\(|\$\(|`)\s*(?:curl|wget)\b"#;
    LATER = r#"=["']?(?:\$\(|`)\s*(?:curl|wget)\b[\s\S]*(?:^|[^\w-])(?:(?:ba|z|da|k)?sh\s+(?:-\w+\s+)*-\w*c|eval)\s+["']?\$\{?\w+\}?["']?\s*(?:$|[;&|\n])"#;
    WHOLE = r"^\s*(?:\$\{?\w+\}?|\$\(\))\s*$";
}

/// 속을 볼 파일들과, 끝내 볼 수 없는 것이 돌아가는가.
#[derive(Default)]
pub struct Feed {
    pub files: Vec<PathBuf>,
    pub dark: bool,
}

pub fn runner(p: &Prog) -> bool {
    [CODERS, SHELLS, HOSTS].iter().any(|l| l.has(&p.name))
}

/// 글로 적은 코드를 지어 돌리는가: swift a.swift, xcrun swift -
fn builds(p: &Prog) -> bool {
    BUILDS.has(&p.name) || p.name == "xcrun" && p.args.iter().take(4).any(|a| BUILDS.has(a))
}

/// 이 명령이 돌리는 것들.
pub fn feed(g: &Ground, res: &Scan, cwd: &Spot, text: &str) -> Feed {
    let at = At::new(g, res, cwd);
    let mut out = Feed::default();
    for p in &res.progs {
        out.files.extend(at.opens(p));
        if builds(p) && res.input {
            out.files.extend(res.words.iter().flat_map(|w| at.files(w)));
        }
    }
    for c in FIRST.captures_iter(text).filter_map(Result::ok) {
        out.files.extend(c.get(1).into_iter().flat_map(|m| m.as_str().split_whitespace()).flat_map(|w| at.files(w)));
    }
    let blind = |p: &Prog| runner(p) && (matches!(runs::aim(p), Aim::Fed) || p.args.iter().any(|a| a.contains("{}")));
    for p in res.progs.iter().filter(|p| p.name == "find" && res.progs.iter().any(blind)) {
        out.files.extend(at.found(&p.args));
    }
    for (k, p) in res.progs.iter().enumerate().filter(|(_, p)| runner(p) && matches!(runs::aim(p), Aim::Fed)) {
        out.dark |= !p.args.iter().any(|a| a == "-n") && before(res, k).into_iter().any(|j| dark(&res.progs[j]));
    }
    for (k, _) in res.progs.iter().enumerate().filter(|(_, p)| builds(p)) {
        for from in before(res, k).into_iter().map(|j| &res.progs[j]) {
            out.dark |= dark(from);
            out.files.extend(from.args.iter().flat_map(|a| at.files(a)));
        }
    }
    // 본디 깔려 있는 프로그램(/usr/bin/log)은 이 명령이 바꾸지 못한다
    let own = |p: &&PathBuf| !["/usr/bin", "/bin", "/usr/sbin", "/sbin"].iter().any(|d| p.starts_with(d));
    let names: Vec<String> = runs::aims(g, res, cwd).iter().filter(own).map(|p| name(&p.to_string_lossy())).collect();
    let (from, dark) = swapped(res, &names);
    out.dark |= dark;
    out.files.extend(from.iter().flat_map(|w| at.files(w)));
    // 무엇을 돌리는지 이름으로 적지 않았으면(sh $F, xargs -I% sh %) 이 명령의 다른 낱말이 그것일 수 있다
    let marks = |f: &str| res.progs.iter().any(|p| p.name == "xargs" && p.args.iter().any(|a| a == f || a.strip_prefix("-I") == Some(f)));
    let turns =
        |p: &Prog| runner(p) && matches!(runs::aim(p), Aim::File(f, _) if (f.contains(['$', '`', '{', '*', '?']) || marks(f)) && at.files(f).is_empty());
    out.dark |= res.code.iter().any(|c| c.trim() == "$()") && res.progs.iter().any(|p| WEB.has(&p.name)); // python3 -c "$(curl …)"
    let veiled = res.progs.iter().any(turns);
    if veiled || res.code.iter().any(|c| c.contains("$()") || has(&WHOLE, c)) {
        let from = out.files.len();
        out.files.extend(res.words.iter().filter(|w| !res.writes.iter().any(|x| x.path == **w)).flat_map(|w| at.scripts(w)));
        // 짐작 가는 파일도 없는데 화면을 만지는 말이 보인다: sh $(grep -rl 'agent-desktop click' .)
        out.dark |= veiled && out.files.len() == from && super::code::mentions(text);
    }
    out.files.sort();
    out.files.dedup();
    out.files.truncate(MANY);
    out
}

/// 방금 내려받아 무엇이 들었는지 볼 수 없는 글을 그대로 돌리는가.
pub fn pulls(text: &str) -> bool {
    has(&PULLS, text) || has(&LATER, text)
}

/// 읽어 내지 못한 명령이 돌릴지도 모르는 파일들.
pub fn guess(g: &Ground, cwd: &Spot, text: &str) -> Vec<PathBuf> {
    if !has(&TURNS, text) {
        return vec![];
    }
    let at = At { g, dirs: vec![cwd.clone()] };
    let words: Vec<String> = text.split_whitespace().map(|w| w.trim_matches(['"', '\'']).to_string()).collect();
    let find = words.iter().position(|w| w == "find").map_or(vec![], |k| at.found(&words[k + 1..]));
    find.into_iter().chain(words.iter().flat_map(|w| at.scripts(w))).take(MANY).collect()
}

/// 이 프로그램에 | 로 글을 주는 것들의 번호. 묶음( )에서 나왔으면 앞의 것 모두다.
pub fn before(res: &Scan, k: usize) -> Vec<usize> {
    let mut k = k.min(res.progs.len());
    let mut out = vec![];
    loop {
        while k > 0 && !res.pipes.contains_key(&k) && WRAPPERS.has(&res.progs[k - 1].name) {
            k -= 1; // … | nice sh
        }
        match res.pipes.get(&k) {
            Some(true) => out.extend(0..k),
            Some(false) if k > 0 => {
                k -= 1;
                out.push(k);
                continue;
            }
            _ => {}
        }
        return out;
    }
}

/// echo 와 printf 가 내놓는 글. \153 이나 %s 로 쪼갠 것도 맞춘다.
pub fn echoed(p: &Prog) -> Option<String> {
    let mut args = p.args.iter().map(String::as_str).peekable();
    match p.name.as_str() {
        "echo" => {
            let raw = args.collect::<Vec<_>>().join(" ");
            let read = signs(&raw);
            Some(if read == raw { raw } else { format!("{raw}\n{read}") })
        }
        "printf" => {
            args.next_if_eq(&"--");
            let shape = signs(args.next()?);
            let vals: Vec<String> = args.map(signs).collect();
            let (mut out, mut at) = (String::new(), 0);
            loop {
                let from = at;
                fill(&shape, &vals, &mut at, &mut out);
                if at >= vals.len() || at == from {
                    return Some(out);
                }
            }
        }
        _ => None,
    }
}

/// printf 의 틀 한 번: %s 자리에 받은 말을 차례로 넣는다.
fn fill(shape: &str, vals: &[String], at: &mut usize, out: &mut String) {
    let mut it = shape.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        while it.next_if(|c| c.is_ascii_digit() || "-+ #.*".contains(*c)).is_some() {}
        match it.next() {
            Some('%') | None => out.push('%'),
            Some(_) => {
                out.push_str(vals.get(*at).map_or("", String::as_str));
                *at += 1;
            }
        }
    }
}

/// \n, \153, \x6b, \u006b 를 글자로 바꾼 것.
fn signs(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] != '\\' || i + 1 == c.len() {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let (from, most, base) = match c[i + 1] {
            'x' => (i + 2, 2, 16),
            'u' => (i + 2, 4, 16),
            'U' => (i + 2, 8, 16),
            '0' => (i + 2, 3, 8),
            '1'..='7' => (i + 1, 3, 8),
            _ => (0, 0, 0),
        };
        let digits: String = c.iter().skip(from).take(most).take_while(|d| d.is_digit(base.max(2))).collect();
        if let Some(ch) = u32::from_str_radix(&digits, base.max(2)).ok().and_then(char::from_u32) {
            out.push(ch);
            i = from + digits.len();
            continue;
        }
        match c[i + 1] {
            'n' | 'r' => out.push('\n'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            other => out.extend(['\\', other]),
        }
        i += 2;
    }
    out
}

/// a{b,c} → ab, ac
fn unfold(word: &str) -> Vec<String> {
    let cut = |w: &str| {
        let shut = w.find('}')?;
        let open = w[..shut].rfind('{').filter(|a| w[*a..shut].contains(','))?;
        Some(w[open + 1..shut].split(',').map(|x| format!("{}{x}{}", &w[..open], &w[shut + 1..])).collect::<Vec<_>>())
    };
    let mut out = vec![word.to_string()];
    while let Some(more) = out.iter().position(|w| cut(w).is_some()).filter(|_| out.len() < MANY).map(|k| cut(&out.remove(k)).unwrap_or_default()) {
        out.extend(more);
    }
    out
}

fn name(path: &str) -> String {
    path.trim_end_matches('/').rsplit(['/', '=']).next().unwrap_or("").to_string()
}

/// 내놓는 글을 알 수 없는 것인가. 코드(python -c)는 그 글이 명령에 적혀 있어 따로 읽는다.
fn dark(p: &Prog) -> bool {
    WEB.has(&p.name) || DARK.has(&p.name) || p.name == "git" && !git_does(p, &["commit", "add", "status", "diff"])
}

fn git_does(p: &Prog, subs: &[&str]) -> bool {
    git_args(&p.args).first().is_some_and(|s| subs.contains(&s.as_str()))
}

/// 돌릴 파일을 이 명령이 방금 바꾸는가. (그 속이 될 수 있는 낱말들, 무엇을 적었는지 알 수 없는가)
fn swapped(res: &Scan, names: &[String]) -> (Vec<String>, bool) {
    let hit = |w: &str| {
        let w = name(w);
        !w.is_empty() && names.iter().any(|n| fits(n, &w) || fits(&w, n))
    };
    let (mut from, mut lost) = (vec![], false);
    let mut reads = |ks: Vec<usize>| {
        from.extend(ks.iter().flat_map(|k| res.progs[*k].args.clone()));
        ks.into_iter().any(|k| dark(&res.progs[k]))
    };
    for p in res.progs.iter().filter(|p| p.args.iter().any(|a| hit(a))) {
        let far = || p.args.iter().any(|a| a.contains(':') && !a.contains(":\\"));
        let pulls = || p.name == "git" && git_does(p, &["checkout", "restore", "switch", "apply", "archive", "mv"]);
        lost |= WEB.has(&p.name) || DARK.has(&p.name) || pulls() || p.name == "rsync" && far();
    }
    for k in (0..res.progs.len()).filter(|k| res.progs[*k].name == "tee" && res.progs[*k].args.iter().any(|a| hit(a))) {
        lost |= reads(before(res, k));
    }
    for w in res.writes.iter().filter(|w| hit(&w.path)) {
        let pile = res.piles.contains(&w.at);
        let mut whole = if pile { (0..w.at).collect() } else { before(res, w.at) };
        whole.extend((!pile && w.at < res.progs.len()).then_some(w.at));
        lost |= reads(whole);
    }
    reads(res.progs.iter().enumerate().filter(|(_, p)| MOVERS.has(&p.name) && p.args.iter().any(|a| hit(a))).map(|(k, _)| k).collect());
    (from, lost)
}

/// 이 명령이 지나는 폴더들.
struct At<'a> {
    g: &'a Ground,
    dirs: Vec<Spot>,
}

impl<'a> At<'a> {
    fn new(g: &'a Ground, res: &Scan, cwd: &Spot) -> At<'a> {
        let mut dirs = vec![cwd.clone()];
        for p in res.progs.iter().filter(|p| is_cd(p)) {
            let next: Vec<Spot> =
                plain(&p.args).first().into_iter().flat_map(|to| dirs.iter().filter_map(|d| g.spot(Some(d), to)).collect::<Vec<_>>()).collect();
            dirs.extend(next.into_iter().take(MANY));
        }
        dirs.dedup();
        At { g, dirs }
    }

    fn paths(&self, raw: &str) -> Vec<PathBuf> {
        self.dirs.iter().filter_map(|d| self.g.spot(Some(d), raw)).map(|s| PathBuf::from(s.show)).collect()
    }

    /// 이 낱말이 가리키는, 속을 볼 수 있는 파일들. 변수나 따옴표가 섞인 낱말은 조각마다 본다.
    fn files(&self, word: &str) -> Vec<PathBuf> {
        if word.is_empty() || word.len() > 400 || word.contains('\n') {
            return vec![];
        }
        let open = |p: PathBuf| if wild(&p.to_string_lossy()) { glob(&p, MANY) } else { vec![p] };
        let mut names = unfold(word);
        let pieces = word.split(|c: char| "\"'`$(){}<>|;&=:,".contains(c)).map(|w| w.trim_start_matches('-')).filter(|w| w.len() > 1);
        names.extend(pieces.map(str::to_string));
        names.dedup();
        names.iter().flat_map(|w| self.paths(w)).flat_map(open).filter(|p| there(p)).take(MANY).collect()
    }

    /// files 가운데 돌릴 법한 것들.
    fn scripts(&self, word: &str) -> Vec<PathBuf> {
        self.files(word).into_iter().filter(|p| !PAPERS.contains(&&*ext(p))).collect()
    }

    /// 이 프로그램이 열어 돌리거나 지어 돌리는 파일들.
    fn opens(&self, p: &Prog) -> Vec<PathBuf> {
        let all = plain(&p.args).into_iter();
        let of = |kinds: &'static [&str]| move |a: &&str| kinds.contains(&&*ext(a));
        // rg --pre=./a.sh, git -c core.pager=./a.sh
        let set = p.args.iter().filter(|a| a.starts_with("--") || p.name == "git").filter_map(|a| Some(a.split_once('=')?.1)).filter(of(SCRIPTS));
        let mut out: Vec<PathBuf> = set.flat_map(|a| self.files(a)).collect();
        out.extend::<Vec<PathBuf>>(match p.name.as_str() {
            _ if builds(p) => all.filter(of(SOURCES)).flat_map(|a| self.files(a)).collect(),
            // sh ${X:-a.sh}, node -r ./a.js b.js
            _ if runner(p) => {
                let named = match runs::aim(p) {
                    Aim::File(f, _) if f.contains(['$', '{']) => self.files(f),
                    _ => vec![],
                };
                let loads = p.args.windows(2).filter(|w| matches!(w[0].as_str(), "-r" | "--require" | "--import" | "--loader")).flat_map(|w| self.files(&w[1]));
                let each = p.args.iter().skip_while(|a| !a.starts_with(":::")).skip(1); // parallel sh ::: a.sh b.sh
                named.into_iter().chain(loads).chain(each.flat_map(|a| self.files(a))).collect()
            }
            n if MOVERS.has(n) || TENDS.has(n) || n == "git" || reads(p) => vec![],
            _ => all.filter(of(SCRIPTS)).flat_map(|a| self.files(a)).collect(),
        });
        out
    }

    /// find 가 찾는 파일들.
    fn found(&self, args: &[String]) -> Vec<PathBuf> {
        let mut dirs: Vec<&str> = args.iter().map(String::as_str).take_while(|a| !a.starts_with(['-', '(', '!'])).collect();
        if dirs.is_empty() {
            dirs.push(".");
        }
        let kinds = |w: &&[String]| matches!(w[0].as_str(), "-name" | "-iname" | "-path" | "-ipath" | "-wholename");
        let mut names: Vec<&str> = args.windows(2).filter(kinds).map(|w| w[1].rsplit('/').next().unwrap_or(&w[1])).collect();
        if names.is_empty() {
            names.push("*");
        }
        let all = dirs.iter().flat_map(|d| self.paths(d)).flat_map(|d| names.iter().map(move |n| d.join("**").join(n)));
        all.flat_map(|p| glob(&p, MANY * MANY)).filter(|p| there(p)).take(MANY).collect()
    }
}

//! 명령이 돌리는 스크립트 파일을 찾아 그 글을 꺼낸다.
use super::glob;
use super::place::{Ground, Spot};
use super::shell::{progs, Prog, Scan, Shell};
use super::touch::Walk;
use crate::toolkit;
use crate::util::ext;
use regex::Regex;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const BIG: u64 = 512 * 1024;
/// 한 명령에서 속을 볼 파일 수. 이름을 별표로 적은 것까지 풀 때는 더 본다
const MOST: usize = 8;
const MANY: usize = 40;
/// 끝 이름을 빼고 적은 것에 붙여 볼 것들
const ENDS: [&str; 7] = ["", ".js", ".cjs", ".mjs", ".ts", ".rb", "/index.js"];

/// 명령이 돌리는 스크립트 하나와 그 글.
pub struct Script {
    pub path: PathBuf,
    /// 그 파일에 준 인자들
    pub args: Vec<String>,
    /// 그때 있던 폴더(모르면 None)
    pub here: Option<Spot>,
    /// 그 글. 제 자리를 찾는 말은 자리로 바꿔 두었다
    pub body: String,
    /// 디스크에 있던 것이 아니라 이 명령이 방금 적은 글인가
    pub laid: bool,
}

struct Run {
    path: PathBuf,
    args: Vec<String>,
    here: Option<Spot>,
}

/// 명령이 실행하는 파일들: python a.py · bash b.sh · ./c.sh · build.bat · & .\d.ps1. plop 이 빌려준 도구는 속을 알아 뺀다.
pub fn files(g: &Ground, res: &Scan, cwd: &Spot) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for r in runs(g, res, cwd) {
        if there(&r.path) && !out.contains(&r.path) {
            out.push(r.path);
        }
    }
    out.truncate(MOST);
    out
}

/// 속을 볼 수 있는 파일이 있는가. 네트워크 자리는 건드리지 않는다.
pub fn there(path: &Path) -> bool {
    !path.to_string_lossy().starts_with("//") && std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= BIG)
}

/// 하루 안에 적히거나 옮겨 온 파일인가. 허용도 하루 동안만 기억한다.
pub fn recent(path: &Path, now: f64) -> bool {
    crate::os::changed(path).is_none_or(|at| now - at < 86400.0)
}

/// 돌리려는 파일들. 아직 없는 것도 든다.
fn runs(g: &Ground, res: &Scan, cwd: &Spot) -> Vec<Run> {
    let mut walk = Walk::new(g, res, cwd);
    let mut out = vec![];
    for p in &res.progs {
        walk.go(p);
        let first: Vec<String> = loads(p).iter().flat_map(|f| ENDS.map(|end| format!("{f}{end}"))).collect();
        let mut cands: Vec<(&str, &[String])> = first.iter().map(|f| (f.as_str(), &[][..])).collect();
        let low = p.head.to_lowercase();
        if p.head.contains(['/', '\\']) || [".ps1", ".bat", ".cmd", ".sh", ".py", ".js", ".vbs"].iter().any(|e| low.ends_with(e)) {
            cands.push((&p.head, &p.args));
        }
        if progs::has(progs::CODERS, &p.name) || progs::has(progs::SHELLS, &p.name) || progs::has(progs::HOSTS, &p.name) {
            match aim(p) {
                Aim::File(f, args) => cands.push((f, args)),
                // cat b.sh | bash · bash < b.sh: 흘려 넣는 파일
                Aim::Fed if !res.fed => cands.extend(res.words.iter().map(|w| (w.as_str(), &[][..]))),
                _ => {}
            }
        }
        for (c, args) in cands.into_iter().filter(|(c, _)| c.len() < 400) {
            let c = &unaddressed(c);
            // D=$PWD; bash $D/a.sh, HOME=/x bash ~/a.sh: 자리를 믿지는 않아도 같은 이름의 속은 본다
            let sure = walk.spots(c, p.deep);
            let lost = (sure.is_none() || res.shifty) && !sure.iter().flatten().any(|s| there(Path::new(&s.show)));
            let near = lost.then(|| walk.near(c)).into_iter().flatten();
            for s in sure.into_iter().flatten().chain(near) {
                let path = PathBuf::from(s.show);
                if !toolkit::ours(&path) {
                    out.push(Run { path, args: args.to_vec(), here: walk.here().cloned() });
                }
            }
        }
    }
    out
}

/// 명령이 돌리는 스크립트들의 글: 디스크에 있는 것, 이 명령이 방금 적은 것, PATH 앞에 넣은 폴더의 것, 코드가 불러 돌리는 것.
pub fn opened(g: &Ground, res: &Scan, cwd: &Spot, text: &str) -> Vec<Script> {
    let laid = laid(text);
    let mut todo: VecDeque<Run> = runs(g, res, cwd).into();
    todo.extend(fronted(g, res, cwd, text));
    let coders = res.progs.iter().any(|p| progs::has(progs::CODERS, &p.name));
    if coders {
        res.code.iter().map(String::as_str).chain(res.fed.then_some(text)).for_each(|code| todo.extend(called(g, cwd, code)));
    }
    let mut out: Vec<Script> = vec![];
    while let Some(run) = todo.pop_front().filter(|_| out.len() < MANY) {
        if glob::wild(&run.path.to_string_lossy()) {
            let all = glob::glob(&run.path, MANY).into_iter().map(|path| Run { path, args: run.args.clone(), here: run.here.clone() });
            all.rev().for_each(|r| todo.push_front(r));
            continue;
        }
        if out.iter().any(|s| s.path == run.path && s.args == run.args) {
            continue;
        }
        // 같은 명령이 방금 적은 파일이면 디스크에 있는 옛 글이 아니라 그 글을 본다
        let mut bodies: Vec<(String, bool)> = laid.iter().filter(|(p, _)| p.file_name() == run.path.file_name()).map(|(_, b)| (b.clone(), true)).collect();
        if bodies.is_empty() && there(&run.path) {
            bodies.extend(body_of(&run.path).map(|b| (b, false)));
        }
        for (body, laid) in bodies {
            if shell_of(&run.path, &body).is_none() {
                todo.extend(called(g, run.here.as_ref().unwrap_or(cwd), &body));
            }
            out.push(Script { body: placed(&body, &run.path), path: run.path.clone(), args: run.args.clone(), here: run.here.clone(), laid });
        }
    }
    out
}

/// 이 명령이 적은 파일을 바로 돌리는데, 무엇을 적는지 글로 알 수 없는가: echo '…' > a.sh; sh a.sh
pub fn unread(g: &Ground, res: &Scan, cwd: &Spot, text: &str) -> bool {
    let laid = laid(text);
    let same = |a: &Path, b: &Path| a.file_name() == b.file_name();
    !res.writes.is_empty()
        && runs(g, res, cwd).iter().any(|r| res.writes.iter().any(|w| same(Path::new(&w.path), &r.path)) && !laid.iter().any(|(p, _)| same(p, &r.path)))
}

/// 코드가 불러 돌리는 스크립트들: subprocess.run(["bash", "a.sh"]) · execSync("./a.sh")
fn called(g: &Ground, cwd: &Spot, code: &str) -> Vec<Run> {
    static CALLS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)system|exec|spawn|popen|subprocess|\b(?:run|call|check_call|check_output)\s*\(|\$`|%x\W|`\s*(?:\S*/)?(?:ba|z)?sh\s").unwrap()
    });
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:\b(?:bash|sh|zsh|python3?|node|ruby|perl|osascript)["'\s,]+|["'(`]\s*)((?:\./|/|~/)?[\w./-]+\.(?:sh|zsh|bash|command|py|js|mjs|cjs|rb|pl|applescript|scpt))\b"#).unwrap()
    });
    if !CALLS.is_match(code) {
        return vec![];
    }
    let names = code.lines().filter(|l| CALLS.is_match(l)).flat_map(|l| NAME.captures_iter(l).map(|c| c[1].to_string()));
    names
        .filter_map(|n| g.spot(Some(cwd), &n))
        .map(|s| PathBuf::from(s.show))
        .filter(|p| there(p) && !toolkit::ours(p))
        .map(|path| Run { path, args: vec![], here: Some(cwd.clone()) })
        .collect()
}

/// 명령에 적힌 코드가 곁의 파일을 찾을 폴더들: 처음 자리와 cd 로 지나온 곳.
pub fn folders(g: &Ground, res: &Scan, cwd: &Spot) -> Vec<PathBuf> {
    let mut walk = Walk::new(g, res, cwd);
    res.progs.iter().for_each(|p| walk.go(p));
    walk.been().map(|s| PathBuf::from(&s.show)).collect()
}

/// 코드가 불러 쓰는 곁의 파일들: import mac · from tools import mac · require("./mac.js"). 받아 깐 꾸러미는 뺀다.
pub fn beside(dir: &Path, code: &str) -> Vec<PathBuf> {
    static JS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?:\b(?:require|import)\s*\(\s*|\b(?:from|import)\s+)["'`]((?:\.{1,2}/|/|file:)[^"'`\n]+)["'`]"#).unwrap());
    static PY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)(?:^|;)[ \t]*(?:from[ \t]+\.*([\w.]*)[ \t]+)?import\b[ \t]*(\([^)]*|[\w., \t]*)").unwrap());
    let js = JS.captures_iter(code).flat_map(|c| ENDS.map(|end| format!("{}{end}", unaddressed(&c[1]))));
    let py = PY.captures_iter(code).flat_map(|c| {
        let from = c.get(1).map_or("", |m| m.as_str());
        // from tools import mac 의 mac 은 tools/mac.py 일 수도, tools.py 속의 이름일 수도 있다
        let names = c[2].split(['(', ',', '\n']).filter_map(|w| w.split_whitespace().next()).map(|w| format!("{from}.{w}"));
        names.chain([from.to_string()]).map(|n| n.trim_matches('.').replace('.', "/")).filter(|n| !n.is_empty()).collect::<Vec<_>>()
    });
    let py = py.flat_map(|n| [".py", "/__init__.py", "/__main__.py"].map(|end| n.clone() + end));
    js.chain(py).map(|f| dir.join(f)).filter(|p| there(p)).collect()
}

/// PATH 의 앞에 넣은 폴더에서 이름만으로 불려 오는 파일들.
fn fronted(g: &Ground, res: &Scan, cwd: &Spot, text: &str) -> Vec<Run> {
    static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:^|[\s;&|(])(?:PATH|path)\+?=\(?["']?([^\s"';&|()]+)"#).unwrap());
    let dirs = PATH.captures_iter(text).flat_map(|c| c[1].split(':').map(str::to_string).collect::<Vec<_>>());
    let spots: Vec<Spot> = dirs.flat_map(|x| res.means(&x)).filter_map(|x| g.spot(Some(cwd), &x)).filter(|s| !g.system(s, true)).collect();
    let bare = res.progs.iter().filter(|p| !p.head.contains('/'));
    bare.flat_map(|p| spots.iter().map(move |s| Run { path: Path::new(&s.show).join(&p.head), args: p.args.clone(), here: None })).collect()
}

/// 이 명령이 cat > 파일 <<끝 으로 적어 넣는 글들.
fn laid(text: &str) -> Vec<(PathBuf, String)> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#">\s*["']?([^\s"'<>|;&]+)["']?[^\n]*?<<-?\s*["'\\]?(\w+)|<<-?\s*["'\\]?(\w+)["']?[^\n]*?>\s*["']?([^\s"'<>|;&]+)"#).unwrap()
    });
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    for (k, l) in lines.iter().enumerate().filter(|(_, l)| l.contains("<<")) {
        let Some(c) = HEAD.captures(l) else { continue };
        let (Some(to), Some(end)) = (c.get(1).or(c.get(4)), c.get(2).or(c.get(3))) else { continue };
        let body: Vec<&str> = lines[k + 1..].iter().take_while(|l| l.trim() != end.as_str()).copied().collect();
        out.push((PathBuf::from(to.as_str()), body.join("\n") + "\n"));
    }
    out
}

/// 돌리려는 파일들의 자리. 아직 없는 것과 별표로 적은 것도 든다.
pub fn aims(g: &Ground, res: &Scan, cwd: &Spot) -> Vec<PathBuf> {
    runs(g, res, cwd).into_iter().map(|r| r.path).collect()
}

/// 껍질이나 언어 프로그램이 무엇을 돌리는가.
pub enum Aim<'a> {
    /// 파일과 거기에 준 인자
    File(&'a str, &'a [String]),
    /// 표준 입력으로 받은 글
    Fed,
    /// 명령에 적힌 글이나 모듈
    Inline,
}

pub fn aim(p: &Prog) -> Aim<'_> {
    let shell = progs::has(progs::SHELLS, &p.name);
    if tells(p) || shell && checks(&p.args) {
        return Aim::Inline;
    }
    let mut args = p.args.iter().map(String::as_str).enumerate();
    while let Some((k, a)) = args.next() {
        match a {
            "-c" if p.name == "perl" => {} // 읽어 보기만 한다지만 BEGIN 은 돈다
            "-c" | "--eval" => return Aim::Inline,
            "--check" if p.name == "node" => return Aim::Inline,
            "-e" | "-m" if !shell => return Aim::Inline, // 껍질의 -e 는 어긋나면 멈추라는 표시다
            "-s" if shell => return Aim::Fed,
            "-" if shell => {} // 여기까지가 표시라는 뜻이다
            "-" => return Aim::Fed,
            a if takes(&p.name, a) => _ = args.next(),
            a if a.starts_with('-') || shell && a.starts_with('+') => {}
            "run" | "watch" if matches!(p.name.as_str(), "deno" | "bun" | "tsx") => {}
            a if a.starts_with("/dev/fd/") || a == "/dev/stdin" => return Aim::Fed, // bash <(cat a.sh)
            a => return Aim::File(a, &p.args[k + 1..]),
        }
    }
    Aim::Fed
}

/// 제 파일이나 코드보다 먼저 읽어 돌릴 것을 적는 표시들
const LOADS: [&str; 6] = ["-r", "--require", "--import", "--loader", "--experimental-loader", "--preload"];

/// 먼저 읽어 돌리라고 적은 이름들: node -r ./a.js b.js · ruby -r ./a b.rb
pub fn loads(p: &Prog) -> Vec<&str> {
    if !matches!(p.name.as_str(), "node" | "tsx" | "ts-node" | "bun" | "deno" | "ruby") {
        return vec![];
    }
    // deno 의 -r 은 다시 받으라는 표시다
    let apart = p.args.windows(2).filter(|w| LOADS.contains(&w[0].as_str()) && !(p.name == "deno" && w[0] == "-r")).map(|w| w[1].as_str());
    let joined = p.args.iter().filter_map(|a| a.split_once('=')).filter(|(flag, _)| LOADS.contains(flag)).map(|(_, f)| f);
    let glued = p.args.iter().filter(|_| p.name == "ruby").filter_map(|a| a.strip_prefix("-r")).filter(|f| !f.is_empty()); // ruby -r./a b.rb
    apart.chain(joined).chain(glued).collect()
}

/// 주소로 적은 파일을 자리로: deno run file:///tmp/a%20b.js, 윈도우의 file:///C:/a.js
pub fn unaddressed(f: &str) -> String {
    let file = url::Url::parse(f).ok().filter(|u| u.scheme() == "file" && u.host().is_none()).and_then(|u| u.to_file_path().ok());
    // file://$PWD/a.js 는 주소로는 읽히지 않는다
    file.map_or_else(|| f.strip_prefix("file://").unwrap_or(f).to_string(), |p| p.to_string_lossy().into_owned())
}

/// 판 번호나 도움말만 보는가: node -v
fn tells(p: &Prog) -> bool {
    let [one] = &p.args[..] else { return false };
    match one.as_str() {
        "--version" | "--help" => true,
        "-v" => matches!(p.name.as_str(), "node" | "deno" | "bun" | "tsx" | "ruby" | "perl" | "php"),
        "-V" => p.name == "python",
        _ => false,
    }
}

/// 껍질이 글을 읽어 보기만 하는가: bash -n a.sh. 켜 둔 채 쓰는 껍질(-i)은 -n 을 모르는 체한다.
fn checks(args: &[String]) -> bool {
    let flags: Vec<&str> = args.iter().map(String::as_str).take_while(|a| a.starts_with(['-', '+'])).collect();
    let short = |f: &str| f.strip_prefix('-').is_some_and(|f| f.contains('n') && f.chars().all(|c| "nxveu".contains(c))); // -norc 는 다른 표시다
    flags.iter().any(|f| short(f)) && !flags.iter().any(|f| f.starts_with('+') || f.contains('i'))
}

/// 뒤의 낱말을 값으로 받는 표시인가: osascript -l JavaScript a.js, python -W ignore a.py
fn takes(name: &str, flag: &str) -> bool {
    match name {
        "osascript" => matches!(flag, "-l" | "-s"),
        "python" => matches!(flag, "-W" | "-X"),
        // deno 의 --env-file 과 -r 은 값을 = 로만 받는다
        "deno" => matches!(flag, "--require" | "--import" | "--preload" | "--conditions"),
        "node" | "tsx" | "ts-node" | "bun" => LOADS.contains(&flag) || matches!(flag, "-C" | "--conditions" | "--env-file" | "--env-file-if-exists"),
        "ruby" => matches!(flag, "-r" | "-I" | "-C"),
        "sh" | "bash" | "zsh" | "dash" | "ksh" => matches!(flag, "-o" | "+o" | "-O" | "+O"),
        _ => false,
    }
}

/// osascript 가 돌릴 파일의 속을 볼 수 없는가: 묶어 둔 것, 아직 없는 것, 어느 것인지 모르는 것. 이 명령이 적어 넣는 것은 글이 명령에 있다.
/// 파일이 아니라 주소로 먼저 읽게 한 코드(node --import data:…)도 그렇다.
pub fn hidden(g: &Ground, res: &Scan, cwd: &Spot) -> bool {
    res.progs.iter().any(|p| loads(p).iter().any(|f| f.starts_with("data:")))
        || osa(g, res, cwd, |spots| !spots.is_some_and(|s| s.iter().all(|s| body_of(Path::new(&s.show)).is_some())))
}

/// 그 가운데 자리에 있는데도 글이 아니라 읽을 수 없는 것(미리 지어 둔 .scpt)이 있는가.
pub fn sealed(g: &Ground, res: &Scan, cwd: &Spot) -> bool {
    let shut = |s: &Spot| Path::new(&s.show).is_file() && body_of(Path::new(&s.show)).is_none();
    osa(g, res, cwd, |spots| spots.is_some_and(|s| s.iter().any(shut)))
}

fn osa(g: &Ground, res: &Scan, cwd: &Spot, odd: impl Fn(Option<Vec<Spot>>) -> bool) -> bool {
    let mut walk = Walk::new(g, res, cwd);
    res.progs.iter().any(|p| {
        walk.go(p);
        let Aim::File(f, _) = aim(p) else { return false };
        let written = || res.fed && res.writes.iter().any(|w| w.path == f);
        p.name == "osascript" && !written() && odd(walk.spots(f, p.deep))
    })
}

/// 속의 글. 글이 아닌 파일이면 None.
pub fn body_of(path: &Path) -> Option<String> {
    let raw = std::fs::read(path).ok()?;
    (!raw.iter().take(4096).any(|b| *b == 0)).then(|| String::from_utf8_lossy(&raw).replace("\r\n", "\n"))
}

pub fn shell_of(path: &Path, body: &str) -> Option<Shell> {
    let ext = ext(path);
    match ext.as_str() {
        "sh" | "bash" | "zsh" | "command" => Some(Shell::Bash),
        "ps1" | "psm1" => Some(Shell::Power),
        "bat" | "cmd" => Some(Shell::Cmd),
        _ if body.starts_with("#!") && body.lines().next().is_some_and(|l| l.contains("sh")) => Some(Shell::Bash),
        _ => None,
    }
}

/// 스크립트가 제 자리를 찾는 말($(dirname "$0") 같은 것)을 그 자리로 바꾼 글.
fn placed(body: &str, path: &Path) -> String {
    static DIR: LazyLock<Regex> = LazyLock::new(|| {
        let me = r#""?\$(?:0|\{0(?::[aA])?\}|\{?BASH_SOURCE(?:\[0\])?\}?|\{\(%\):-%[xN]\})"?"#;
        Regex::new(&format!(r#"\$\(\s*dirname\s+(?:--\s+)?{me}\s*\)|`\s*dirname\s+{me}\s*`|\$\{{0:(?:[aA]:)?h\}}|\$\{{(?:0|BASH_SOURCE(?:\[0\])?)%/\*\}}"#))
            .unwrap()
    });
    static STAY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\$\(\s*cd\s+(?:-P\s+|--\s+)?(?:"([^"$`]+)"|([^\s"$`;&|()]+))[^$`()]*?(?:&&|;)\s*pwd(?:\s+-P)?\s*\)"#).unwrap());
    static ME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$0\b|\$\{0\}").unwrap());
    let dir = path.parent().unwrap_or(path).to_string_lossy().into_owned();
    let body = DIR.replace_all(body, regex::NoExpand(&dir));
    let body = STAY.replace_all(&body, |c: &regex::Captures| c.get(1).or(c.get(2)).map_or(String::new(), |m| m.as_str().into()));
    ME.replace_all(&body, regex::NoExpand(&path.to_string_lossy())).into_owned()
}

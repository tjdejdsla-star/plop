//! 명령 한 줄을 읽어 실제로 도는 프로그램과 쓰는 자리를 찾는다(이어 붙인 것, 반복문, $( ) 안, 껍질 속 껍질까지).
//! 읽어 낼 수 없으면 None 을 주고, 부르는 쪽은 "모르는 명령" 으로 보고 묻는다.
mod alias;
mod bash;
mod cmd;
mod dotnet;
mod lex;
mod names;
pub mod opts;
mod params;
mod power;
pub mod progs;
mod wrap;

use base64::Engine;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Bash,
    Power,
    Cmd,
}

/// 도는 프로그램 하나. name 은 폴더와 확장자를 뗀 소문자 이름, head 는 적힌 그대로.
#[derive(Clone, Debug, PartialEq)]
pub struct Prog {
    pub name: String,
    pub args: Vec<String>,
    pub head: String,
    /// 껍질 속 껍질이나 $( ) 안에서 도는가(그 안의 cd 는 바깥에 남지 않는다)
    pub deep: bool,
    /// $( ) 안에서 도는가: 찍은 것을 바깥 명령이 받는다
    pub handed: bool,
}

impl Prog {
    /// 진짜 프로그램이 아니라 .NET 부르기처럼 하는 일만 아는 것.
    fn act(name: &str, depth: u8) -> Prog {
        Prog { name: name.into(), args: vec![], head: name.into(), deep: depth > 0, handed: false }
    }
}

/// > 로 쓰는 자리 하나. at 은 그때까지 나온 프로그램 수(cd 를 따라가려면 차례가 있어야 한다).
#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    pub path: String,
    pub at: usize,
    pub deep: bool,
}

/// < 로 받아 읽는 자리 하나. to 는 적힌 그대로의 받는 프로그램(묶음이나 반복문이 받으면 빈 글).
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub path: String,
    pub at: usize,
    pub deep: bool,
    pub to: String,
}

#[derive(Default, Debug, Clone)]
pub struct Scan {
    pub progs: Vec<Prog>,
    /// 같은 인자에 들어갈 수 있는 여러 값. 보내는 곳을 볼 때 서로 다른 인자로 세지 않는다.
    pub requests: BTreeMap<usize, Vec<Vec<String>>>,
    pub writes: Vec<Write>,
    pub takes: Vec<Take>,
    pub words: Vec<String>,
    /// 명령 안에 적은 글을 프로그램에 흘려 넣는가(heredoc)
    pub fed: bool,
    /// 그 글들: 받는 프로그램이 몇 번째인지와 적힌 그대로의 글
    pub docs: Vec<(usize, String)>,
    /// 변수에 담은, 빈칸이 든 글들. 어떻게 나뉠지 몰라 풀지 않고 따로 적어 둔다
    pub said: Vec<String>,
    /// 나온 글을 읽기만 하지 않는 것에 이어 넘기는가: … | sh
    pub pours: bool,
    /// 앞의 글을 | 로 받는 프로그램의 번호와, 앞이 여러 명령의 묶음( )·{ } 인가
    pub pipes: BTreeMap<usize, bool>,
    /// 묶음에서 나온 글을 적는 > 의 번호(Write 의 at)
    pub piles: BTreeSet<usize>,
    /// 표준 입력으로 파일이나 다른 글을 받는다(<, <<<)
    pub input: bool,
    /// 그 글들과, 다른 변수가 든 글이 담긴 변수의 이름과 값
    held: Vec<(String, String)>,
    /// 값이 적힌 그대로인 변수
    pub known: BTreeSet<String>,
    /// 그 값들(여러 번 넣었거나 for 로 도는 것은 여럿). 빈칸이 든 값은 어떻게 나뉠지 몰라 앱의 자리 말고는 담지 않는다
    vals: BTreeMap<String, Vec<String>>,
    /// (변수, 그 값을 정할 때 믿은 변수). 이름 없는 것은 프로그램 이름을 풀 때 믿은 것이다
    leans: Vec<(String, String)>,
    /// 무엇이 들었는지 알 수 없는 변수
    pub tainted: BTreeSet<String>,
    /// 이 명령이 방금 뒤에서 띄운 프로그램의 번호가 든 변수
    pub kids: BTreeSet<String>,
    /// 글로 적어 바로 돌리는 코드(python -c …)
    pub code: Vec<String>,
    /// 지금 쓰는 환경이 바뀌어 짐작을 믿을 수 없는가(별명, 함수, HOME 바꾸기 …)
    pub shifty: bool,
    /// 이 글이 만든 함수들
    funcs: BTreeSet<String>,
    /// 이 글과 함수들이 받을 수 있는 인자("$@", $1 …). 무엇을 받는지 모르면 None
    argv: Option<Vec<Vec<String>>>,
    /// 함수를 부르며 준 인자들
    calls: Vec<Vec<String>>,
    /// 갈라져 도는 토막(괄호, 뒤에서 돌리기)이 있어 cd 가 어디까지 남는지 모르는가
    pub forked: bool,
}

static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{(\w+)(?:\[[@*]\])?\}|\$(\d|\w+)").unwrap());
/// 변수 하나를 풀어 볼 값의 끝
const MANY: usize = 24;

impl Scan {
    /// 값을 아는 변수를 값으로 바꾼 글들. 모르는 변수는 적힌 그대로 두고, 무엇을 믿었는지 함께 준다.
    fn fill(&self, word: &str) -> (Vec<String>, Vec<String>) {
        let (mut out, mut used, mut at) = (vec![String::new()], vec![], 0);
        for c in VAR.captures_iter(word) {
            let (all, name) = (c.get(0).unwrap(), c.get(1).or(c.get(2)).unwrap().as_str());
            let Some(vals) = self.vals.get(name).filter(|v| v.len() * out.len() <= MANY && !self.tainted.contains(name)) else { continue };
            let lead = &word[at..all.start()];
            out = out.iter().flat_map(|o| vals.iter().map(move |v| format!("{o}{lead}{v}"))).collect();
            used.push(name.to_string());
            at = all.end();
        }
        out.iter_mut().for_each(|o| o.push_str(&word[at..]));
        (out, used)
    }

    /// 그대로 풀지 않는 값을 적어 둔다.
    fn hold(&mut self, name: &str, vals: &[String]) {
        for v in vals {
            let wide = v.contains(char::is_whitespace);
            self.said.extend(wide.then(|| v.clone()));
            self.held.extend((wide || !literal(v)).then(|| (name.into(), v.clone())));
        }
    }

    /// 이 이름에 이런 글이 들 수 있다고만 적어 둔다.
    fn hint(&mut self, name: &str, val: &str) {
        self.held.push((name.into(), val.into()));
    }

    /// 적어 둔 값까지 풀어 본 글들. 어떻게 나뉠지는 몰라서, 무엇을 가리키는지 볼 때만 쓴다.
    pub fn spelled(&self, word: &str) -> Vec<String> {
        let (mut out, mut k) = (vec![word.to_string()], 0);
        while k < out.len() && out.len() < MANY {
            let now = out[k].clone();
            for c in VAR.captures_iter(&now) {
                let name = c.get(1).or(c.get(2)).map_or("", |n| n.as_str());
                for (_, v) in self.held.iter().filter(|(n, _)| n == name) {
                    let next = now.replace(&c[0], v);
                    if next.len() < 1000 && !out.contains(&next) {
                        out.push(next);
                    }
                }
            }
            k += 1;
        }
        out.iter().flat_map(|w| self.fill(w).0).collect()
    }

    fn set(&mut self, name: &str, vals: &[String]) {
        self.hold(name, vals);
        if vals.iter().any(|v| v.contains(char::is_whitespace) && !mac_app(v)) || vals.len() > MANY {
            self.vals.entry(name.into()).or_default().resize(MANY + 1, String::new());
        // 다시는 풀지 않는다
        } else {
            self.vals.entry(name.into()).or_default().extend_from_slice(vals);
        }
    }

    /// 다 읽은 뒤: 믿은 변수가 나중에 모르는 값이 되면 함께 버리고, 남은 것을 인자와 쓰는 자리에 푼다.
    fn settle(&mut self) -> Read<()> {
        while let Some((name, _)) = self.leans.iter().find(|(n, by)| self.tainted.contains(by) && !self.tainted.contains(n)) {
            if name.is_empty() {
                return Err(No);
            }
            self.tainted.insert(name.clone());
        }
        let each = |s: &Scan, words: &[String]| words.iter().flat_map(|w| if w.contains('$') { s.fill(w).0 } else { vec![w.clone()] }).collect::<Vec<_>>();
        let progs = std::mem::take(&mut self.progs);
        let (mut out, mut at) = (vec![], vec![]);
        for p in progs {
            at.push(out.len());
            if matches!(p.name.as_str(), "curl" | "wget") && p.args.iter().any(|a| a.contains('$')) {
                let args: Vec<_> = p.args.iter().map(|a| self.fill(a).0).collect();
                if args.iter().any(|v| v.len() != 1) {
                    self.requests.insert(out.len(), args);
                }
            }
            let runs = [progs::SHELLS, progs::CODERS, progs::HOSTS].iter().any(|l| l.has(&p.name));
            if !runs {
                out.push(Prog { args: each(self, &p.args), ..p });
                continue;
            }
            // 파일을 받아 돌리는 것은 값마다 따로 돈 것으로 적는다. 한 줄에 섞으면 어느 것을 돌리는지 모른다
            let vals: Vec<Vec<String>> = p.args.iter().map(|a| each(self, std::slice::from_ref(a))).collect();
            let times = vals.iter().map(Vec::len).max().unwrap_or(1).max(1);
            out.extend((0..times).map(|n| Prog { args: vals.iter().filter_map(|v| v.get(n % v.len().max(1)).cloned()).collect(), ..p.clone() }));
        }
        self.writes.iter_mut().for_each(|w| w.at = at.get(w.at).copied().unwrap_or(out.len()));
        self.takes.iter_mut().for_each(|t| t.at = at.get(t.at).copied().unwrap_or(out.len()));
        self.docs.iter_mut().for_each(|d| d.0 = at.get(d.0).copied().unwrap_or(out.len()));
        self.progs = out;
        self.writes = self.writes.iter().flat_map(|w| self.fill(&w.path).0.into_iter().map(|path| Write { path, ..w.clone() })).collect();
        self.takes = self.takes.iter().flat_map(|t| self.fill(&t.path).0.into_iter().map(|path| Take { path, ..t.clone() })).collect();
        Ok(())
    }

    fn done(mut self) -> Option<Scan> {
        self.settle().ok()?;
        self.known.retain(|k| !self.tainted.contains(k));
        self.kids.retain(|k| !self.tainted.contains(k) && !self.known.contains(k));
        Some(self)
    }

    /// 이 낱말이 가리킬 수 있는 글들.
    pub fn means(&self, word: &str) -> Vec<String> {
        self.fill(word).0
    }

    fn take(&mut self, path: &str, words: &[String], depth: u8) {
        let to = words.first().cloned().unwrap_or_default();
        self.takes.push(Take { path: path.to_string(), at: self.progs.len(), deep: depth > 0, to });
    }

    fn write(&mut self, path: &str, depth: u8) {
        self.words.push(path.to_string());
        self.writes.push(Write { path: path.to_string(), at: self.progs.len(), deep: depth > 0 });
    }
}

/// 배열 인자(a, b, c)를 한 인자로 묶을 때 사이에 끼우는 글자.
pub const JOIN: char = '\u{1f}';
/// bash 의 X=(a b) 에 든 값들 사이에 끼우는 글자. 값이 하나여도 앞에 붙는다.
pub const LIST: char = '\u{1e}';

/// 읽어 낼 수 없는 명령.
#[derive(Debug)]
pub struct No;
type Read<T> = Result<T, No>;

const DEEP: u8 = 5;

pub fn scan(shell: Shell, text: &str) -> Option<Scan> {
    if text.trim().is_empty() {
        return None;
    }
    let mut out = Scan::default();
    read(shell, text, 0, &mut out).ok()?;
    out.done()
}

/// args 를 받아 도는 글. 스크립트와 함수가 "$@" 나 $1 로 받은 것까지 풀어 읽는다.
pub fn scan_with(shell: Shell, text: &str, args: &[String]) -> Option<Scan> {
    if text.trim().is_empty() {
        return None;
    }
    let shifts = crate::permissions::words::has_word(text, "shift");
    let mut lists = vec![args.to_vec()];
    for _ in 0..4 {
        let from = |l: &Vec<String>| if shifts { l.len().max(1) } else { 1 };
        let argv: Vec<_> = lists.iter().flat_map(|l| (0..from(l)).map(|k| l[k..].to_vec())).collect();
        let mut out = Scan::default();
        for k in 0..argv.iter().map(Vec::len).max().unwrap_or(0) {
            out.set(&(k + 1).to_string(), &argv.iter().filter_map(|l| l.get(k).cloned()).collect::<Vec<_>>());
        }
        out.argv = Some(argv);
        read(shell, text, 0, &mut out).ok()?;
        let seen = lists.len();
        for c in std::mem::take(&mut out.calls) {
            if !lists.contains(&c) {
                lists.push(c);
            }
        }
        if lists.len() == seen {
            return out.done();
        }
    }
    None
}

fn read(shell: Shell, text: &str, depth: u8, out: &mut Scan) -> Read<()> {
    if depth > DEEP || text.len() > 20_000 {
        return Err(No);
    }
    match shell {
        Shell::Bash => bash::read(text, depth, out),
        Shell::Power => power::read(text, depth, out),
        Shell::Cmd => cmd::read(text, depth, out),
    }
}

/// 프로그램 이름: 폴더, 확장자, 판 번호를 떼고 소문자로.
pub fn base(word: &str) -> String {
    let w = word.trim().trim_matches(|c| c == '"' || c == '\'');
    if w == "." {
        return w.into(); // . a.sh 는 source a.sh 다
    }
    let last = w.rsplit(['/', '\\']).next().unwrap_or(w).to_lowercase();
    let last = last.trim_end_matches(['.', ' ']);
    let cut = [".exe", ".cmd", ".bat", ".com"].iter().find_map(|e| last.strip_suffix(e)).unwrap_or(last);
    let bare = cut.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    match bare {
        "python" | "pythonw" | "py" | "pypy" => "python".into(),
        "pip" => "pip".into(),
        "node" | "nodejs" => "node".into(),
        "ruby" | "perl" | "php" | "lua" => bare.into(),
        _ => cut.into(),
    }
}

/// 값이 적힌 그대로인가(변수, 다른 명령의 결과, 파일 이름으로 펼쳐지는 글자가 없음).
pub fn literal(s: &str) -> bool {
    !s.contains(['$', '*', '?', '[', '`', '%', '!']) && !s.contains("/dev/fd/") && !braces(s)
}

/// Mac 앱 속의 프로그램 하나인가. 이름에 빈칸이 있어도(Google Chrome) 나뉘어 다른 프로그램이 될 수 없다.
fn mac_app(s: &str) -> bool {
    s.starts_with("/Applications/") && s.contains(".app/Contents/MacOS/") && ![" -", " /"].iter().any(|cut| s.contains(cut))
}

/// {a,b} 처럼 셸이 여러 낱말로 펼치는 글인가.
pub fn braces(s: &str) -> bool {
    s.find('{').is_some_and(|a| s[a..].find('}').is_some_and(|b| s[a..a + b].contains(',') || s[a..a + b].contains("..")))
}

/// 바꾸면 뒤에 오는 명령의 짐작(집 폴더, 프로그램 찾는 자리)이 틀릴 수 있는 환경 변수.
fn shifts(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    matches!(
        n.as_str(),
        "HOME"
            | "PWD"
            | "PATH"
            | "PATHEXT"
            | "USERPROFILE"
            | "APPDATA"
            | "LOCALAPPDATA"
            | "TEMP"
            | "TMP"
            | "COMSPEC"
            | "PSMODULEPATH"
            | "BASH_ENV"
            | "ENV"
            | "IFS"
            | "SHELLOPTS"
            | "LD_PRELOAD"
            | "PROMPT_COMMAND"
            | "NODE_OPTIONS"
            | "PYTHONPATH"
            | "PYTHONSTARTUP"
            | "PAGER"
            | "BAT_PAGER"
            | "MANPAGER"
            | "EDITOR"
            | "VISUAL"
            | "LESSOPEN"
            | "PERL5OPT"
            | "RUBYOPT"
    ) || n.starts_with("GIT_")
        && !matches!(
            n.as_str(),
            "GIT_TERMINAL_PROMPT" | "GIT_OPTIONAL_LOCKS" | "GIT_AUTHOR_NAME" | "GIT_AUTHOR_EMAIL" | "GIT_COMMITTER_NAME" | "GIT_COMMITTER_EMAIL"
        )
}

/// 낱말 목록 하나를 프로그램으로 적는다. 껍질 프로그램이면 그 속도 읽는다.
fn add(out: &mut Scan, words: &[String], depth: u8) -> Read<()> {
    let Some((head, args)) = words.split_first() else { return Ok(()) };
    let name = base(head);
    // 무엇이 도는지 알 수 없다
    let tests = matches!(head.as_str(), "[" | "[[" | "test");
    if name.is_empty() || !(tests || literal(head)) || head.contains(['{', '}', '\n']) {
        return Err(No);
    }
    // 견주는 말 속의 a[…] 는 껍질이 셈하면서 그 안의 명령을 돌린다
    if tests && args.iter().any(|a| a.contains('[') && a.contains(['$', '`'])) {
        return Err(No);
    }
    if depth > DEEP {
        return Err(No);
    }
    let at = out.progs.len();
    out.progs.push(Prog { name: name.clone(), args: args.to_vec(), head: head.clone(), deep: depth > 0, handed: false });
    if inner(out, &name, args, depth)? {
        out.progs.remove(at); // 속의 명령이 모두 목록에 있으므로 껍질은 하는 일이 없다
        out.writes.iter_mut().filter(|w| w.at > at).for_each(|w| w.at -= 1);
        out.docs.iter_mut().filter(|d| d.0 > at).for_each(|d| d.0 -= 1);
        out.takes.iter_mut().filter(|t| t.at > at).for_each(|t| t.at -= 1);
        let less = |k: usize| if k > at { k - 1 } else { k };
        out.pipes = std::mem::take(&mut out.pipes).into_iter().map(|(k, all)| (less(k), all)).collect();
        out.piles = std::mem::take(&mut out.piles).into_iter().map(less).collect();
    }
    Ok(())
}

/// 다른 명령을 감싸 돌리는 프로그램의 안쪽을 읽는다. 껍질이 돌리는 글을 다 읽었으면 true.
fn inner(out: &mut Scan, name: &str, args: &[String], depth: u8) -> Read<bool> {
    let after = |k: usize| args.get(k + 1).ok_or(No);
    for run in opts::runs(name, args) {
        match &run[..] {
            [text] => read(Shell::Bash, text, depth + 1, out)?,
            words => add(out, words, depth + 1)?,
        }
    }
    match name {
        _ if progs::SHELLS.has(name) => {
            if let Some(k) = wrap::told(args) {
                read(Shell::Bash, args.get(k).ok_or(No)?, depth + 1, out)?;
                // 뒤에 붙은 것은 그 글이 $0, $1 로 받아 쓴다
                args[k + 1..].iter().for_each(|w| out.take(w, &args[..0], depth));
                return Ok(true);
            }
        }
        "powershell" | "pwsh" | "powershell_ise" => return power_args(out, name, args, depth),
        "cmd" => {
            let at = args.iter().position(|a| {
                let a = a.trim_start_matches('/').to_ascii_lowercase();
                a.starts_with('c') || a.starts_with('k')
            });
            if let Some(k) = at.filter(|k| args[*k].starts_with('/')) {
                // "/cdel" 처럼 붙여 적은 것도 있다
                let glued = args[k].trim_start_matches('/').get(1..).unwrap_or("").to_string();
                let rest = [&[glued][..], &args[k + 1..]].concat().join(" ");
                return read(Shell::Cmd, rest.trim(), depth + 1, out).map(|_| true);
            }
        }
        "find" => {
            for (k, a) in args.iter().enumerate() {
                if matches!(a.as_str(), "-exec" | "-execdir" | "-ok" | "-okdir") {
                    let end = args[k + 1..].iter().position(|x| x == ";" || x == "+").unwrap_or(args.len() - k - 1);
                    add(out, &args[k + 1..k + 1 + end], depth + 1)?;
                }
            }
        }
        "wsl" => return wsl(out, args, depth),
        "uv" if args.first().is_some_and(|a| a == "run") => return wrap::uv(out, &args[1..], depth).map(|_| false),
        "npx" | "bunx" if args.iter().find(|a| !a.starts_with('-')).is_some_and(|a| progs::CODERS.has(a)) => {
            let at = args.iter().position(|a| !a.starts_with('-')).unwrap_or(0);
            add(out, &args[at..], depth + 1)?;
        }
        // 끝날 때 돌 명령을 적어 두는 것과, 글을 명령으로 돌리는 것
        "trap" => return args.iter().find(|a| !a.starts_with('-')).map_or(Ok(true), |t| read(Shell::Bash, t, depth + 1, out).map(|_| true)),
        "eval" if args.iter().any(|a| a.contains(['$', '`'])) => return Err(No),
        "eval" => return read(Shell::Bash, &args.join(" "), depth + 1, out).map(|_| true),
        "forfiles" => {
            for (k, a) in args.iter().enumerate() {
                if a.trim_start_matches('/').eq_ignore_ascii_case("c") {
                    read(Shell::Cmd, after(k)?, depth + 1, out)?;
                }
            }
        }
        _ if progs::WRAPPERS.has(name) => wrap::wrapped(out, name, args, depth)?,
        _ if progs::CODERS.has(name) => {
            for (k, a) in args.iter().enumerate() {
                if progs::inline_flag(a) {
                    let code = args.get(k + 1).cloned().unwrap_or_default();
                    // perl -e 'alarm 60; exec @ARGV' 명령 …: 뒤에 적은 것을 돌린다
                    if HANDS.is_match(&code) && code.to_lowercase().contains("argv") {
                        let rest = args.get(k + 2..).unwrap_or(&[]);
                        let at = rest.iter().position(|a| a != "--" && a.parse::<f64>().is_err()).unwrap_or(rest.len());
                        add(out, &rest[at..], depth + 1)?;
                    }
                    out.code.push(code);
                    break;
                } else if name == "python" && a.len() > 2 && a.starts_with("-c") {
                    out.code.push(a[2..].to_string()); // -c"글" 처럼 붙인 것
                }
            }
        }
        _ => {}
    }
    Ok(false)
}

/// 받은 낱말을 돌릴 수 있는 코드
static HANDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:exec[lv]?p?e?|execSync|execFile\w*|system|spawn\w*|posix_spawn\w*|popen\w*)\s*[@({*$]|\bsubprocess\b").unwrap());

/// powershell -Command … | -EncodedCommand … | -File … (매개변수는 앞 글자만 적어도 통한다)
fn power_args(out: &mut Scan, name: &str, args: &[String], depth: u8) -> Read<bool> {
    let mut k = 0;
    while k < args.len() {
        let a = args[k].trim();
        let low = a.to_ascii_lowercase();
        let Some(p) = low.strip_prefix("--").or_else(|| low.strip_prefix(['-', '/', '–', '—'])) else { break };
        let is = |full: &str, least: usize| p.len() >= least && full.starts_with(p);
        if is("encodedcommand", 1) || p == "ec" {
            let raw = args.get(k + 1).ok_or(No)?;
            return read(Shell::Power, &decode(raw).ok_or(No)?, depth + 1, out).map(|_| true);
        }
        if is("encodedarguments", 8) || p == "ea" {
            return Err(No);
        }
        if is("command", 1) || p == "commandwithargs" || p == "cwa" {
            return read(Shell::Power, &args[k + 1..].join(" "), depth + 1, out).map(|_| true);
        }
        if is("file", 1) {
            let file = args.get(k + 1).ok_or(No)?;
            out.progs.push(Prog { name: "powershell".into(), args: vec![file.clone()], head: file.clone(), deep: true, handed: false });
            return Ok(true);
        }
        let takes = is("executionpolicy", 2)
            || p == "ep"
            || p == "ex"
            || is("windowstyle", 1)
            || is("version", 1)
            || is("inputformat", 2)
            || is("outputformat", 1)
            || p == "of"
            || p == "if"
            || is("workingdirectory", 2)
            || p == "wd"
            || is("configurationname", 2)
            || is("psconsolefile", 1)
            || is("settingsfile", 2)
            || is("custompipename", 2)
            || is("configurationfile", 2);
        k += if takes { 2 } else { 1 };
    }
    let rest = &args[k.min(args.len())..];
    let Some(first) = rest.first() else { return Ok(false) };
    if first == "-" {
        return Err(No); // 표준 입력으로 받은 글을 돌린다
    }
    // pwsh 는 이름 없는 첫 값을 파일로, powershell 은 명령으로 읽는다
    if name == "pwsh" && first.to_ascii_lowercase().ends_with(".ps1") {
        out.progs.push(Prog { name: "powershell".into(), args: vec![first.clone()], head: first.clone(), deep: true, handed: false });
        return Ok(true);
    }
    read(Shell::Power, &rest.join(" "), depth + 1, out).map(|_| true)
}

/// -EncodedCommand 의 글(UTF-16LE 를 base64 로).
fn decode(raw: &str) -> Option<String> {
    let clean: String = raw.trim_matches(|c| c == '"' || c == '\'').chars().filter(|c| !c.is_whitespace()).collect();
    let b = base64::engine::general_purpose::STANDARD.decode(clean).ok()?;
    let units: Vec<u16> = b.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
    (b.len() % 2 == 0).then(|| String::from_utf16(&units).ok()).flatten()
}

/// wsl [-d 이름] [-u 사용자] [-e|--] 명령 …
fn wsl(out: &mut Scan, args: &[String], depth: u8) -> Read<bool> {
    let mut k = 0;
    while k < args.len() {
        match args[k].as_str() {
            "-d" | "--distribution" | "-u" | "--user" | "--cd" | "--shell-type" => k += 2,
            "-e" | "--exec" | "--" => {
                k += 1;
                break;
            }
            a if a.starts_with('-') => return Ok(false), // --shutdown, --list … 은 가르는 쪽이 본다
            _ => break,
        }
    }
    let rest = args.get(k..).unwrap_or(&[]);
    if rest.is_empty() {
        return Ok(false);
    }
    read(Shell::Bash, &rest.join(" "), depth + 1, out).map(|_| true)
}

#[cfg(test)]
mod tests;

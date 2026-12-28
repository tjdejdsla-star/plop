//! 파일 이름이 글이나 변수로 건너가 다른 프로그램이 여는 길들. 무엇이 비밀인지는 look.rs 가 정하고, 여기서는 가리킬 수 있는 글만 모은다.
use super::shell::{progs, Prog, Scan};
use regex::Regex;
use std::sync::LazyLock;

use progs::Names;

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

/// 글로 받은 이름을 하나씩 꺼내 쓰는 것
const PICKS: Names = Names(&["xargs read mapfile readarray parallel"]);
/// 받은 글을 글로만 다루는 것. 그 글이 파일 이름이어도 열지 않는다
const TEXTY: Names = Names(&[
    "echo printf cat tee head tail wc sort uniq cut tr grep egrep fgrep rg sed nl column fold rev paste jq md5 md5sum shasum sha1sum sha256sum base64",
    "xxd od hexdump strings iconv less more pbcopy clip diff comm cmp seq date true false test [ [[ cd pwd ls sleep wait",
    "out-null out-host out-string select-string measure-object sort-object select-object format-table format-list set-clipboard findstr",
]);
/// 받은 글을 보이지 않고 세기만 하는 것
const COUNTS: [&str; 6] = ["wc", "md5", "md5sum", "shasum", "sha1sum", "sha256sum"];
/// 이름과 값을 풀어 본 글의 끝
const MANY: usize = 60;

/// k 번째가 내놓은 글을 | 로 이어받는 것들. 받는 쪽이 묶음이면 어디까지가 그 묶음인지 몰라 뒤를 모두 본다.
pub fn flows(res: &Scan, k: usize) -> Vec<&Prog> {
    let on = |j: &usize| res.pipes.contains_key(j) || res.progs[*j].deep;
    let run = |from: usize| (from..res.progs.len()).take_while(on);
    let next = if res.pipes.contains_key(&(k + 1)) { run(k + 1).collect() } else { vec![] };
    let piles = res.pipes.iter().filter(|(j, pile)| **pile && **j > k).flat_map(|(j, _)| *j..res.progs.len());
    let mut all: Vec<usize> = next.into_iter().chain(piles).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter().map(|j| &res.progs[j]).collect()
}

/// at 번째에 붙은 글(<<, <<<)을 쓰는 것들. xargs 나 반복문이 받은 글은 그 안의 가장 안쪽 것에 붙어 있다.
pub fn owners(res: &Scan, at: usize) -> impl Iterator<Item = &Prog> {
    let upto = &res.progs[..res.progs.len().min(at + 1)];
    upto.iter().enumerate().filter(move |(k, p)| *k == at || progs::has(PICKS, &p.name)).map(|(_, p)| p)
}

/// 이 글을 받은 것이 그 속의 무엇을 하는가.
pub enum Gets {
    /// 글을 이름으로 받아 여는 것이 있다
    Names,
    /// 글을 명령으로 돌린다
    Runs,
    /// 글을 코드로 돌리거나, 그 속에 적힌 파일을 연다
    Reads,
}

/// 글 하나를 받은 프로그램들이 그 글로 하는 일들.
pub fn gets(to: &[&Prog], text: &str) -> Vec<Gets> {
    let mut out = vec![];
    if to.iter().any(|p| progs::has(PICKS, &p.name) || !texty(p) && lone(text)) {
        out.push(Gets::Names);
    }
    if to.iter().any(|p| progs::has(progs::SHELLS, &p.name)) {
        out.push(Gets::Runs);
    }
    if to.iter().any(|p| progs::has(progs::CODERS, &p.name) || p.name == "sqlite3" || p.name == "curl") {
        out.push(Gets::Reads);
    }
    out
}

/// 낱말 하나뿐인 글인가. 여러 낱말은 이름이 아니라 말이다.
fn lone(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && !t.contains(char::is_whitespace) && !t.contains(['{', '"', '(', '\'', ';'])
}

fn texty(p: &Prog) -> bool {
    let calls = |a: &String| a.contains("getline") || a.contains("system");
    match p.name.as_str() {
        "awk" | "gawk" | "mawk" => !p.args.iter().any(calls),
        "git" => !p.args.iter().any(|a| matches!(a.as_str(), "hash-object" | "--stdin-paths") || a.starts_with("--pathspec-from-file")),
        _ => progs::has(TEXTY, &p.name) && !lists(p),
    }
}

/// 볼 파일의 이름을 다른 파일에서 읽어 오는가. 그 파일의 글이 이름인 줄 알고 찍힌다.
pub fn lists(p: &Prog) -> bool {
    let any = |heads: &[&str]| p.args.iter().any(|a| heads.iter().any(|h| a.starts_with(h)));
    match p.name.as_str() {
        "file" => any(&["-f", "-m", "--f", "--m"]),
        "tree" => any(&["--fromf", "--info", "--gitf"]),
        "find" => any(&["-files0", "--files0"]),
        "git" => any(&["-F", "--file"]),
        "md5" => p.args.iter().any(|a| a.starts_with('-') && a.contains('p')),
        n if n.contains("sum") => any(&["-c", "--c"]),
        _ => any(&["--file"]),
    }
}

/// < 로 받은 글을 세기만 하는가. to 는 적힌 그대로의 이름이라, 같은 이름의 다른 프로그램은 아니다.
pub fn counts(to: &str, p: Option<&Prog>) -> bool {
    COUNTS.contains(&to.strip_prefix("/usr/bin/").or(to.strip_prefix("/sbin/")).unwrap_or(to)) && !p.is_some_and(lists)
}

/// 코드가 이름을 적어 여는 파일들.
pub fn opened(text: &str) -> impl Iterator<Item = &str> {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r#"(?:\b(?:open|Path|connect|expanduser|readFile|readFileSync|createReadStream|readTextFile|readfile|file_get_contents)|\b(?:File|IO)\.(?:read|open|readlines|foreach))\s*\(\s*[rRbBuUfF]{0,2}["'`]([^"'`\n]+)["'`]"#,
        )
    });
    static DOT: LazyLock<Regex> = LazyLock::new(|| re(r#"(?m)^\s*\.(?:read|import|open|restore)\s+["']?([^"'\n]+)"#));
    static CONFIG: LazyLock<Regex> = LazyLock::new(|| re(r#"\bfile://([^\s"']+)"#));
    // 경로에 파일 이름을 이어 붙인 뒤 바로 읽는 경우. 글 속에 이름만 나온 것은 세지 않는다.
    static PATH_READ: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?:/|\bjoinpath\s*\()\s*[rRbBuUfF]{0,2}["']([^"'\n]+)["']\s*\)+\s*\.(?:read_text|read_bytes|open)\s*\("#));
    [&*OPEN, &DOT, &CONFIG, &PATH_READ].into_iter().flat_map(move |r| r.captures_iter(text)).map(|c| c.get(1).map_or("", |m| m.as_str().trim()))
}

/// awk 와 sed 의 글 속에 적혀, 그 프로그램이 여는 파일들.
pub fn scripted(p: &Prog) -> Vec<String> {
    static READS: LazyLock<Regex> = LazyLock::new(|| re(r#"\bgetline\b|\bsystem\s*\(|\|\s*""#));
    static SAID: LazyLock<Regex> = LazyLock::new(|| re(r#""([^"\n]+)""#));
    static FILE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)(?:^|[;{}\s\d$/])[rR]\s*([^\s;}]+)"));
    static SWAP: LazyLock<Regex> = LazyLock::new(|| re(r"\bs/(?:\\.|[^/\\])*/(?:\\.|[^/\\])*/\w*"));
    let caught = |r: &Regex, t: &String| r.captures_iter(t).map(|c| c[1].to_string()).collect::<Vec<_>>();
    match p.name.as_str() {
        "awk" | "gawk" | "mawk" if p.args.iter().any(|a| READS.is_match(a)) => {
            let given = p
                .args
                .iter()
                .filter_map(|a| a.trim_start_matches("-v").split_once('='))
                .filter(|(n, _)| !n.contains(|c: char| !c.is_alphanumeric() && c != '_'));
            p.args.iter().flat_map(|a| caught(&SAID, a)).chain(given.map(|(_, v)| v.to_string())).collect()
        }
        "sed" | "gsed" => p.args.iter().filter(|a| !a.starts_with('/')).flat_map(|a| caught(&FILE, &SWAP.replace_all(a, ";").into_owned())).collect(),
        _ => vec![],
    }
}

/// 이 낱말이 가리킬 수 있는 글들: 변수에 든 것, 배열의 칸, 잘라 낸 값, {a,b} 의 갈래까지. last 는 바로 앞 명령의 마지막 인자($_).
pub fn meant(res: &Scan, word: &str, last: &str) -> Vec<String> {
    static LAST: LazyLock<Regex> = LazyLock::new(|| re(r"\$(?:_\b|\{_\})"));
    static CELL: LazyLock<Regex> = LazyLock::new(|| re(r"\$\{(\w+)\[[^\]]*\]\}"));
    let w = LAST.replace_all(word, regex::NoExpand(last));
    let mut out = vec![CELL.replace_all(&w, "$${$1}").into_owned()];
    let mut k = 0;
    while k < out.len() && out.len() < MANY {
        let now = out[k].clone();
        let more = if now.contains('$') { res.spelled(&now).into_iter().chain(cut(res, &now)).collect() } else { forks(&now) };
        for m in more {
            if m.len() < 1000 && !out.contains(&m) {
                out.push(m);
            }
        }
        k += 1;
    }
    out
}

/// ${A#…}, ${A%…}, ${A:-…}, ${!A} 의 자리에 들 수 있는 글을 넣은 것들.
fn cut(res: &Scan, word: &str) -> Vec<String> {
    static CUT: LazyLock<Regex> = LazyLock::new(|| re(r"\$\{(!?)(\w+)((?:[:#%/^,=+?-])[^}]*)?\}"));
    let Some(c) = CUT.captures(word).filter(|c| !c[1].is_empty() || c.get(3).is_some()) else { return vec![] };
    let held: Vec<String> = res.spelled(&format!("${{{}}}", &c[2])).into_iter().filter(|v| !v.contains('$')).collect();
    let op = c.get(3).map_or("", |m| m.as_str());
    let text = op.trim_start_matches([':', '#', '%', '/', '^', ',', '=', '+', '?', '-']);
    let found: Vec<String> = if !c[1].is_empty() {
        held.iter().map(|v| format!("${{{v}}}")).collect()
    } else {
        match op.trim_start_matches(':').chars().next() {
            Some('=' | '-' | '+') => held.into_iter().chain([text.to_string()]).collect(),
            Some('/') => {
                let (from, to) = text.split_once('/').unwrap_or((text, ""));
                held.iter().map(|v| if from.is_empty() { v.clone() } else { v.replace(from, to) }).collect()
            }
            // 어디까지 떼는지는 셈하지 않고, 떼고 남을 수 있는 토막을 모두 본다
            Some('#' | '%') => {
                let cut = text.trim_matches('*');
                let bits = |v: &String| if cut.is_empty() { vec![v.clone()] } else { v.split(cut).map(String::from).chain([v.replacen(cut, "", 1)]).collect() };
                held.iter().flat_map(bits).collect()
            }
            _ => held,
        }
    };
    found.into_iter().filter(|v| !v.is_empty()).map(|v| word.replace(&c[0], &v)).collect()
}

/// a{b,c} 는 ab 와 ac 다.
fn forks(word: &str) -> Vec<String> {
    static FORK: LazyLock<Regex> = LazyLock::new(|| re(r"^([^{}\s]*)\{([^{}\s]*,[^{}\s]*)\}([^\s]*)$"));
    FORK.captures(word).map(|c| c[2].split(',').map(|b| format!("{}{b}{}", &c[1], &c[3])).collect()).unwrap_or_default()
}

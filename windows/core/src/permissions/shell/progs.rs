//! 프로그램 하나와 그 인자를 보고 가린다: 읽기만 하는가, 받은 글을 코드로 돌리는가, 하위 명령은 무엇인가.
pub use super::names::*;
pub use super::params::params;
use super::{opts, Prog};
use regex::Regex;
use std::sync::LazyLock;

/// 글로 준 코드를 돌리는 표시인가(-c, -e, --eval, -).
pub fn inline_flag(a: &str) -> bool {
    matches!(a, "-c" | "-e" | "--eval" | "-" | "-p" | "--print" | "-pe" | "-E" | "-r" | "-ne" | "-n" | "-pi" | "eval" | "-lc")
}

/// 빼기로 시작하지 않는 인자.
pub fn plain(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect()
}

/// 찾는 프로그램(FINDERS)이 받은 낱말 가운데 찾을 글의 자리. 찾을 글을 -e. 나 --regexp=. 처럼 붙여 주었으면 첫 값도 여는 길이라 없다. 헷갈리면 없다고 본다.
pub fn sought(p: &Prog, words: &[String]) -> Option<usize> {
    static GIVEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:-[A-Za-z0-9]*[efgG].|--[efrs][\w-]*=)").unwrap());
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^--(?:exclude|encoding|engine|replace|sort|field)").unwrap());
    if p.name == "select-string" {
        let q = params(&p.args);
        return q.pos.first().filter(|_| q.get(&["pattern"]).is_none()).and_then(|w| words.iter().position(|a| a == w));
    }
    // 그 프로그램에서는 다른 뜻으로 쓰는 앞머리
    let own: &[&str] = match p.name.as_str() {
        "rg" => &["-g", "-t", "-T"],
        "sed" => &["-i"],
        "jq" => &["-"],
        _ => &[],
    };
    if p.args.iter().any(|a| GIVEN.is_match(a) && !OTHER.is_match(a) && !own.iter().any(|k| a.starts_with(k))) {
        return None;
    }
    words.iter().position(|a| !a.starts_with('-') && !(a.starts_with('/') && a.len() < 4))
}

/// find 의 -not -name '.env' 처럼 k 번째 표시가 빼고 찾을 이름을 받는가. 묶거나 두 번 뒤집은 것은 헷갈리므로 아니라고 본다.
pub fn passes_over(p: &Prog, k: usize) -> bool {
    const BY: Names = Names(&["-name -iname -path -ipath -wholename -iwholename"]);
    let not = |back: usize| k.checked_sub(back).is_some_and(|i| matches!(p.args[i].as_str(), "!" | "-not"));
    p.name == "find" && has(BY, &p.args[k]) && not(1) && !not(2) && !p.args.iter().any(|a| a.contains('('))
}

/// rg 의 -g '!.aws/**' 처럼 빼고 찾으라는 이름인가. 그 이름은 여는 것이 아니다. 괄호나 변수가 섞이면 셸이 다른 길로 펼칠 수 있어 아니라고 본다.
pub fn left_out(p: &Prog, word: &str) -> bool {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^!(?:\*\*/)?[\w.-]+(?:/\*{0,2})?$").unwrap());
    p.name == "rg" && NAME.is_match(word)
}

/// git -C 폴더, -c 값 처럼 하위 명령 앞에 붙는 것을 뗀다.
pub fn git_args(args: &[String]) -> Vec<String> {
    let mut k = 0;
    while let Some(a) = args.get(k) {
        match a.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => k += 2,
            a if a.starts_with("--git-dir=")
                || a.starts_with("--work-tree=")
                || matches!(a, "--no-pager" | "-P" | "--paginate" | "-p" | "--bare" | "--no-optional-locks") =>
            {
                k += 1
            }
            _ => break,
        }
    }
    args.get(k..).unwrap_or(&[]).to_vec()
}

/// 하위 명령을 붙인 이름(git push 처럼).
pub fn sub(p: &Prog) -> String {
    let args = if p.name == "git" { git_args(&p.args) } else { p.args.clone() };
    if let Some(first) = plain(&args).first().filter(|_| has(SUBCMD, &p.name)) {
        return format!("{} {first}", p.name);
    }
    if p.name == "python" {
        if let Some(m) = p.args.iter().position(|a| a == "-m").and_then(|k| p.args.get(k + 1)) {
            return format!("python -m {m}");
        }
    }
    p.name.clone()
}

/// git 의 설정 가운데 다른 프로그램을 부르지 않는 것. 나머지(core.pager, alias.*, core.hooksPath …)는 git 을 부를 때 아무 명령이나 돌릴 수 있다.
fn calm_setting(pair: &str) -> bool {
    static CALM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(color\.|user\.(name|email)|advice\.|core\.(quotepath|autocrlf|longpaths|eol|safecrlf|precomposeunicode|filemode|ignorecase|abbrev|bare|symlinks)|init\.defaultbranch|safe\.directory|http\.(postbuffer|version|lowspeed\w*)|log\.|diff\.(renames|renamelimit|algorithm|context)|status\.|commit\.gpgsign=false|pull\.|push\.(default|autosetupremote)|fetch\.|i18n\.|merge\.(conflictstyle|ff)|rebase\.(autostash|autosquash)|branch\.[^=]*\.(remote|merge)|column\.|gc\.auto|protocol\.version|remote\.[^=.]*\.(fetch|url))").unwrap()
    });
    CALM.is_match(pair)
}

/// git 이 다른 프로그램을 부르게 만드는 설정을 끼워 넣는가: git -c core.pager=…, git config alias.x '!…'
pub fn git_twisted(p: &Prog) -> bool {
    if p.name != "git" {
        return false;
    }
    let lead = p.args.len() - git_args(&p.args).len();
    let given = p.args[..lead].iter().zip(p.args.iter().skip(1)).any(|(a, v)| a == "-c" && !calm_setting(v));
    let args = git_args(&p.args);
    let rest = plain(&args);
    let sets = rest.first() == Some(&"config") && !git_reads(&p.args);
    given
        || opts::given("git", &p.args).0.iter().any(|o| o.act == opts::Act::Run && rest.first() != Some(&"rebase"))
        || p.args
            .iter()
            .any(|a| a.starts_with("--config-env") || a.starts_with("--exec-path=") || a.starts_with("--upload-pack") || a.starts_with("--receive-pack"))
        || sets && rest.iter().skip(1).any(|k| k.contains('.') && !calm_setting(k)) && rest.len() > 2
}

/// sed 대본에서 명령이 닿을 줄: 3, 1,20, /가/,/나/!
const LINES: &str = r"(?:(?:\d+|\$|/(?:\\.|[^/\\\n])*/I?)(?:\s*,\s*(?:\d+|\$|/(?:\\.|[^/\\\n])*/I?))?\s*!?)?";
static SED: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^\s*{LINES}\s*(?:[pdq=]|s/(?:\\.|[^/\\\n])*/(?:\\.|[^/\\\n])*/[gpI0-9]*)\s*$")).unwrap());
/// 여러 명령을 묶는 여는 괄호들
static SED_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^(?:\s*{LINES}\s*\{{)+")).unwrap());

/// awk 대본이 다른 명령을 돌리거나 파일로 쓰는가.
static AWK_ACTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)system\s*\(|getline|\bprintf?\b[^;}\n]*[>|]|\|\s*&|@load|@include|(^|\s)(-i|-f|-l|--file|--include|--load|-E|--exec)\b").unwrap()
});
/// awk 대본에서 따옴표 속과 찾을 글(/…/)을 비운 것. 그 안의 글자에 걸려 뒤의 | 와 > 를 놓치지 않게 한다.
fn awk_bare(text: &str) -> String {
    let (mut out, mut inside, mut last) = (String::new(), None, '(');
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match inside {
            Some(_) if c == '\\' => {
                chars.next();
            }
            Some(end) if c == end => inside = None,
            Some(_) => {}
            None if c == '"' || c == '/' && "(,{};!~&|=\n".contains(last) => {
                out.push('"');
                inside = Some(c);
            }
            None if c == '\\' => {
                chars.next(); // 줄을 잇는 표시
            }
            None => out.push(c),
        }
        if !c.is_whitespace() || c == '\n' {
            last = c;
        }
    }
    out
}

/// sed 대본이 명령을 돌리거나(e) 다른 파일에 쓰는가(w).
static SED_ACTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[/|,#@!~%:_][gpiImM0-9]*[ew][gpiImM0-9]*(\s*($|[;}\n])|\s+\S)|(^|[;{\n]|[0-9$]\s*)\s*[ewW](\s|$)").unwrap());

/// 읽기만 하던 프로그램이 다른 것을 돌리거나 쓰게 하는 표시가 붙었는가. 이름만 보고 기억하면 새므로 늘 묻는다.
pub fn odd_reader(p: &Prog) -> bool {
    match p.name.as_str() {
        "sed" => {
            plain(&p.args)
                .iter()
                .chain(p.args.iter().filter(|a| a.starts_with("--expression=")).map(|a| &a[13..]).collect::<Vec<_>>().iter())
                .any(|a| SED_ACTS.is_match(a))
                || p.args.iter().any(|a| a == "-f" || a.starts_with("--file"))
        }
        "attrib" | "tee-object" | "clip" | "ipconfig" | "arp" | "hostname" | "locale" | "plutil" | "sips" | "certutil" => false,
        n => has(READERS, n) && !reads(p) && !SUB_READ.iter().any(|(s, _)| *s == n),
    }
}

/// 표준 입력으로 받은 글을 코드로 돌리는가: … | bash, python < a.txt. 돌릴 파일도 코드도 적지 않은 껍질이다.
pub fn runs_input(p: &Prog, fed: bool) -> bool {
    let slashed = matches!(p.name.as_str(), "powershell" | "pwsh" | "cmd"); // 스위치를 / 로도 적는다
    let shell = has(SHELLS, &p.name) || slashed;
    let coder = has(CODERS, &p.name) && p.name != "osascript";
    if !(shell || coder && !fed) || reads(p) {
        return false; // 이어 적은 글(<<)을 받는 코드는 글이 보이므로 따로 가린다
    }
    let bare = p.args.iter().all(|a| a.starts_with('-') || a.starts_with('/') && slashed);
    bare && !p.args.iter().any(|a| inline_flag(a) && a != "-" || a == "-m" || a.starts_with("--eval"))
}

/// sed 가 읽기만 하는가: 아는 옵션과 아는 대본만. 하나라도 모르면 아니다.
fn sed_reads(args: &[String]) -> bool {
    let (mut scripts, mut files, mut i) = (vec![], vec![], 0);
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--quiet" | "--silent" | "--regexp-extended" | "--separate" | "--unbuffered" | "--null-data" | "--posix" => {}
            "-e" | "--expression" => {
                let Some(s) = args.get(i + 1) else { return false };
                scripts.push(s.clone());
                i += 1;
            }
            _ if a.starts_with("--expression=") => scripts.push(a["--expression=".len()..].to_string()),
            _ if a.starts_with("-e") => scripts.push(a[2..].to_string()),
            _ if a.starts_with('-') && a.len() > 1 => {
                if a.starts_with("--") || a[1..].chars().any(|c| !"nErsuz".contains(c)) {
                    return false;
                }
            }
            _ => files.push(a.to_string()),
        }
        i += 1;
    }
    if scripts.is_empty() {
        if files.is_empty() {
            return false;
        }
        scripts.push(files.remove(0));
    }
    // 찾는 글에 있는 ;; 은 명령 구분자가 아니다. 한 줄짜리 출력식만 통째로 인정한다.
    static PRINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^\s*{LINES}\s*p\s*$")).unwrap());
    let just_print = |s: &str| !s.contains(['\r', '\n']) && PRINT.is_match(s);
    // 1,9{=;p;} 처럼 묶은 것은 속의 명령을 하나씩 본다
    let bare = |c: &str| SED_OPEN.replace(c, "").trim_end_matches(|c: char| c == '}' || c.is_whitespace()).to_string();
    scripts.iter().all(|s| just_print(s) || !s.trim().is_empty() && s.split(';').map(bare).filter(|c| !c.trim().is_empty()).all(|c| SED.is_match(&c)))
}

fn git_reads(args: &[String]) -> bool {
    let lead = args.len() - git_args(args).len();
    if args[..lead].iter().zip(args.iter().skip(1)).any(|(a, v)| a == "-c" && !calm_setting(v)) {
        return false;
    }
    let args = git_args(args);
    let rest = plain(&args);
    let Some(first) = rest.first() else { return true };
    let two = |t: &str| rest.get(1) == Some(&t);
    // 읽기 명령이라도 결과를 파일로 쓰거나 다른 프로그램을 부르는 표시가 있으면 아니다
    if args.iter().any(|a| a.starts_with("--output") || a == "--ext-diff" || a.starts_with("--open-files-in-pager") || a.starts_with("-O"))
        || opts::acts("git", &args)
    {
        return false;
    }
    match *first {
        "stash" => two("list") || two("show"),
        "config" => args.iter().any(|a| matches!(a.as_str(), "--get" | "--list" | "-l" | "--get-all" | "--get-regexp")) || two("get") || two("list"),
        "worktree" => two("list"),
        "remote" => rest.len() == 1 || two("show") || two("get-url"),
        "branch" | "tag" => {
            rest.len() == 1
                && !args.iter().any(|a| matches!(a.as_str(), "-d" | "-D" | "--delete" | "-m" | "-M" | "-f"))
                && !args.iter().any(|a| a.starts_with("--un") || a.starts_with("--ed"))
                || args.iter().any(|a| a == "--list" || a == "-l" || a == "--contains")
        }
        "reflog" => !["expire", "delete", "drop", "write"].iter().any(|t| two(t)),
        f => has(GIT_READ, f),
    }
}

/// 이 프로그램이 아무것도 바꾸지 않는가.
pub fn reads(p: &Prog) -> bool {
    let (name, args) = (p.name.as_str(), &p.args);
    let any = |list: &[&str]| args.iter().any(|a| list.contains(&a.to_lowercase().as_str()));
    let starts = |t: &str| args.iter().any(|a| a.to_lowercase().starts_with(t));
    if has(QUIET, name) {
        return true;
    }
    if has(WRAPPERS, name) && !has(ROOT, name) {
        return true; // 감싼 안쪽은 따로 목록에 있다
    }
    if !args.is_empty()
        && args.iter().all(|a| VERSION_ONLY.has(a))
        && !has(DELETE, name)
        && !(has(SYSTEM, name) && args.iter().any(|a| a != "/?" && a != "--help"))
    {
        return true;
    }
    if crate::permissions::command::apple_help(p) {
        return true;
    }
    if let Some(only) = crate::permissions::mac::reads(p) {
        return only;
    }
    if name == "git" {
        return git_reads(args);
    }
    if let Some((_, subs)) = SUB_READ.iter().find(|(n, _)| *n == name) {
        return sub_reads(name, args, subs);
    }
    if !has(READERS, name) {
        return false;
    }
    if opts::acts(name, args) {
        return false;
    }
    // 읽을 파일(- 는 표준 입력)과, 그 뒤에 적으면 거기에 쓰는 파일
    let files = || args.iter().filter(|a| *a == "-" || !a.starts_with('-')).count();
    match name {
        "find" => !args.iter().any(|a| FIND_BAD.has(a)),
        "fd" => !any(&["-x", "--exec", "-X", "--exec-batch"]) && !args.iter().any(|a| a == "-X"),
        "rg" => !starts("--pre") && !starts("--hostname-bin"),
        "sed" => sed_reads(args),
        "sort" => {
            !args.iter().any(|a| a.starts_with("-o") || a.starts_with("--output") || a.to_lowercase().starts_with("/o") || a.starts_with("--compress-program"))
        }
        "awk" | "gawk" => !AWK_ACTS.is_match(&args.join(" ")) && !AWK_ACTS.is_match(&args.iter().map(|a| awk_bare(a)).collect::<Vec<_>>().join(" ")),
        "tree" => !any(&["-o"]),
        "top" => args.iter().any(|a| a == "-l" || a == "-b" || a == "-bn1"),
        "bat" => plain(args).first() != Some(&"cache"),
        "less" | "more" => !args.iter().any(|a| a.starts_with("+s") || a.starts_with('+') && a.contains(['!', '|'])),
        "plutil" => any(&["-p", "-lint"]) && !["-convert", "-replace", "-insert", "-remove", "-create"].iter().any(|t| starts(t)),
        "sips" => {
            args.iter().any(|a| a == "-g") && args.iter().all(|a| !a.starts_with('-') || matches!(a.as_str(), "-g" | "--getProperty" | "-1" | "--oneLine"))
        }
        "uniq" => files() < 2,
        "xxd" => !starts("-r") && files() < 2,
        "ipconfig" => !starts("set") && !["/release", "/renew", "/flushdns", "/registerdns", "/setclassid"].iter().any(|t| starts(t)),
        "certutil" => starts("-hashfile") || starts("/hashfile") || starts("-dump") || starts("/dump"),
        "attrib" => !args.iter().any(|a| a.starts_with(['+', '-'])),
        "arp" => !any(&["-s", "-d", "/s", "/d"]),
        "openfiles" => !starts("/disconnect") && !starts("/local"),
        "hostname" | "locale" => args.is_empty() || args.iter().all(|a| a.starts_with('-')),
        "tee-object" => starts("-variable"),
        "new-object" => calm_object(args),
        "clip" => false,
        _ => true,
    }
}

fn sub_reads(name: &str, args: &[String], subs: &str) -> bool {
    if name == "sqlite3" {
        return args.iter().any(|a| a == "-readonly");
    }
    let low: Vec<String> = args.iter().map(|a| a.to_lowercase()).collect();
    if matches!(name, "assoc" | "ftype") {
        return low.iter().all(|a| !a.contains('='));
    }
    if name == "cmdkey" {
        return low.iter().all(|a| a.trim_start_matches(['/', '-']).starts_with("list"));
    }
    if name == "wmic" {
        return low.iter().any(|a| a == "get" || a == "list")
            && !low.iter().any(|a| {
                matches!(a.as_str(), "call" | "delete" | "set" | "create") || a.starts_with("/node") || a.starts_with("/output") || a.starts_with("/append")
            });
    }
    if name == "net" {
        let first = low.first().map_or("", String::as_str);
        return subs.split('|').any(|x| x == first) || matches!(first, "user" | "localgroup" | "share" | "use" | "start" | "accounts") && low.len() == 1;
    }
    if name == "netsh" {
        return low.iter().any(|a| a == "show")
            && !low.iter().any(|a| matches!(a.as_str(), "set" | "add" | "delete" | "reset" | "-f" | "exec") || a == "key=clear");
    }
    let words: Vec<&str> = low.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let words = if words.is_empty() { low.iter().map(String::as_str).collect() } else { words };
    let two = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
    let hit = |w: &str| subs.split('|').any(|x| x == w);
    words.first().is_some_and(|w| hit(w)) || hit(&two) || low.first().is_some_and(|w| hit(w))
}

/// New-Object 가 해 없는 값을 만드는가. COM 과 네트워크 물건은 무엇이든 할 수 있다.
fn calm_object(args: &[String]) -> bool {
    let p = params(args);
    if p.get(&["comobject"]).is_some() {
        return false;
    }
    let ty = p.get(&["typename"]).or_else(|| p.pos.first().cloned()).unwrap_or_default().to_lowercase();
    let ty = ty.trim_start_matches("system.").trim_start_matches('[');
    [
        "collections.",
        "text.",
        "psobject",
        "object",
        "management.automation.psobject",
        "datetime",
        "timespan",
        "uri",
        "random",
        "version",
        "string",
        "io.stringreader",
        "io.memorystream",
        "globalization.",
        "drawing.size",
        "drawing.point",
    ]
    .iter()
    .any(|t| ty.starts_with(t))
}

#[cfg(test)]
#[test]
fn print_ranges_containing_semicolons_do_not_hide_sed_actions() {
    let args = |s: &str| vec!["-n".to_string(), s.to_string(), "script.sh".to_string()];
    assert!(sed_reads(&args("/^ *install)/,/^ *;;/p")));
    for s in ["/a;;b/,/end/w output", "/a;;b/p;w output", "/a;;b/p;e date", "/a;;b/p\ne date", "/a;;b/p;r private", "/a;;b/p;1e echo hi"] {
        assert!(!sed_reads(&args(s)), "{s}");
    }
    assert!(!sed_reads(&["-i".into(), "/a;;b/p".into(), "source".into()]));
    assert!(!sed_reads(&["-e".into(), "/a;;b/p".into(), "-e".into(), "w out".into()]));
}

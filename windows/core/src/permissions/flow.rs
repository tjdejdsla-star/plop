//! 파일 이름이 글이나 변수로 건너가 다른 프로그램이 여는 길들. 무엇이 비밀인지는 look.rs 가 정하고, 여기서는 가리킬 수 있는 글만 모은다.
use super::shell::{progs, Prog, Scan};
use regex::Regex;
use std::sync::LazyLock;

use progs::Names;

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

/// 따옴표로 감싼 끝 표시까지 한 덩어리여야 셸이 본문 속 명령을 실행하지 않는다.
pub fn quoted_doc(text: &str) -> Option<(&str, &str, &str)> {
    heredoc(text, true)
}

fn heredoc(text: &str, quoted_only: bool) -> Option<(&str, &str, &str)> {
    let (line, rest) = text.trim_end_matches('\n').split_once('\n')?;
    let (head, tail) = line.split_once("<<")?;
    let tail = tail.trim_matches([' ', '\t']);
    let (tag, after) = match tail.chars().next()? {
        mark @ ('\'' | '"') => tail.strip_prefix(mark)?.split_once(mark)?,
        // 따옴표가 없으면 셸의 치환이나 줄 잇기가 전혀 없는 본문만 글이다.
        _ if !quoted_only && !rest.contains(['$', '\x60', '\\']) => tail.split_at(tail.find([' ', '\t', '>']).unwrap_or(tail.len())),
        _ => return None,
    };
    let body = rest.strip_suffix(tag)?.strip_suffix('\n')?;
    let simple = tag.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'));
    if tag.is_empty() || tag.starts_with('-') || !simple || body.lines().any(|s| s.trim() == tag) {
        return None;
    }
    Some((head.trim_matches([' ', '\t']), after.trim_start_matches([' ', '\t']), body))
}

/// 글자 그대로인 출력 한 건의 목적지다. 빈 경로는 저장하지 않는 경우다.
/// 본문을 자르거나 길이에 따라 읽는 법을 바꾸면 뒤에 붙인 동작을 놓칠 수 있다.
pub fn note_target(text: &str) -> Option<&str> {
    static PY: LazyLock<Regex> = LazyLock::new(|| re(r"\A(?:/usr/bin/)?python3?(?:[ \t]+-I)?(?:[ \t]+-)?\z"));
    static INLINE: LazyLock<Regex> = LazyLock::new(|| re(r"\A(?:/usr/bin/)?python3?(?:[ \t]+-I)?[ \t]+-c[ \t]+"));
    let text = text.trim_start_matches([' ', '\t', '\n']);
    if let Some(prefix) = INLINE.find(text) {
        let (code, "") = argument(&text[prefix.end()..])? else { return None };
        return python_note(code);
    }
    if let Some((head, after, body)) = heredoc(text, false) {
        if after.is_empty() && PY.is_match(head) {
            return python_note(body);
        }
        let before = head.strip_prefix("/bin/").unwrap_or(head).strip_prefix("cat")?.trim_start_matches([' ', '\t']);
        return match (before, after) {
            ("", out) | (out, "") => output(out),
            _ => None,
        };
    }
    // printf의 서식은 고정한다. 본문이 서식이나 옵션이 되는 호출은 받지 않는다.
    static SAY: LazyLock<Regex> = LazyLock::new(|| re(r#"\A(?:(?:/bin/)?echo|(?:/usr/bin/)?printf[ \t]+(?:'%s(?:\\n)?'|"%s(?:\\n)?"|%s))[ \t]+"#));
    let prefix = SAY.find(text)?;
    let (body, tail) = argument(&text[prefix.end()..])?;
    if prefix.as_str().contains("echo") && body.starts_with('-') {
        return None;
    }
    output(tail)
}

fn argument(arg: &str) -> Option<(&str, &str)> {
    let mark = arg.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (body, tail) = arg.strip_prefix(mark)?.split_once(mark)?;
    if mark == '"' && body.contains(['$', '\x60', '\\']) {
        return None;
    }
    Some((body, tail.trim_start_matches([' ', '\t']).trim_end_matches([' ', '\t', '\n'])))
}

fn output(out: &str) -> Option<&str> {
    static BARE: LazyLock<Regex> = LazyLock::new(|| re(r"\A[\w./-]+\z"));
    if out.is_empty() {
        return Some("");
    }
    let raw = out.strip_prefix(">>").or_else(|| out.strip_prefix('>'))?.trim_start_matches([' ', '\t']);
    let name = match raw.chars().next()? {
        mark @ ('\'' | '"') => raw.strip_prefix(mark)?.strip_suffix(mark)?,
        _ if BARE.is_match(raw) => raw,
        _ => return None,
    };
    fixed_path(name).then_some(name)
}

fn fixed_path(name: &str) -> bool {
    static PATH: LazyLock<Regex> = LazyLock::new(|| re(r"\A[\w ./()\[\]@,+:-]+\z"));
    name.len() <= 4000 && name == name.trim() && !name.starts_with("//") && PATH.is_match(name)
}

/// 목적지를 알아낸 것만으로는 부족하다. 본문 검사를 생략하는 것은 출력과 일반 문서뿐이다.
pub fn document(name: &str) -> bool {
    static DOC: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\.(?:md|markdown|txt|html?|rst)\z"));
    name.is_empty() || DOC.is_match(name)
}

/// 첫 닫는 따옴표에서 멈춘다. 본문에 나온 경로나 다음 줄의 다른 호출을 합치지 않는다.
fn literal(value: &str) -> Option<(&str, &str)> {
    let value = value.strip_prefix(['r', 'R']).unwrap_or(value);
    let mark = ["'''", "\"\"\"", "'", "\""].into_iter().find(|m| value.starts_with(m))?;
    let body = &value[mark.len()..];
    let mut chars = body.char_indices();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' {
            chars.next()?;
        } else if mark.len() == 1 && ch == '\n' {
            return None;
        } else if body[i..].starts_with(mark) {
            return Some((&body[..i], &body[i + mark.len()..]));
        }
    }
    None
}

fn next(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches([' ', '\t']);
    if rest.is_empty() {
        return Some("");
    }
    Some(rest.strip_prefix([';', '\n'])?.trim_start())
}

fn path_call(code: &str) -> Option<(&str, &str)> {
    static PATH: LazyLock<Regex> = LazyLock::new(|| re(r"\A(?:pathlib\.)?Path\s*\(\s*"));
    let (path, rest) = literal(&code[PATH.find(code)?.end()..])?;
    Some((path, rest.trim_start().strip_prefix(')')?))
}

/// open은 쓰기만 허용한다. with 문에서는 그 파일에 한 번 쓰는지까지 확인한다.
fn open_call(code: &str) -> Option<(&str, &str)> {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| re(r"\A(with\s+)?open\s*\(\s*"));
    static MODE: LazyLock<Regex> = LazyLock::new(|| {
        re(concat!(r#"\A\s*,\s*(?:mode\s*=\s*)?(?:'[wax]t?'|"[wax]t?")"#, r#"(?:\s*,\s*encoding\s*=\s*(?i:'utf-?8'|"utf-?8"))?\s*,?\s*\)\s*"#,))
    });
    static AS: LazyLock<Regex> = LazyLock::new(|| re(r"\Aas\s+([a-zA-Z_]\w*)\s*:\s*"));
    static WRITE: LazyLock<Regex> = LazyLock::new(|| re(r"\A\s*\.\s*write\s*\(\s*"));
    let open = OPEN.captures(code)?;
    let (path, rest) = literal(&code[open[0].len()..])?;
    let mut rest = &rest[MODE.find(rest)?.end()..];
    if open.get(1).is_some() {
        let var = AS.captures(rest)?;
        rest = rest[var[0].len()..].strip_prefix(&var[1])?;
    }
    Some((path, &rest[WRITE.find(rest)?.end()..]))
}

/// 한 번 정한 경로와 본문만 따라간다. 다시 대입하거나 이름을 계산하면 일반 검사로 넘긴다.
pub fn python_note(body: &str) -> Option<&str> {
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| re(r"\A(?:from[ \t]+pathlib[ \t]+import[ \t]+Path|import[ \t]+pathlib)\b"));
    static SET: LazyLock<Regex> = LazyLock::new(|| re(r"\A([a-zA-Z_]\w*)\s*=\s*"));
    static PRINT: LazyLock<Regex> = LazyLock::new(|| re(r"\Aprint\s*\(\s*"));
    static END: LazyLock<Regex> = LazyLock::new(|| re(r#"\A\s*(?:,\s*encoding\s*=\s*(?i:'utf-?8'|"utf-?8"))?\s*,?\s*\)"#));
    if body.contains('\r') {
        return None;
    }
    let mut code = body.trim();
    while code.starts_with('#') {
        let (comment, rest) = code.split_once('\n')?;
        if comment.contains("coding") {
            return None;
        }
        code = rest.trim_start();
    }
    if let Some(import) = IMPORT.find(code) {
        code = next(&code[import.end()..])?;
    }
    let (mut out, mut text) = (None, None);
    while let Some(set) = SET.captures(code) {
        let name = set.get(1)?.as_str();
        let rhs = &code[set[0].len()..];
        if let Some((path, rest)) = path_call(rhs) {
            if out.is_some() || text == Some(name) {
                return None;
            }
            out = Some((name, path));
            code = next(rest)?;
        } else {
            if text.is_some() || out.is_some_and(|(var, _)| var == name) {
                return None;
            }
            text = Some(name);
            code = next(literal(rhs)?.1)?;
        }
    }
    if out.is_none() {
        if code.is_empty() && text.is_some() {
            return Some("");
        }
        if let Some(print) = PRINT.find(code) {
            return (after_text(&code[print.end()..], text)?.trim() == ")").then_some("");
        }
    }
    let (path, arg) = write_call(code, out)?;
    let tail = after_text(arg, text)?;
    let rest = next(&tail[END.find(tail)?.end()..])?;
    (fixed_path(path) && (rest.is_empty() || prints_path(rest, out))).then_some(path)
}

fn after_text<'a>(arg: &'a str, text: Option<&str>) -> Option<&'a str> {
    match text {
        Some(name) => arg.strip_prefix(name),
        None => literal(arg).map(|(_, rest)| rest),
    }
}

fn write_call<'a>(code: &'a str, out: Option<(&str, &'a str)>) -> Option<(&'a str, &'a str)> {
    static WRITE: LazyLock<Regex> = LazyLock::new(|| re(r"\A\s*\.\s*write_text\s*\(\s*"));
    let (path, rest) = if let Some((name, path)) = out {
        (path, code.strip_prefix(name)?)
    } else if let Some(call) = path_call(code) {
        call
    } else {
        return open_call(code);
    };
    Some((path, &rest[WRITE.find(rest)?.end()..]))
}

fn prints_path(code: &str, out: Option<(&str, &str)>) -> bool {
    static PRINT: LazyLock<Regex> = LazyLock::new(|| re(r"\Aprint\s*\(\s*(\w+)\s*\)\z"));
    out.is_some_and(|(name, _)| PRINT.captures(code).is_some_and(|c| &c[1] == name))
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
    if to.iter().any(|p| progs::has(PICKS, &p.name) || !texty(p) && (lone(text) || opens_input(p))) {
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

const OPEN_CALL: &str = concat!(
    r"(?:\b(?:open|Path|connect|expanduser|readFile|readFileSync|createReadStream|readTextFile|readfile|file_get_contents)",
    r"|\b(?:File|IO)\.(?:read|open|readlines|foreach))\s*\(\s*",
);

/// 한 줄 전체를 읽어 파일 이름으로 쓸 수 있다. 인쇄만 하거나 개수만 셀 때는 제외한다.
fn opens_input(p: &Prog) -> bool {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| re(OPEN_CALL));
    static INPUT: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:input\s*\(|stdin\b|gets\b|readFileSync\s*\(\s*0\b)"));
    progs::has(progs::CODERS, &p.name) && p.args.iter().any(|a| INPUT.is_match(a) && OPEN.is_match(a))
}

/// 코드가 이름을 적어 여는 파일들.
pub fn opened(text: &str) -> impl Iterator<Item = &str> {
    const VALUE: &str = r#"[rRbBuUfF]{0,2}["'`]{1,3}([^"'`\n]+)["'`]"#;
    static OPEN: LazyLock<Regex> = LazyLock::new(|| re(&format!("{OPEN_CALL}{VALUE}")));
    static VAR: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{OPEN_CALL}(\w+)\s*[,)]")));
    static SET: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"\b(\w+)\s*=\s*{VALUE}")));
    static DOT: LazyLock<Regex> = LazyLock::new(|| re(r#"(?m)^\s*\.(?:read|import|open|restore)\s+["']?([^"'\n]+)"#));
    static CONFIG: LazyLock<Regex> = LazyLock::new(|| re(r#"\bfile://([^\s"']+)"#));
    // 경로에 파일 이름을 이어 붙인 뒤 바로 읽는 경우. 글 속에 이름만 나온 것은 세지 않는다.
    static PATH_READ: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?:/|\bjoinpath\s*\()\s*[rRbBuUfF]{0,2}["']([^"'\n]+)["']\s*\)+\s*\.(?:read_text|read_bytes|open)\s*\("#));
    // 변수에 담은 글은 그 변수를 파일 이름으로 넘겼을 때만 검사한다.
    let vars: std::collections::BTreeSet<_> = VAR.captures_iter(text).filter_map(|c| c.get(1).map(|m| m.as_str())).collect();
    let held = SET.captures_iter(text).filter(move |c| vars.contains(&c[1])).filter_map(|c| c.get(2).map(|m| m.as_str()));
    let direct = [&*OPEN, &DOT, &CONFIG, &PATH_READ].into_iter().flat_map(move |r| r.captures_iter(text));
    direct.filter_map(|c| c.get(1).map(|m| m.as_str().trim())).chain(held)
}

/// awk 와 sed 의 글 속에 적혀, 그 프로그램이 여는 파일들.
pub fn scripted(p: &Prog) -> Vec<String> {
    static READS: LazyLock<Regex> = LazyLock::new(|| re(r#"\bgetline\b|\bsystem\s*\(|\|\s*""#));
    static SAID: LazyLock<Regex> = LazyLock::new(|| re(r#""([^"\n]+)""#));
    static FILE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)(?:^|[;{}\s\d$/])[rR]\s*([^\r\n;}]+)"));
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

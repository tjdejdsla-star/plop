//! cmd.exe 명령 읽기. 이름에 인자를 붙여 적거나(del/q), ^ 를 끼우거나(d^el), 변수로 이름을 만드는 것까지 본다.
use super::{add, literal, read as scan_in, No, Read, Scan, Shell};

/// cmd 안에 든 명령(이름 뒤에 바로 / 나 . 이 붙어도 된다)
const INNER: &[&str] = &[
    "del", "erase", "rd", "rmdir", "move", "ren", "rename", "copy", "md", "mkdir", "dir", "type", "echo", "cd", "chdir", "set", "call", "start", "if", "for",
    "goto", "exit", "pushd", "popd", "cls", "title", "ver", "vol", "date", "time", "assoc", "ftype", "mklink", "path", "prompt", "rem", "shift", "setlocal",
    "endlocal", "pause", "break", "color", "verify",
];

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Op(&'static str),
}

/// 읽는 중인 낱말과 이미 가른 것
#[derive(Default)]
struct Lex {
    out: Vec<Tok>,
    cur: String,
    has: bool, // 빈 따옴표("")도 낱말이라 글자 수로는 알 수 없다
}
impl Lex {
    fn put(&mut self, c: char) {
        self.cur.push(c);
        self.has = true;
    }
    fn flush(&mut self) {
        if std::mem::take(&mut self.has) {
            self.out.push(Tok::Word(std::mem::take(&mut self.cur)));
        }
    }
    fn op(&mut self, t: &'static str) {
        self.flush();
        self.out.push(Tok::Op(t));
    }
    /// 파일로 돌리기(>, >>, <, 2>&1). 더 건너뛸 글자 수를 돌려준다
    fn redirect(&mut self, c: char, next: char) -> usize {
        if self.cur.len() == 1 && self.cur.as_bytes()[0].is_ascii_digit() {
            self.cur.clear(); // 2> 의 2 는 낱말이 아니다
            self.has = false;
        }
        self.flush();
        if next == '&' {
            return 2;
        }
        self.out.push(Tok::Op(if c == '>' { ">" } else { "<" }));
        usize::from(next == '>')
    }
}

fn tokens(text: &str) -> Read<Vec<Tok>> {
    let s: Vec<char> = text.chars().collect();
    let (mut lex, mut quoted, mut i) = (Lex::default(), false, 0);
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied().unwrap_or('\0');
        match c {
            '"' => {
                quoted = !quoted;
                lex.has = true;
            }
            _ if quoted => lex.cur.push(c),
            '^' => {
                if next != '\n' && next != '\0' {
                    lex.put(next);
                }
                i += 1;
            }
            '\n' => lex.op("&"),
            '\r' => {}
            '&' | '|' => {
                lex.op(if c == '|' && next != '|' { "|" } else { "&" });
                i += usize::from(next == c);
            }
            '(' => lex.op("("),
            ')' => lex.op(")"),
            '<' | '>' => i += lex.redirect(c, next),
            '=' if lex.has => lex.cur.push(c), // set 이름=값 을 알아보게 남긴다
            // cmd 는 쉼표, 쌍반점, 등호도 빈칸으로 본다
            ' ' | '\t' | ',' | ';' | '=' => lex.flush(),
            _ => lex.put(c),
        }
        i += 1;
    }
    if quoted {
        return Err(No);
    }
    lex.flush();
    Ok(lex.out)
}

pub fn read(text: &str, depth: u8, out: &mut Scan) -> Read<()> {
    // 바깥 따옴표로 통째로 싼 것(cmd /c "…")은 벗긴다
    let t = text.trim();
    let t = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')).filter(|x| !x.contains('"')).unwrap_or(t);
    let toks = tokens(t)?;
    let mut words: Vec<String> = vec![];
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::Op(">") => {
                let Some(Tok::Word(w)) = toks.get(i + 1) else { return Err(No) };
                out.write(w, depth);
                i += 1;
            }
            Tok::Op("<") => {
                // 받아 읽는 파일도 이 명령이 여는 것이다
                if let Some(Tok::Word(w)) = toks.get(i + 1) {
                    out.words.push(w.clone());
                    out.take(w, &words, depth);
                }
                i += 1;
            }
            Tok::Op("(") if words.first().is_some_and(|w| w.trim_start_matches('@').eq_ignore_ascii_case("for")) => {
                // for %i in (…) do …: 괄호 속은 값이다. /f 면 명령일 수도 있다
                let end = toks[i..].iter().position(|t| *t == Tok::Op(")")).ok_or(No)? + i;
                let inner: Vec<&str> = toks[i + 1..end].iter().filter_map(|t| if let Tok::Word(w) = t { Some(w.as_str()) } else { None }).collect();
                out.words.extend(inner.iter().map(|w| w.to_string()));
                if words.iter().any(|w| w.eq_ignore_ascii_case("/f")) {
                    let line = inner.join(" ");
                    if line.starts_with(['\'', '`']) {
                        scan_in(Shell::Cmd, line.trim_matches(['\'', '`']), depth + 1, out)?;
                    }
                }
                i = end;
            }
            Tok::Op(_) => line(std::mem::take(&mut words), depth, out)?,
            Tok::Word(w) => {
                out.words.push(w.clone());
                words.push(w.clone());
            }
        }
        i += 1;
    }
    line(words, depth, out)
}

/// 붙여 적은 이름을 나눈다: del/q → del, /q · cd.. → cd, .. · echo.글 → echo
fn split_head(w: &str) -> (String, Option<String>) {
    let low = w.to_lowercase();
    for n in INNER {
        if let Some(rest) = low.strip_prefix(n) {
            if rest.starts_with(['/', '\\', '.', ',', ';', '=', '+', '[', ']', ':']) && !rest.starts_with(".exe") {
                return (n.to_string(), Some(w[n.len()..].to_string()));
            }
        }
    }
    (w.to_string(), None)
}

fn line(words: Vec<String>, depth: u8, out: &mut Scan) -> Read<()> {
    let Some(first) = words.first() else { return Ok(()) };
    let (head, glued) = split_head(first.trim_start_matches('@'));
    if head.is_empty() {
        return if words.len() > 1 { line(words[1..].to_vec(), depth, out) } else { Ok(()) };
    }
    if !literal(&head) {
        return Err(No); // 이름이 변수다
    }
    let mut args: Vec<String> = glued.into_iter().collect();
    args.extend(words[1..].iter().cloned());
    let rest = |k: usize| args.get(k..).map(<[String]>::to_vec).unwrap_or_default();
    match super::base(&head).as_str() {
        "rem" | "goto" | "title" | "color" | "prompt" | "setlocal" | "endlocal" | "shift" | "pause" => Ok(()),
        h if h.starts_with(':') => Ok(()), // 이름표
        "if" => condition(&args, depth, out),
        "else" | "do" => line(rest(0), depth, out),
        "for" => {
            let at = args.iter().position(|a| a.eq_ignore_ascii_case("do")).ok_or(No)?;
            line(rest(at + 1), depth, out)
        }
        "call" => {
            if args.first().is_some_and(|a| a.starts_with(':')) {
                return Ok(());
            }
            line(rest(0), depth, out)
        }
        "set" => {
            let t = args.join(" ");
            if args.first().is_some_and(|a| a.starts_with('/')) {
                out.tainted.insert(t.split('=').next().unwrap_or("").rsplit(' ').next().unwrap_or("").to_string());
            } else if let Some((n, v)) = t.split_once('=') {
                out.shifty |= super::shifts(n.trim());
                if literal(v) { &mut out.known } else { &mut out.tainted }.insert(n.trim().to_string());
            }
            Ok(())
        }
        "path" if !args.is_empty() => {
            out.shifty = true;
            Ok(())
        }
        "start" => start(&args, depth, out),
        "echo" => {
            out.progs.push(super::Prog { name: "echo".into(), args, head, deep: depth > 0, handed: false });
            Ok(())
        }
        "date" | "time" if !args.iter().any(|a| a.eq_ignore_ascii_case("/t")) && !args.is_empty() => {
            out.progs.push(super::Prog::act("set-date", depth));
            Ok(())
        }
        _ => {
            let mut all = vec![head];
            all.extend(args);
            add(out, &all, depth)
        }
    }
}

/// if [/i] [not] exist 길 | defined 이름 | errorlevel n | a==b | a 견줌 b  뒤의 명령
fn condition(args: &[String], depth: u8, out: &mut Scan) -> Read<()> {
    let mut k = 0;
    while args.get(k).is_some_and(|a| a.eq_ignore_ascii_case("/i") || a.eq_ignore_ascii_case("not")) {
        k += 1;
    }
    let a = args.get(k).ok_or(No)?.to_lowercase();
    k += match a.as_str() {
        "exist" | "defined" | "errorlevel" | "cmdextversion" => 2,
        _ if a.contains("==") && !a.ends_with("==") => 1,
        _ if a.contains("==") => 2,
        _ if args.get(k + 1).is_some_and(|o| matches!(o.to_lowercase().as_str(), "equ" | "neq" | "lss" | "leq" | "gtr" | "geq")) => 3,
        _ if args.get(k + 1).is_some_and(|o| o.starts_with("==")) => 3,
        _ => return Err(No),
    };
    let rest = args.get(k..).unwrap_or(&[]).to_vec();
    let mut parts = rest.split(|w| w.eq_ignore_ascii_case("else"));
    parts.try_for_each(|p| line(p.to_vec(), depth, out))
}

/// start ["제목"] [/wait /b …] 프로그램 인자
fn start(args: &[String], depth: u8, out: &mut Scan) -> Read<()> {
    let mut k = 0;
    while k < args.len() {
        let a = args[k].to_lowercase();
        if a == "/d" || a == "/node" || a == "/affinity" {
            k += 2;
        } else if a.starts_with('/') || a.is_empty() {
            k += 1;
        } else {
            break;
        }
    }
    out.progs.push(super::Prog { name: "start-process".into(), args: args.to_vec(), head: "start".into(), deep: depth > 0, handed: false });
    let rest = args.get(k..).unwrap_or(&[]);
    // 제목인지 프로그램인지 갈리므로 둘 다 본다
    for from in 0..rest.len().min(2) {
        let name = super::base(&rest[from]);
        if from == 0 && !literal(&rest[0]) {
            return Err(No);
        }
        if from == 0 && !super::progs::known(&name) && rest.len() > 1 {
            continue;
        }
        if super::progs::known(&name) || from == 1 && literal(&rest[1]) && !rest[1].starts_with('/') {
            return add(out, &rest[from..], depth + 1);
        }
    }
    Ok(())
}

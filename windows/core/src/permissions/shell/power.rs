//! PowerShell 명령 읽기. 명령 자리(문장 머리, | 뒤, { } 와 ( ) 속)의 이름을 모두 모으고,
//! .NET 부르기는 해가 없다고 아는 것만 지나가게 한다. 나머지는 "모르는 명령" 이다.
use super::alias::ALIAS;
use super::dotnet::dotnet;
use super::{add, read as scan_in, No, Read, Scan, Shell, JOIN};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    /// 낱말. bare 는 따옴표로 시작하지 않은 것
    Word { s: String, bare: bool },
    /// ; | & , > >> < =
    Op(&'static str),
}

const CONTROL: &[&str] = &[
    "if", "elseif", "else", "while", "until", "do", "for", "foreach", "switch", "try", "catch", "finally", "begin", "process", "end", "param", "in", "default",
    "parallel", "sequence",
];
const JUMPS: &[&str] = &["return", "throw", "exit", "break", "continue"];
/// 이름을 새로 만들거나 바깥 것을 끌어와 뒤의 이름을 믿을 수 없게 하는 말
const SHIFTY: &[&str] =
    &["function", "filter", "class", "enum", "using", "workflow", "configuration", "data", "trap", "dynamicparam", "inlinescript", "hidden", "static"];

/// 이름을 바꾸거나 글을 코드로 돌리는 명령. 무엇을 하는지 미리 알 수 없다.
const DARK: &[&str] = &[
    "invoke-expression",
    "set-alias",
    "new-alias",
    "import-alias",
    "invoke-history",
    "import-module",
    "new-module",
    "add-type",
    "invoke-wmimethod",
    "invoke-cimmethod",
    "register-wmievent",
    "register-cimindicationevent",
    "register-objectevent",
    "register-engineevent",
    "set-psbreakpoint",
    "trace-command",
    "import-pssession",
    "update-typedata",
    "update-formatdata",
    "invoke-item",
];

struct Lex<'a> {
    s: &'a [char],
    i: usize,
    out: Vec<Tok>,
    subs: Vec<String>,
    /// 따옴표 속과 주석을 뺀 글(.NET 부르기를 찾을 때 본다)
    bare: String,
}

fn word_end(c: char) -> bool {
    c.is_whitespace() || matches!(c, ';' | '|' | '&' | ',' | '(' | ')' | '{' | '}' | '<' | '>' | '\0')
}

impl Lex<'_> {
    fn at(&self, k: usize) -> char {
        self.s.get(self.i + k).copied().unwrap_or('\0')
    }

    /// 여는 괄호 바로 뒤(from)에서 짝이 되는 자리. 따옴표와 주석을 건너뛴다.
    fn close(&self, from: usize, open: char, shut: char) -> Read<usize> {
        let (mut depth, mut i) = (1, from);
        while let Some(&c) = self.s.get(i) {
            match c {
                '`' => i += 1,
                '\'' | '‘' | '’' | '"' | '“' | '”' => i = self.string_end(i)?,
                '#' if i == 0 || word_end(self.s[i - 1]) => {
                    while self.s.get(i + 1).is_some_and(|c| *c != '\n') {
                        i += 1;
                    }
                }
                c if c == open => depth += 1,
                c if c == shut => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(i);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        Err(No)
    }

    /// i 에서 시작하는 따옴표 글이 끝나는 자리.
    fn string_end(&self, i: usize) -> Read<usize> {
        let single = matches!(self.s[i], '\'' | '‘' | '’');
        if i > 0 && self.s[i - 1] == '@' && self.s.get(i + 1).is_some_and(|c| *c == '\n' || *c == '\r') {
            let mark = if single { "\n'@" } else { "\n\"@" };
            let rest: String = self.s[i..].iter().collect();
            let at = rest.find(mark).ok_or(No)?;
            return Ok(i + rest[..at].chars().count() + 2);
        }
        let shut = |c: char| if single { matches!(c, '\'' | '‘' | '’') } else { matches!(c, '"' | '“' | '”') };
        let mut j = i + 1;
        while let Some(&c) = self.s.get(j) {
            if !single && c == '`' {
                j += 2;
            } else if !single && c == '$' && self.s.get(j + 1) == Some(&'(') {
                j = self.close(j + 2, '(', ')')? + 1;
            } else if shut(c) {
                if self.s.get(j + 1).is_some_and(|c| shut(*c)) {
                    j += 2;
                } else {
                    return Ok(j);
                }
            } else {
                j += 1;
            }
        }
        Err(No)
    }

    /// 따옴표 글의 값. $( ) 는 따로 모으고 자리에 $() 를 남긴다.
    fn string(&mut self) -> Read<String> {
        let (from, end) = (self.i, self.string_end(self.i)?);
        let single = matches!(self.s[from], '\'' | '‘' | '’');
        let here = from > 0 && self.s[from - 1] == '@' && self.s.get(from + 1).is_some_and(|c| *c == '\n' || *c == '\r');
        let body = &self.s[from + 1..if here { end - 1 } else { end }];
        self.i = end + 1;
        let mut out = String::new();
        let mut k = 0;
        while let Some(&c) = body.get(k) {
            if single {
                out.push(c);
                k += if c == '\'' && !here && body.get(k + 1) == Some(&'\'') { 2 } else { 1 };
            } else if c == '`' {
                match body.get(k + 1) {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('0') => out.push('\0'),
                    Some(c) => out.push(*c),
                    None => {}
                }
                k += 2;
            } else if c == '$' && body.get(k + 1) == Some(&'(') {
                let sub = Lex { s: body, i: 0, out: vec![], subs: vec![], bare: String::new() };
                let j = sub.close(k + 2, '(', ')')?;
                self.subs.push(body[k + 2..j].iter().collect());
                out.push_str("$()");
                k = j + 1;
            } else {
                out.push(c);
                k += if c == '"' && body.get(k + 1) == Some(&'"') { 2 } else { 1 };
            }
        }
        Ok(out)
    }

    /// 낱말 하나. 붙어 있는 따옴표 글과 ( ), { } 는 이어 붙인다.
    fn word(&mut self, first: bool) -> Read<()> {
        let bare = !matches!(self.at(0), '\'' | '"' | '‘' | '’' | '“' | '”');
        let mut s = String::new();
        while self.i < self.s.len() {
            let c = self.at(0);
            match c {
                '`' if self.at(1) == '\n' => break,
                '`' => {
                    s.push(self.at(1));
                    self.bare.push(self.at(1));
                    self.i += 2;
                }
                '\'' | '"' | '‘' | '’' | '“' | '”' => {
                    self.bare.push('"');
                    s.push_str(&self.string()?);
                    self.bare.push('"');
                }
                '@' if matches!(self.at(1), '\'' | '"') && s.is_empty() => {
                    self.i += 1;
                    self.bare.push('"');
                    s.push_str(&self.string()?);
                    self.bare.push('"');
                }
                '$' if self.at(1) == '{' => {
                    let j = self.close(self.i + 2, '{', '}')?;
                    s.extend(&self.s[self.i..=j]);
                    self.bare.push_str("$v");
                    self.i = j + 1;
                }
                '(' | '{' => {
                    let (open, shut, mark) = if c == '(' { ('(', ')', "$()") } else { ('{', '}', "{}") };
                    let j = self.close(self.i + 1, open, shut)?;
                    let table = c == '{' && s.ends_with('@');
                    let inner: String = self.s[self.i + 1..j].iter().collect();
                    self.subs.push(if table { hash(&inner) } else { inner });
                    // $( 와 @( 의 앞 글자는 표시에 이미 들어 있다
                    if s.ends_with(['$', '@']) {
                        s.pop();
                    }
                    s.push_str(mark);
                    self.bare.push_str(mark);
                    self.i = j + 1;
                }
                '=' if first && !s.is_empty() => break,
                ')' | '}' => return Err(No),
                c if word_end(c) => break,
                '+' | '-' | '*' | '/' | '%' if first && s.starts_with('$') && self.at(1) == '=' => break,
                c => {
                    s.push(c);
                    self.bare.push(c);
                    self.i += 1;
                }
            }
        }
        self.bare.push(' ');
        self.out.push(Tok::Word { s, bare });
        Ok(())
    }

    fn op(&mut self, t: &'static str) {
        self.out.push(Tok::Op(t));
        self.bare.push(if t == "," { ',' } else { '\n' });
    }

    fn run(&mut self) -> Read<()> {
        // 문장의 머리인가: 변수 넣기($x = …)는 머리에서만 = 를 가른다
        let mut head = true;
        while self.i < self.s.len() {
            let c = self.at(0);
            match c {
                '`' if self.at(1) == '\n' => self.i += 2,
                '`' if self.at(1) == '\r' && self.at(2) == '\n' => self.i += 3,
                '\n' | ';' => {
                    self.op(";");
                    self.i += 1;
                    head = true;
                }
                c if c.is_whitespace() => self.i += 1,
                '#' => {
                    while self.i < self.s.len() && self.at(0) != '\n' {
                        self.i += 1;
                    }
                }
                '<' if self.at(1) == '#' => {
                    let rest: String = self.s[self.i..].iter().collect();
                    let at = rest.find("#>").ok_or(No)?;
                    self.i += rest[..at].chars().count() + 2;
                }
                '|' | '&' => {
                    let twice = self.at(1) == c;
                    self.op(match (c, twice) {
                        ('|', false) => "|",
                        ('&', false) => "&",
                        _ => "&&",
                    });
                    self.i += if twice { 2 } else { 1 };
                    head = true;
                }
                ',' => {
                    self.op(",");
                    self.i += 1;
                }
                '=' if head => {
                    self.op("=");
                    self.i += 1;
                }
                '+' | '-' | '*' | '/' | '%' if head && self.at(1) == '=' => {
                    self.op("=");
                    self.i += 2;
                }
                '>' | '<' => self.redirect()?,
                c if (c.is_ascii_digit() || c == '*') && self.at(1) == '>' => {
                    self.i += 1;
                    self.redirect()?;
                }
                _ => {
                    self.word(head)?;
                    // 변수나 [형] 뒤에는 아직 = 가 올 수 있다
                    let more = matches!(self.out.last(), Some(Tok::Word { s, bare: true }) if s.starts_with(['$', '[']) && s != "$()");
                    head = head && more;
                }
            }
        }
        Ok(())
    }

    fn redirect(&mut self) -> Read<()> {
        if self.at(0) == '<' {
            return Err(No);
        }
        if self.at(1) == '&' {
            self.i += 2;
            while self.at(0).is_ascii_digit() {
                self.i += 1;
            }
            return Ok(());
        }
        self.i += if self.at(1) == '>' { 2 } else { 1 };
        self.op(">");
        Ok(())
    }
}

/// @{ a = 1; b = 2 } 의 이름을 떼고 값만 남긴다.
fn hash(inner: &str) -> String {
    static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)(^|;)\s*(?:[\w-]+|'[^']*'|"[^"$]*")\s*="#).unwrap());
    KEY.replace_all(inner, "$1 $$_ =").into_owned()
}

pub fn read(text: &str, depth: u8, out: &mut Scan) -> Read<()> {
    // 목록.ForEach('Delete') 는 이름만 주어 부르는 길이라 무엇을 하는지 여기서 알 수 없다
    static BY_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.\s*(?:foreach|where)\s*\(\s*[^{\s]").unwrap());
    if BY_NAME.is_match(text) {
        return Err(No);
    }
    let chars: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    let mut lex = Lex { s: &chars, i: 0, out: vec![], subs: vec![], bare: String::new() };
    lex.run()?;
    dotnet(&lex.bare, depth, out)?;
    let (toks, subs) = (lex.out, lex.subs);
    let mut i = 0;
    while i < toks.len() {
        let end = toks[i..].iter().position(|t| matches!(t, Tok::Op(";" | "|" | "&&" | "&"))).map_or(toks.len(), |p| p + i);
        if end == i {
            // 문장 머리의 & 는 "부르기" 다: & 'prog.exe' 인자
            i += 1;
            continue;
        }
        let called = i > 0 && toks[i - 1] == Tok::Op("&") && (i == 1 || matches!(toks[i - 2], Tok::Op(_)));
        statement(&toks[i..end], called, depth, out)?;
        i = end + 1;
    }
    for s in subs.iter().filter(|s| !s.trim().is_empty()) {
        scan_in(Shell::Power, s, depth + 1, out)?;
    }
    Ok(())
}

/// $이름, ${이름}, $env:이름 에서 이름만.
fn var_name(s: &str) -> String {
    let t = s.trim_start_matches('$').trim_start_matches('{').trim_end_matches('}');
    let t = t.rsplit_once(']').map_or(t, |(_, v)| v.trim_start_matches('$'));
    t.split(['.', '[']).next().unwrap_or(t).to_string()
}

fn note_var(name: &str, value: &[Tok], out: &mut Scan) {
    if let Some(env) = name.to_lowercase().strip_prefix("env:") {
        out.shifty |= super::shifts(env);
    }
    let fixed =
        !value.is_empty() && value.iter().all(|t| matches!(t, Tok::Op(",")) || matches!(t, Tok::Word { s, .. } if super::literal(s) && !s.contains("{}")));
    if matches!(name.to_ascii_lowercase().as_str(), "home" | "pshome" | "psdefaultparametervalues" | "executioncontext" | "pscommandpath" | "psscriptroot") {
        out.shifty = true;
    }
    if fixed { &mut out.known } else { &mut out.tainted }.insert(name.to_string());
}

fn statement(toks: &[Tok], called: bool, depth: u8, out: &mut Scan) -> Read<()> {
    let mut toks = toks;
    // 변수에 넣기: [형]$x = 문장. 오른쪽은 다시 문장으로 읽는다
    while let Some(at) = toks.iter().position(|t| *t == Tok::Op("=")) {
        for t in &toks[..at] {
            if let Tok::Word { s, .. } = t {
                if s.contains('$') && s != "$_" {
                    note_var(&var_name(s), &toks[at + 1..], out);
                }
            }
        }
        toks = &toks[at + 1..];
    }
    let Some(first) = toks.first() else { return Ok(()) };
    let Tok::Word { s: head, bare } = first else {
        return if matches!(first, Tok::Op(">")) { redirects(toks, depth, out).map(|_| ()) } else { Ok(()) };
    };
    let low = head.to_lowercase();
    if called {
        return command(toks, head, depth, out);
    }
    if !bare {
        redirects(toks, depth, out)?;
        return Ok(()); // 따옴표 글로 시작하면 값이다
    }
    if SHIFTY.contains(&low.as_str()) {
        return Err(No);
    }
    if low == "$()" || low == "{}" {
        redirects(toks, depth, out)?;
        return Ok(());
    }
    // if$() , else{} 처럼 붙은 것과 띄어 쓴 것을 함께 본다
    let word = low.trim_end_matches("{}").trim_end_matches("$()");
    let block = toks.iter().skip(1).any(|t| matches!(t, Tok::Word { s, .. } if s.ends_with("$()") || s.ends_with("{}"))) || word != low;
    if CONTROL.contains(&word) && (word != "foreach" || !low.ends_with("{}")) && (block || word == "in" || word == "else") {
        return Ok(());
    }
    if JUMPS.contains(&low.as_str()) {
        return if toks.len() > 1 { statement(&toks[1..], false, depth, out) } else { Ok(()) };
    }
    if low.starts_with(['$', '[', '@', '-', '!', '+', '(', ':'])
        || low.starts_with(|c: char| c.is_ascii_digit()) && !low.contains(['\\', '/']) && low.parse::<f64>().is_ok()
    {
        redirects(toks, depth, out)?;
        return Ok(());
    }
    command(toks, head, depth, out)
}

/// > 뒤의 자리를 적고, 나머지 낱말을 인자로 묶는다(a, b, c 는 한 인자).
fn redirects(toks: &[Tok], depth: u8, out: &mut Scan) -> Read<Vec<String>> {
    let (mut args, mut i, mut glue): (Vec<String>, usize, bool) = (vec![], 0, false);
    while i < toks.len() {
        match &toks[i] {
            Tok::Op(">") => {
                let Some(Tok::Word { s, .. }) = toks.get(i + 1) else { return Err(No) };
                out.write(s, depth);
                i += 2;
                continue;
            }
            Tok::Op(",") => glue = !args.is_empty(),
            Tok::Op(_) => {}
            Tok::Word { s, .. } => {
                out.words.push(s.clone());
                match args.last_mut().filter(|_| glue) {
                    Some(last) => {
                        last.push(JOIN);
                        last.push_str(s);
                    }
                    None => args.push(s.clone()),
                }
                glue = false;
            }
        }
        i += 1;
    }
    Ok(args)
}

fn command(toks: &[Tok], head: &str, depth: u8, out: &mut Scan) -> Read<()> {
    let args = redirects(toks, depth, out)?;
    let args = args.get(1..).unwrap_or(&[]).to_vec();
    if head == "{}" {
        return Ok(()); // & { … } 의 속은 따로 읽는다
    }
    if head.contains('$') {
        return Err(No);
    }
    if head == "." {
        // 점으로 부르기: 그 파일을 지금 자리에서 돌린다
        let file = args.first().ok_or(No)?;
        if file == "{}" {
            return Ok(());
        }
        if file.contains('$') {
            return Err(No);
        }
        out.shifty = true;
        return add(out, &args, depth);
    }
    let name = super::base(head);
    let full = ALIAS.iter().find(|(a, _)| *a == name && !head.contains(['.', '/', '\\'])).map_or(name.as_str(), |(_, f)| f);
    if DARK.contains(&full) {
        return Err(No);
    }
    let full = service_or_content(full, &args);
    // % Delete, ForEach-Object -MemberName Kill 처럼 이름만 주어 부르는 길
    if full == "foreach-object" {
        for a in args.iter().filter(|a| !a.starts_with('-') && *a != "{}") {
            dotnet(&format!("x.{a}$()"), depth, out)?;
        }
    }
    if matches!(full, "set-variable" | "new-variable") {
        for a in &args {
            out.tainted.insert(a.trim_start_matches('$').to_string());
        }
    }
    if full == "set-item" && args.iter().any(|a| ["alias:", "function:"].iter().any(|p| a.to_lowercase().starts_with(p))) {
        return Err(No);
    }
    if full == "start-process" {
        return started(out, &args, depth);
    }
    if full != name {
        out.progs.push(super::Prog { name: full.to_string(), args, head: head.to_string(), deep: depth > 0 });
        return Ok(());
    }
    let mut words = vec![head.to_string()];
    words.extend(args);
    add(out, &words, depth)
}

/// sc 는 PowerShell 5 에서 Set-Content, 7 에서 서비스 다루기(sc.exe)다.
fn service_or_content<'a>(name: &'a str, args: &[String]) -> &'a str {
    const SERVICE: &[&str] = &["create", "delete", "config", "stop", "start", "query", "failure", "sdset", "pause", "continue", "queryex", "qc"];
    match name {
        "sc" if args.first().is_some_and(|a| SERVICE.contains(&a.to_lowercase().as_str())) => "sc",
        "sc" => "set-content",
        n => n,
    }
}

/// Start-Process 프로그램 -ArgumentList … : 띄우는 프로그램의 속도 읽는다.
fn started(out: &mut Scan, args: &[String], depth: u8) -> Read<()> {
    let p = super::progs::params(args);
    out.progs.push(super::Prog { name: "start-process".into(), args: args.to_vec(), head: "start-process".into(), deep: depth > 0 });
    let file = p.get(&["filepath"]).or_else(|| p.pos.first().cloned()).ok_or(No)?;
    if file.contains('$') {
        return Err(No);
    }
    let rest = p.get(&["argumentlist", "args"]).or_else(|| p.pos.get(1).cloned()).unwrap_or_default();
    let name = super::base(&file);
    let shell = super::progs::SHELLS.has(&name) || matches!(name.as_str(), "powershell" | "pwsh" | "cmd" | "wsl") || super::progs::CODERS.has(&name);
    if shell || super::progs::known(&name) {
        if rest.contains('$') {
            return Err(No);
        }
        let mut words = vec![file];
        words.extend(rest.split(JOIN).flat_map(|a| a.split_whitespace()).map(str::to_string));
        return add(out, &words, depth + 1);
    }
    Ok(())
}

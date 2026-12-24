//! bash(윈도우의 Git Bash 포함) 명령 읽기.
use super::progs::{CODERS, SHELLS};
use super::{add, literal, read as scan_in, No, Prog, Read, Scan, Shell};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Op(&'static str),
}

/// Mac 의 AI 는 명령을 사용자의 zsh 에서 돌린다. bash 와 다르게 읽는 자리만 따로 본다.
const ZSH: bool = cfg!(target_os = "macos");
const SETTERS: &[&str] = &["read", "mapfile", "readarray", "getopts", "export", "local", "declare", "typeset", "readonly", "printf", "let"];
const KEYWORDS: &[&str] = &["if", "then", "else", "elif", "fi", "while", "until", "do", "done", "!", "{", "}", "time"];

struct Lex<'a> {
    s: &'a [char],
    i: usize,
    out: Vec<Tok>,
    cur: String,
    has: bool,
    subs: Vec<String>,
    /// 이어지는 줄에서 건너뛸 heredoc 의 끝 표시와, 그 글을 bash 가 펼치는지
    pending: Vec<(String, bool)>,
    /// heredoc 의 글에 다른 명령의 결과가 섞여 들어가는가
    mixed: bool,
}

impl<'a> Lex<'a> {
    fn new(s: &'a [char]) -> Self {
        Lex { s, i: 0, out: vec![], cur: String::new(), has: false, subs: vec![], pending: vec![], mixed: false }
    }
    fn at(&self, k: usize) -> char {
        self.s.get(self.i + k).copied().unwrap_or('\0')
    }
    fn starts(&self, t: &str) -> bool {
        t.chars().enumerate().all(|(k, c)| self.at(k) == c)
    }
    fn flush(&mut self) {
        if self.has {
            self.out.push(Tok::Word(std::mem::take(&mut self.cur)));
        }
        self.cur.clear();
        self.has = false;
    }
    fn find(&self, from: usize, c: char) -> Read<usize> {
        self.s.get(from..).and_then(|t| t.iter().position(|x| *x == c)).map(|p| p + from).ok_or(No)
    }
    fn text(&self, a: usize, b: usize) -> String {
        self.s[a..b].iter().collect()
    }

    /// from 이 여는 괄호 바로 뒤일 때 짝이 되는 닫는 괄호의 자리.
    fn close(&self, from: usize, open: char, shut: char) -> Read<usize> {
        let (mut depth, mut i) = (1, from);
        while let Some(&c) = self.s.get(i) {
            match c {
                '\\' => i += 1,
                '\'' => i = self.find(i + 1, '\'')?,
                '"' => {
                    i += 1;
                    while self.s.get(i).is_some_and(|c| *c != '"') {
                        i += if self.s[i] == '\\' { 2 } else { 1 };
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

    /// $( ), ` `, <( ) 속의 명령을 따로 모은다. 읽었으면 true.
    fn sub(&mut self) -> Read<bool> {
        let c = self.at(0);
        let (from, to, mark) = if c == '$' && self.at(1) == '(' && self.at(2) == '(' {
            let mut j = self.i;
            while !(self.s.get(j) == Some(&')') && self.s.get(j + 1) == Some(&')')) {
                j += 1;
                if j >= self.s.len() {
                    return Err(No);
                }
            }
            let sum = self.text(self.i + 3, j);
            if sum.contains(['$', '`', '(']) && sum.contains("$(") {
                return Err(No);
            }
            self.i = j + 2;
            self.cur.push('0');
            self.has = true;
            return Ok(true);
        } else if c == '$' && self.at(1) == '(' {
            (self.i + 2, self.close(self.i + 2, '(', ')')?, "$()")
        } else if c == '`' {
            (self.i + 1, self.find(self.i + 1, '`')?, "$()")
        } else {
            return Ok(false);
        };
        let inner = self.text(from, to);
        self.cur.push_str(if inner.trim_start().starts_with("mktemp") && !inner.contains([';', '|', '&', '\n']) { "/tmp/plop.mktemp" } else { mark });
        self.subs.push(inner);
        self.has = true;
        self.i = to + 1;
        Ok(true)
    }

    /// 큰따옴표 안. 진짜 bash 처럼 $ ` " \ 줄바꿈 앞의 \ 만 푼다(그래야 "C:\Users" 가 산다).
    fn quoted(&mut self) -> Read<()> {
        self.i += 1;
        self.has = true;
        while self.i < self.s.len() && self.at(0) != '"' {
            if self.at(0) == '\\' && self.i + 1 < self.s.len() {
                match self.at(1) {
                    c @ ('$' | '`' | '"' | '\\') => self.cur.push(c),
                    '\n' => {}
                    c => {
                        self.cur.push('\\');
                        self.cur.push(c);
                    }
                }
                self.i += 2;
            } else if !self.sub()? {
                self.cur.push(self.at(0));
                self.i += 1;
            }
        }
        if self.i >= self.s.len() {
            return Err(No);
        }
        self.i += 1;
        Ok(())
    }

    /// 줄이 끝나면 밀린 heredoc 의 몸통을 건너뛴다. 그 안의 $( ) 는 bash 가 실제로 돌린다.
    fn newline(&mut self) -> Read<()> {
        self.flush();
        self.out.push(Tok::Op(";"));
        self.i += 1;
        for (end, live) in std::mem::take(&mut self.pending) {
            let from = self.i;
            let mut upto = self.i;
            while self.i < self.s.len() {
                let j = self.find(self.i, '\n').unwrap_or(self.s.len());
                let line = self.text(self.i, j);
                upto = self.i;
                self.i = (j + 1).min(self.s.len());
                if line.trim() == end {
                    break;
                }
                upto = self.i;
            }
            if live {
                self.ran_in(from, upto.max(from))?;
            }
        }
        Ok(())
    }

    /// 따옴표 없이 끝을 적은 heredoc 속의 $( ) 들.
    fn ran_in(&mut self, from: usize, to: usize) -> Read<()> {
        let mut body = Lex::new(&self.s[from..to]);
        while body.i < body.s.len() {
            if body.at(0) == '\\' {
                body.i += 2;
            } else if !body.sub()? {
                body.i += 1;
            }
        }
        self.mixed |= !body.subs.is_empty();
        self.subs.append(&mut body.subs);
        Ok(())
    }

    fn redirect(&mut self) -> Read<()> {
        if self.has && !self.cur.is_empty() && self.cur.chars().all(|c| c.is_ascii_digit()) {
            self.cur.clear();
            self.has = false;
        }
        self.flush();
        if self.starts("<<<") {
            self.out.push(Tok::Op("<<<"));
            self.i += 3;
        } else if self.starts("<<") {
            self.i += 2;
            if self.at(0) == '-' {
                self.i += 1;
            }
            while matches!(self.at(0), ' ' | '\t') {
                self.i += 1;
            }
            let from = self.i;
            while self.i < self.s.len() && !" \t\n;|&<>()".contains(self.at(0)) {
                self.i += 1;
            }
            let raw = self.text(from, self.i);
            let word: String = raw.chars().filter(|c| !"'\"\\".contains(*c)).collect();
            if word.is_empty() {
                return Err(No);
            }
            self.pending.push((word.clone(), word == raw));
            self.out.push(Tok::Op("<<"));
        } else if self.starts(">>") {
            self.out.push(Tok::Op(">>"));
            self.i += 2;
        } else if self.starts(">&") || self.starts("<&") {
            let mut j = self.i + 2;
            while self.s.get(j).is_some_and(|c| c.is_ascii_digit() || *c == '-') {
                j += 1;
            }
            if j == self.i + 2 {
                self.out.push(Tok::Op(">")); // >&파일
            }
            self.i = j;
        } else if self.starts(">|") || self.starts("<>") {
            self.out.push(Tok::Op(">"));
            self.i += 2;
        } else {
            self.out.push(Tok::Op(if self.at(0) == '>' { ">" } else { "<" }));
            self.i += 1;
        }
        self.forced();
        Ok(())
    }

    /// zsh 의 >! 와 >>! 는 있는 파일도 덮어쓰라는 표시다.
    fn forced(&mut self) {
        if ZSH && matches!(self.at(0), '!' | '|') && matches!(self.out.last(), Some(Tok::Op(">" | ">>"))) {
            self.i += 1;
        }
    }

    /// 낱말에 붙은 괄호. zsh 는 파일을 고르는 조건으로 읽고, e 와 + 는 그 안의 명령을 돌린다: *(e:'명령':)
    fn picker(&mut self) -> Read<()> {
        let j = self.close(self.i + 1, '(', ')')?;
        let t = self.text(self.i, j + 1);
        let runs = t.chars().zip(t.chars().skip(1)).any(|(a, b)| a == 'e' && !b.is_alphanumeric() && b != ')' && b != '|');
        if runs || t.contains(['+', '$', '`']) {
            return Err(No);
        }
        self.cur.push_str(&t);
        self.i = j + 1;
        Ok(())
    }

    fn operator(&mut self) {
        self.flush();
        for two in ["&&", "||", ";;", "|&"] {
            if self.starts(two) {
                self.out.push(Tok::Op(two));
                self.i += 2;
                return;
            }
        }
        let one = [";", "|", "&", "(", ")"].into_iter().find(|t| self.starts(t)).unwrap_or(";");
        self.out.push(Tok::Op(one));
        self.i += 1;
    }

    /// ${이름…}. 속에 명령이 들면 모른다고 한다
    fn brace(&mut self) -> Read<()> {
        let j = self.close(self.i + 2, '{', '}')?;
        let t = self.text(self.i, j + 1);
        // zsh 의 ${(e)이름} 은 값을 명령처럼 한 번 더 펼친다
        let again = ZSH && t.strip_prefix("${(").and_then(|t| t.split(')').next()).is_some_and(|f| f.contains('e'));
        if again || t.contains("$(") || t.contains('`') {
            return Err(No);
        }
        self.cur.push_str(&t);
        self.has = true;
        self.i = j + 1;
        Ok(())
    }
    fn run(&mut self) -> Read<()> {
        while self.i < self.s.len() {
            let c = self.at(0);
            match c {
                '\\' if self.at(1) == '\n' => self.i += 2,
                '\\' => {
                    if self.i + 1 < self.s.len() {
                        self.cur.push(self.at(1));
                    }
                    self.has = true;
                    self.i += 2;
                }
                '\'' => {
                    let j = self.find(self.i + 1, '\'')?;
                    let t = self.text(self.i + 1, j);
                    self.cur.push_str(&t);
                    self.has = true;
                    self.i = j + 1;
                }
                '"' => self.quoted()?,
                '$' if self.at(1) == '{' => self.brace()?,
                '$' | '`' if self.sub()? => {}
                '(' if ZSH && self.has && !self.cur.ends_with('=') && self.at(1) != ')' => self.picker()?,
                '<' | '>' | '=' if self.at(1) == '(' && (c != '=' || ZSH && !self.has) => {
                    let j = self.close(self.i + 2, '(', ')')?;
                    let t = self.text(self.i + 2, j);
                    self.subs.push(t);
                    self.cur.push_str("/dev/fd/0");
                    self.has = true;
                    self.i = j + 1;
                }
                '#' if !self.has => self.i = self.find(self.i, '\n').unwrap_or(self.s.len()),
                '\n' => self.newline()?,
                '\r' => self.i += 1,
                ' ' | '\t' => {
                    self.flush();
                    self.i += 1;
                }
                '<' | '>' => self.redirect()?,
                '&' if self.at(1) == '>' => {
                    self.flush();
                    let twice = self.at(2) == '>';
                    self.out.push(Tok::Op(if twice { ">>" } else { ">" }));
                    self.i += if twice { 3 } else { 2 };
                    self.forced();
                }
                ';' | '|' | '&' | '(' | ')' => self.operator(),
                c => {
                    self.cur.push(c);
                    self.has = true;
                    self.i += 1;
                }
            }
        }
        self.flush();
        Ok(())
    }
}

/// 낱말 앞의 이름=값 들을 떼어 변수로 적는다.
fn assigns<'a>(ws: &'a [String], out: &mut Scan) -> &'a [String] {
    let mut k = 0;
    while let Some((name, val)) = ws.get(k).and_then(|w| w.split_once('=')) {
        let (name, more) = name.strip_suffix('+').map_or((name, false), |n| (n, true));
        let ok = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok {
            break;
        }
        note_var(out, name, if more { "$" } else { val });
        k += 1;
    }
    &ws[k..]
}

fn note_var(out: &mut Scan, name: &str, val: &str) {
    out.shifty |= super::shifts(name);
    let (vals, used) = out.fill(val);
    if val == "$!" {
        out.kids.insert(name.into());
    } else if vals.iter().all(|v| literal(v)) {
        out.known.insert(name.into());
        out.set(name, &vals);
        out.leans.extend(used.into_iter().map(|by| (name.to_string(), by)));
    } else {
        out.tainted.insert(name.into());
    }
}

fn finish(words: &mut Vec<String>, out: &mut Scan, depth: u8) -> Read<()> {
    let ws = std::mem::take(words);
    let mut ws = assigns(&ws, out).to_vec();
    let Some(first) = ws.first_mut() else { return Ok(()) };
    if let (Ok([one]), used) = (<[String; 1]>::try_from(out.fill(first).0), out.fill(first).1) {
        *first = one; // $X 인자 … 처럼 이름이 변수에 든 것
        out.leans.extend(used.into_iter().map(|by| (String::new(), by)));
    }
    if SETTERS.contains(&first.as_str()) {
        for a in ws[1..].iter().filter(|a| !a.starts_with('-')) {
            let name = a.split('=').next().unwrap_or(a).trim_end_matches('+');
            if ws[0] == "export" && a.contains('=') {
                note_var(out, name, a.split_once('=').map_or("", |(_, v)| v));
            } else {
                out.tainted.insert(name.into());
            }
        }
    }
    add(out, &ws, depth)
}

/// case 의 패턴을 건너뛴다. esac 을 만나면 닫는다.
fn pattern(toks: &[Tok], mut i: usize, open: &mut i32, out: &mut Scan) -> Read<usize> {
    while toks.get(i) == Some(&Tok::Op(";")) {
        i += 1;
    }
    if toks.get(i) == Some(&Tok::Word("esac".into())) {
        *open -= 1;
        return Ok(i + 1);
    }
    loop {
        match toks.get(i).ok_or(No)? {
            Tok::Op(")") => return Ok(i + 1),
            Tok::Word(w) => out.words.push(w.clone()),
            _ => {}
        }
        i += 1;
    }
}

/// for 이름 in 값들. 적힌 값만 도는 변수는 믿을 수 있다.
fn each(toks: &[Tok], mut i: usize, out: &mut Scan) -> Read<usize> {
    let mut got: Vec<&String> = vec![];
    loop {
        match toks.get(i) {
            Some(Tok::Word(w)) if w == "do" => break,
            Some(Tok::Word(w)) => {
                got.push(w);
                out.words.push(w.clone());
            }
            Some(Tok::Op(";")) | None => break,
            Some(Tok::Op(_)) => return Err(No),
        }
        i += 1;
    }
    let fixed = got.len() >= 2 && got[1] == "in" && got[2..].iter().all(|w| literal(w));
    if let Some(name) = got.first() {
        if fixed { &mut out.known } else { &mut out.tainted }.insert((*name).clone());
        if fixed {
            out.set(name, &got[2..].iter().map(|w| w.to_string()).collect::<Vec<_>>());
        }
    }
    Ok(i)
}

/// 명령의 첫 낱말. case 와 for 는 속의 명령 앞까지 건너가고, 뒤의 이름을 믿을 수 없게 만드는 것은 모른다고 한다. 다음 자리를 돌려준다.
fn head(toks: &[Tok], mut i: usize, w: &str, words: &mut Vec<String>, cases: &mut i32, out: &mut Scan) -> Read<usize> {
    match w {
        "select" | "alias" | "coproc" | "enable" | "hash" => return Err(No),
        "zmodload" | "autoload" | "functions" | "sched" | "zargs" | "foreach" | "add-zsh-hook" | "disable" | "emulate" | "zle" if ZSH => return Err(No),
        "noglob" | "nocorrect" | "always" | "-" if ZSH => {}
        "repeat" if ZSH => i += 1, // repeat 3 명령
        "case" => {
            while toks.get(i) != Some(&Tok::Word("in".into())) {
                let Some(Tok::Word(w)) = toks.get(i) else { return Err(No) };
                out.words.push(w.clone());
                i += 1;
            }
            *cases += 1;
            i = pattern(toks, i + 1, cases, out)?;
        }
        "esac" if *cases > 0 => *cases -= 1,
        "for" => i = each(toks, i, out)?,
        k if KEYWORDS.contains(&k) => {}
        k if k.ends_with("()") && !k.contains('=') && k != "$()" => return Err(No),
        // 함수: 속의 명령은 그 자리에서 도는 것으로 보고, 뒤의 이름은 믿지 않는다
        "function" => {
            out.shifty = true;
            i += if toks.get(i + 1) == Some(&Tok::Op("(")) { 3 } else { 1 };
        }
        _ if toks.get(i) == Some(&Tok::Op("(")) && toks.get(i + 1) == Some(&Tok::Op(")")) => {
            out.shifty = true;
            i += 2;
        }
        _ => {
            // zsh 의 =rm 은 rm 이 있는 자리다
            let w = w.strip_prefix('=').filter(|_| ZSH).unwrap_or(w);
            words.push(w.to_string());
            out.words.push(w.to_string());
        }
    }
    Ok(i)
}

/// zsh 는 } 와 [[ … ]] 뒤에 끊는 표시 없이 다음 명령을 적을 수 있다.
fn closes(words: &[String], w: &str) -> bool {
    ZSH && words.first().is_some_and(|f| w == "}" || f == "[[" && words.last().is_some_and(|l| l == "]]"))
}

pub fn read(text: &str, depth: u8, out: &mut Scan) -> Read<()> {
    let chars: Vec<char> = text.chars().collect();
    let mut lex = Lex::new(&chars);
    lex.run()?;
    let (toks, subs, mixed) = (lex.out, lex.subs, lex.mixed);
    let (mut i, mut words, mut cases) = (0, vec![], 0);
    while let Some(tok) = toks.get(i) {
        match tok {
            Tok::Op(">" | ">>") => {
                let Some(Tok::Word(w)) = toks.get(i + 1) else { return Err(No) };
                out.write(w, depth);
                i += 2;
            }
            Tok::Op("<" | "<<<") => {
                out.input = true;
                if let Some(Tok::Word(w)) = toks.get(i + 1) {
                    out.words.push(w.clone());
                    i += 1;
                }
                i += 1;
            }
            Tok::Op("<<") => {
                out.fed = true;
                i += 1;
            }
            Tok::Op(t) => {
                finish(&mut words, out, depth)?;
                out.forked |= matches!(*t, "(" | "&");
                i += 1;
                if *t == ";;" && cases > 0 {
                    i = pattern(&toks, i, &mut cases, out)?;
                }
            }
            Tok::Word(w) if closes(&words, w) => {
                finish(&mut words, out, depth)?;
                i += usize::from(w == "}");
            }
            Tok::Word(w) if words.is_empty() => i = head(&toks, i + 1, w, &mut words, &mut cases, out)?,
            Tok::Word(w) => {
                words.push(w.clone());
                out.words.push(w.clone());
                i += 1;
            }
        }
    }
    finish(&mut words, out, depth)?;
    let runs = |p: &Prog| CODERS.has(&p.name) || SHELLS.has(&p.name);
    if cases != 0 || mixed && out.progs.iter().any(runs) {
        return Err(No); // 무엇이 섞일지 모르는 글을 돌린다
    }
    subs.iter().filter(|s| !s.trim().is_empty()).try_for_each(|s| scan_in(Shell::Bash, s, depth + 1, out))
}

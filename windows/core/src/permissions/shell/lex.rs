//! bash 와 zsh 의 글을 낱말과 끊는 표시로 가른다. $( ) 속의 명령은 따로 모은다.
use super::{No, Read, LIST};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Word(String),
    Op(&'static str),
}

/// Mac 의 AI 는 명령을 사용자의 zsh 에서 돌린다. bash 와 다르게 읽는 자리만 따로 본다.
pub const ZSH: bool = cfg!(target_os = "macos");
pub struct Lex<'a> {
    s: &'a [char],
    i: usize,
    pub out: Vec<Tok>,
    cur: String,
    has: bool,
    pub subs: Vec<String>,
    /// 이어지는 줄에서 건너뛸 heredoc 의 끝 표시와, 그 글을 bash 가 펼치는지
    pending: Vec<(String, bool)>,
    /// heredoc 의 글들(나온 차례대로)
    pub docs: Vec<String>,
    /// heredoc 의 글에 다른 명령의 결과가 섞여 들어가는가
    pub mixed: bool,
}

impl<'a> Lex<'a> {
    pub fn new(s: &'a [char]) -> Self {
        Lex { s, i: 0, out: vec![], cur: String::new(), has: false, subs: vec![], pending: vec![], docs: vec![], mixed: false }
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
        let still = || !self.s.windows(3).any(|w| w == ['c', 'd', ' '] || w == ['p', 'u', 's']); // 폴더를 옮기지 않으면 지금 자리가 곧 처음 자리다
        self.cur.push_str(match inner.trim() {
            t if t.starts_with("mktemp") && !t.contains([';', '|', '&', '\n']) => "/tmp/plop.mktemp",
            "pwd" if still() => ".",
            _ => mark,
        });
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
            self.docs.push(self.text(from, upto.max(from)));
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
        // 줄을 나눠 적은 <<: 한 글자씩 읽으면 뜻이 달라진다
        if self.at(1) == '\\' && self.at(2) == '\n' && matches!(self.at(3), '<' | '>' | '&' | '(' | '|') {
            return Err(No);
        }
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

    /// X=(a b): 속은 돌리는 것이 아니라 값이다.
    fn list(&mut self) -> Read<()> {
        let j = self.close(self.i + 1, '(', ')')?;
        let mut inner = Lex::new(&self.s[self.i + 1..j]);
        inner.run()?;
        for t in &inner.out {
            match t {
                Tok::Word(w) => {
                    self.cur.push(LIST);
                    self.cur.push_str(w);
                }
                Tok::Op(";") => {}
                Tok::Op(_) => return Err(No),
            }
        }
        if !self.cur.contains(LIST) {
            self.cur.push(LIST);
        }
        self.subs.append(&mut inner.subs);
        self.i = j + 1;
        Ok(())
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

    /// (( 셈 )) 과 for (( … )). 셈이면 let 으로 적고 true, 겹친 괄호면 false.
    fn sums(&mut self) -> Read<bool> {
        let j = self.close(self.i + 1, '(', ')')?;
        if j < self.i + 3 || self.s[j - 1] != ')' || self.close(self.i + 2, '(', ')')? != j - 1 {
            return Ok(false);
        }
        let sum = self.text(self.i + 2, j - 1);
        if sum.contains(['`']) || sum.contains("$(") {
            return Err(No);
        }
        self.flush();
        let var: String = sum.trim_start().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if self.out.last() == Some(&Tok::Word("for".into())) {
            self.out.push(Tok::Word(var));
        } else {
            self.out.extend([Tok::Word("let".into()), Tok::Word(var)]);
        }
        self.i = j + 1;
        Ok(true)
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
    pub fn run(&mut self) -> Read<()> {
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
                '(' if self.has && names_list(&self.cur) => self.list()?,
                '(' if self.has && !self.cur.ends_with('=') && self.at(1) != ')' => self.picker()?,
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
                '(' if self.at(1) == '(' && self.sums()? => {}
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

/// 변수 이름과 = 만 적힌 낱말인가(X=, X+=).
fn names_list(w: &str) -> bool {
    w.strip_suffix('=').is_some_and(|n| is_name(n.strip_suffix('+').unwrap_or(n)))
}

pub fn is_name(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

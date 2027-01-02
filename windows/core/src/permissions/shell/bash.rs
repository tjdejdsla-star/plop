//! bash(윈도우의 Git Bash 포함) 명령 읽기.
use super::lex::{is_name, Lex, Tok, ZSH};
use super::progs::{CODERS, SHELLS};
use super::{add, base, literal, opts, read as scan_in, No, Prog, Read, Scan, Shell, LIST, MANY};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const SETTERS: &[&str] = &["read", "mapfile", "readarray", "getopts", "export", "local", "declare", "typeset", "readonly", "printf", "let"];
/// 이름=값 을 받는 것
const DECLARES: &[&str] = &["export", "local", "declare", "typeset", "readonly"];
const KEYWORDS: &[&str] = &["if", "then", "else", "elif", "fi", "while", "until", "do", "done", "!", "{", "}", "time"];

/// 낱말 앞의 이름=값 들을 떼어 변수로 적는다.
fn assigns<'a>(ws: &'a [String], out: &mut Scan) -> &'a [String] {
    let mut k = 0;
    while let Some((name, val)) = ws.get(k).and_then(|w| w.split_once('=')) {
        let (name, more) = name.strip_suffix('+').map_or((name, false), |n| (n, true));
        let one = name.split_once('[').filter(|(_, at)| at.ends_with(']')).map(|(n, _)| n); // 배열의 한 칸
        if !is_name(one.unwrap_or(name)) {
            break;
        }
        note_var(out, one.unwrap_or(name), if more && !val.starts_with(LIST) { "$" } else { val });
        k += 1;
    }
    &ws[k..]
}

fn note_var(out: &mut Scan, name: &str, val: &str) {
    out.shifty |= super::shifts(name);
    if let Some(list) = val.strip_prefix(LIST) {
        for v in list.split(LIST).filter(|v| !v.is_empty()) {
            if let Some((_, v)) = v.split_once("]=").filter(|_| v.starts_with('[')) {
                out.hint(name, v); // ([이름]=값)
            }
            note_var(out, name, v);
        }
        return;
    }
    // 집 폴더는 ~ 로 적어도 같은 자리다. 집을 바꾸는 글이면 shifty 라 어차피 믿지 않는다
    let val = &*["$HOME/", "${HOME}/"].iter().find_map(|h| val.strip_prefix(h)).map_or(Cow::from(val), |v| format!("~/{v}").into());
    let (vals, used) = out.fill(val);
    if val == "$!" {
        out.kids.insert(name.into());
    } else if vals.iter().all(|v| literal(v)) {
        out.known.insert(name.into());
        out.set(name, &vals);
        out.leans.extend(used.into_iter().map(|by| (name.to_string(), by)));
    } else {
        out.hold(name, &vals);
        out.tainted.insert(name.into());
    }
}

fn finish(words: &mut Vec<String>, out: &mut Scan, depth: u8) -> Read<()> {
    let ws = std::mem::take(words);
    // PAGER='…' git log 처럼 담아 두면 뒤의 프로그램이 돌린다
    let env = |n: &str| is_name(n) && !n.contains(|c: char| c.is_ascii_lowercase()) && opts::runs_kept(n);
    let kept = ws.iter().filter_map(|w| w.split_once('=')).filter(|(n, v)| env(n) && !v.starts_with('$'));
    for text in kept.filter_map(|(_, v)| opts::kept(v)) {
        scan_in(Shell::Bash, text, depth + 1, out)?;
    }
    let ws = unfold(assigns(&ws, out));
    spread(ws, out)?.iter().try_for_each(|ws| one(ws, out, depth))
}

/// 명령을 하다가 변수에 담는 것: printf -v F 값, ${F:=값}
fn hints(ws: &[String], out: &mut Scan) {
    static SETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{(\w+):?=([^}]*)\}").unwrap());
    if let [first, flag, name, vals @ ..] = ws {
        if first == "printf" && flag == "-v" {
            vals.iter().for_each(|v| out.hint(name, v));
        }
    }
    ws.iter().flat_map(|w| SETS.captures_iter(w)).for_each(|c| out.hint(&c[1], &c[2]));
}

fn one(ws: &[String], out: &mut Scan, depth: u8) -> Read<()> {
    let Some((first, rest)) = ws.split_first() else { return Ok(()) };
    // 받지 않은 인자는 빈 말이라 그 뒤가 명령이 된다
    let unset = |w: &str| w.strip_prefix('$').is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && !out.vals.contains_key(n));
    if out.argv.is_some() && unset(first) {
        return one(rest, out, depth);
    }
    hints(ws, out);
    let (heads, used) = out.fill(first); // $X 인자 … 처럼 이름이 변수에 든 것
    out.leans.extend(used.into_iter().map(|by| (String::new(), by)));
    out.shifty |= first == "unset" && rest.iter().any(|a| matches!(a.as_str(), "PWD" | "HOME"));
    if SETTERS.contains(&first.as_str()) {
        for a in rest.iter().filter(|a| !a.starts_with('-')) {
            match a.split_once('=') {
                Some((name, val)) if DECLARES.contains(&first.as_str()) && is_name(name) => note_var(out, name, val),
                _ => {
                    let name = a.split('=').next().unwrap_or(a).trim_end_matches('+');
                    out.shifty |= super::shifts(name);
                    out.tainted.insert(name.into());
                }
            }
        }
    }
    // set -- 는 $1 부터를 바꾸고, 함수는 받은 것을 $1 부터에 담는다
    let set = first == "set" && rest.first().is_some_and(|a| a == "--");
    let rest_in = if set { &rest[1..] } else { rest };
    if out.argv.is_some() && (set || out.funcs.contains(first)) {
        let vals: Vec<_> = rest_in.iter().map(|a| out.fill(a)).collect();
        for k in 0..vals.iter().map(|(v, _)| v.len()).max().unwrap_or(1) {
            out.calls.push(vals.iter().map(|(v, _)| v[k % v.len()].clone()).collect());
        }
        out.leans.extend(vals.into_iter().flat_map(|(_, used)| used).map(|by| (String::new(), by)));
    }
    // Bash 내장 command -v/-V 는 이름만 조회한다. 실행 인자, 치환, 다른 셸에는 적용하지 않는다.
    if first == "command"
        && matches!(rest, [flag, tool] if matches!(flag.as_str(), "-v" | "-V")
        && !tool.is_empty() && !tool.starts_with('-') && tool.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'.'|b'_'|b'-')))
    {
        out.progs.push(Prog { head: first.clone(), name: first.clone(), args: rest.to_vec(), deep: depth > 0, handed: false });
        return Ok(());
    }
    heads.into_iter().try_for_each(|h| add(out, &[&[h][..], rest].concat(), depth))
}

/// "$@" 의 자리에 받은 인자들을 넣은 명령들. 무엇을 받았는지 모르면 적힌 그대로 둔다.
fn spread(ws: Vec<String>, out: &Scan) -> Read<Vec<Vec<String>>> {
    let all = |w: &String| matches!(w.as_str(), "$@" | "$*" | "${@}" | "${*}");
    let Some(lists) = out.argv.as_ref().filter(|_| ws.iter().any(all)) else { return Ok(vec![ws]) };
    if lists.len() > MANY {
        return Err(No);
    }
    let none = [vec![]];
    let lists = if lists.is_empty() { &none[..] } else { lists };
    Ok(lists.iter().map(|l| ws.iter().flat_map(|w| if all(w) { l.clone() } else { vec![w.clone()] }).collect()).collect())
}

/// {rm,-rf,a} 는 rm -rf a 다.
fn unfold(ws: &[String]) -> Vec<String> {
    let Some((first, rest)) = ws.split_first() else { return vec![] };
    let inner = first.strip_prefix('{').and_then(|t| t.strip_suffix('}')).filter(|t| t.contains(',') && !t.contains(['{', '}']));
    inner.map_or_else(|| ws.to_vec(), |t| t.split(',').map(String::from).chain(rest.iter().cloned()).collect())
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
    let mut got: Vec<String> = vec![];
    loop {
        match toks.get(i) {
            Some(Tok::Word(w)) if w == "do" => break,
            Some(Tok::Word(w)) => {
                match &out.argv {
                    Some(lists) if w == "$@" || w == "$*" => got.extend(lists.iter().flatten().cloned()),
                    _ => got.push(w.clone()),
                }
                out.words.push(w.clone());
            }
            Some(Tok::Op(";")) | None => break,
            Some(Tok::Op(_)) => return Err(No),
        }
        i += 1;
    }
    let Some((name, vals)) = got.split_first().map(|(n, v)| (n, v.strip_prefix(&["in".to_string()]).unwrap_or(&[]))) else { return Ok(i) };
    if vals.iter().all(|w| literal(w)) && got.len() >= 2 {
        out.known.insert(name.clone());
        out.set(name, vals);
    } else if !vals.is_empty() && vals.iter().all(|w| literal(&w.replace(['*', '?'], ""))) {
        out.set(name, vals); // 별표는 펼친 이름들 대신 적힌 그대로 두어도 같은 파일들을 가리킨다
    } else {
        out.hold(name, vals);
        out.tainted.insert(name.clone());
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
            if let Some(Tok::Word(name)) = toks.get(i) {
                out.funcs.insert(name.clone());
            }
            i += if toks.get(i + 1) == Some(&Tok::Op("(")) { 3 } else { 1 };
        }
        _ if toks.get(i) == Some(&Tok::Op("(")) && toks.get(i + 1) == Some(&Tok::Op(")")) => {
            out.shifty = true;
            out.funcs.insert(w.into());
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

/// 이어 적은 글(<<, <<<)을 그것을 받는 프로그램에 붙인다: 방금 읽은 명령의 가장 안쪽 것.
fn give(held: &mut Vec<String>, out: &mut Scan) {
    let at = out.progs.len().saturating_sub(1);
    out.docs.extend(held.drain(..).map(|t| (at, t)));
}

/// 앞에서 받은 글을 보이기만 하는 것인가.
fn looks(t: &Tok) -> bool {
    matches!(t, Tok::Word(w) if matches!(base(w).as_str(), "head" | "tail" | "wc" | "sort" | "uniq" | "cut" | "cat" | "grep" | "egrep" | "rg" | "tr" | "nl" | "column"))
}

/// `<` 와 `<<<` 로 넣는 것. 셸이면 읽고, 코드를 돌리는 것이면 코드로 담고, 나머지 글은 받는 쪽에 건네게 돌려준다.
fn into(w: &str, to: &str, text: bool, depth: u8, out: &mut Scan) -> Read<Option<String>> {
    out.words.push(w.into());
    if SHELLS.has(to) {
        scan_in(Shell::Bash, w, depth + 1, out)?;
    } else if CODERS.has(to) {
        out.code.push(w.into());
    } else if text {
        return Ok(Some(w.into()));
    }
    Ok(None)
}

pub fn read(text: &str, depth: u8, out: &mut Scan) -> Read<()> {
    let chars: Vec<char> = text.chars().collect();
    let mut lex = Lex::new(&chars);
    lex.run()?;
    let (toks, subs, mixed) = (lex.out, lex.subs, lex.mixed);
    let (mut docs, mut held) = (lex.docs.into_iter(), vec![]);
    let (mut i, mut words, mut cases) = (0, Vec::<String>::new(), 0);
    while let Some(tok) = toks.get(i) {
        match tok {
            Tok::Op(">" | ">>") => {
                let Some(Tok::Word(w)) = toks.get(i + 1) else { return Err(No) };
                if words.is_empty() {
                    out.piles.insert(out.progs.len());
                }
                out.write(w, depth);
                i += 2;
            }
            Tok::Op(t @ ("<" | "<<<")) => {
                out.input = true;
                if let Some(Tok::Word(w)) = toks.get(i + 1) {
                    if *t == "<" {
                        out.take(w, &words, depth);
                    }
                    let to = words.first().filter(|_| *t == "<<<").map(|w| base(w)).unwrap_or_default();
                    held.extend(into(w, &to, *t == "<<<", depth, out)?);
                    i += 1;
                }
                i += 1;
            }
            Tok::Op("<<") => {
                out.fed = true;
                held.extend(docs.next());
                i += 1;
            }
            Tok::Op(t) => {
                let pile = words.is_empty();
                finish(&mut words, out, depth)?;
                if matches!(*t, "|" | "|&") {
                    out.pipes.insert(out.progs.len(), pile);
                }
                give(&mut held, out);
                out.forked |= matches!(*t, "(" | "&");
                out.pours |= matches!(*t, "|" | "|&") && !toks.get(i + 1).is_some_and(looks);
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
    give(&mut held, out);
    let runs = |p: &Prog| CODERS.has(&p.name) || SHELLS.has(&p.name);
    if cases != 0 || mixed && out.progs.iter().any(runs) {
        return Err(No); // 무엇이 섞일지 모르는 글을 돌린다
    }
    let from = out.progs.len();
    subs.iter().filter(|s| !s.trim().is_empty()).try_for_each(|s| scan_in(Shell::Bash, s, depth + 1, out))?;
    out.progs[from..].iter_mut().for_each(|p| p.handed = true);
    Ok(())
}

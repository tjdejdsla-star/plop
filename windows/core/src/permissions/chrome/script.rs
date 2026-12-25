//! 페이지에서 돌리려는 스크립트가 읽기만 하는 것인가. 읽기만 하는 것이 뚜렷한 짧은 것만 그렇다고 한다.
use super::name::{has, rx, secret_words};
use std::collections::HashSet;

const CALLS: &str = " querySelector querySelectorAll getElementById getElementsByClassName getElementsByTagName getAttribute hasAttribute closest matches map filter find slice join trim from stringify includes match split test toString toLowerCase getBoundingClientRect some every ";
const WORDS: &str = " document JSON Array Object String Number Math getComputedStyle true false null undefined typeof innerWidth innerHeight scrollY ";

rx! {
    VALUE = r"(?i)\bvalue|defaultValue";
    QUOTED = r#""[^"\\\n]*"|'[^'\\\n]*'"#;
    MADE = r"\b(?:const|let)\s+([a-zA-Z_$]\w*)\s*=(?!=)";
    ARROW = r"([\w$]+|\([\w$\s,]*\))\s*=>";
    WORD = r"[\w$]+";
    FREE = r"(?<![\w$.])(?<!\. )[a-zA-Z_$][\w$]*";
    HANDED = r"\.\s*(?:map|filter|find|some|every)\s*\((?!\s*(?:[\w$]+|\([\w$\s,]*\))\s*=>)";
    BUILDS = r"\.\s*(?:from|stringify)\s*\(";
    HARMLESS = r#"(?s)^\s*(?:null|\d+|""|(?:[\w$]+|\([\w$\s,]*\))\s*=>.*)\s*$"#;
    CALLED = r"(\.\s*)?([\w$]+)\s*\(";
    BAD = r"(?i)[`\\/]|<<|>>|\.\s*on\w+|\]\s*\(|\)\s*\(|\?\.\s*\(|\[(?!\s*\d+\s*\]|\.\.\.)|(?<![=!<>])=(?![=>])|\+\+|--|\b(?:new|await|async|function|class|this|import|eval|delete|with|constructor|cookie|\w*storage|fetch|open|close|alert|submit|click|send\w*|request\w*|xml\w*|post\w*|assign|reload|write\w*|remove\w*|append\w*|set\w*|dispatch\w*|focus|navigat\w*|location|defaultview|execcommand|top|parent|opener)\b";
}
const LONG: usize = 2000;

/// s 의 at(여는 괄호 바로 뒤)에서 그 부르기에 넘긴 것들.
fn args(s: &str, at: usize) -> Vec<&str> {
    let (mut out, mut deep, mut from) = (vec![], 0i32, at);
    for (i, c) in s[at..].char_indices().map(|(i, c)| (at + i, c)) {
        match c {
            ')' | ']' | '}' if deep == 0 => {
                out.push(&s[from..i]);
                return out;
            }
            '(' | '[' | '{' => deep += 1,
            ')' | ']' | '}' => deep -= 1,
            ',' if deep == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}

pub fn reads_only(js: &str) -> bool {
    // 비밀 칸의 값을 읽는 길을 막는다. 칸에 적힌 것은 read_page 로 본다
    if js.len() > 20 * LONG || secret_words(js) || has(&VALUE, js) {
        return false;
    }
    let s = QUOTED.replace_all(js, "\"\"").into_owned();
    let group = |rx: &'static fancy_regex::Regex, s: &str| -> Vec<String> {
        rx.captures_iter(s).filter_map(Result::ok).filter_map(|c| c.get(1).map(|m| m.as_str().to_string())).collect()
    };
    let words = |rx: &'static fancy_regex::Regex, s: &str| -> Vec<String> { rx.find_iter(s).filter_map(Result::ok).map(|m| m.as_str().to_string()).collect() };
    let mut own: HashSet<String> = group(&MADE, &s).into_iter().collect();
    own.extend(group(&ARROW, &s).iter().flat_map(|a| words(&WORD, a)));
    let s = MADE.replace_all(&s, " ").into_owned();
    // 모르는 이름은 페이지가 만든 함수일 수 있다
    if words(&FREE, &s.replace("...", " ")).iter().any(|w| !own.contains(w) && !WORDS.contains(&format!(" {w} "))) {
        return false;
    }
    if has(&HANDED, &s) {
        return false; // 넘기는 함수는 그 자리에 적은 것만
    }
    // 둘째부터는 불릴 수 있는 것이다
    let harmless = |a: &&str| HARMLESS.is_match(a).unwrap_or(false);
    if !BUILDS.find_iter(&s).filter_map(Result::ok).all(|m| args(&s, m.end()).iter().skip(1).all(&harmless)) {
        return false;
    }
    let known = |dot: bool, w: &str| dot && CALLS.contains(&format!(" {w} ")) || w == "getComputedStyle";
    s.chars().count() < LONG
        && !has(&BAD, &s)
        && CALLED.captures_iter(&s).all(|c| c.is_ok_and(|c| known(c.get(1).is_some(), c.get(2).map_or("", |m| m.as_str()))))
}

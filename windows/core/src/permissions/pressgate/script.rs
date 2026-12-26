//! AppleScript 와 JXA 의 글. 이름이 글자 그대로 적힌 누르기만 읽고, 나머지 누르기는 모르는 것으로 본다.
use super::super::chrome::name::{has, rx};
use super::super::chrome::reads_only;
use super::name::{ours, Button};
use super::{tool, Hit};
use fancy_regex::{Captures, Regex};
use std::collections::BTreeSet;

rx! {
    JS = r"(?i)\bdo javascript\b|\bexecute\b[\s\S]{0,120}?\bjavascript\b";
    JS_TEXT = r#"^(?:\s*"((?:[^"\\]|\\.)*)"|\s*\\"([^"\\]*)\\")(?!\s*&)"#;
    // JXA 의 누르기와 날것 이벤트, 불러와 돌리는 스크립트는 이름을 읽지 못한다
    JXA = r"\bApplication\s*\(";
    JXA_ACTS = r"(?i)\.\s*(?:click|keystroke|keyCode|perform)\b|\[";
    RAW = r"(?i)\brun script\b|\bload script\b|«|<<\s*event|\bjavascript:";
    PROCESS = r#"(?i)\bprocess\s+"([^"\n]+)""#;
    SOME_PROCESS = r#"(?i)\bprocess(?:es)?\b(?!\s+")"#;
    CLICK = r"(?i)(?<![-\w./])(click|pick|perform|confirm(?=\s+(?:the\s+|first\s+)*(?:button|ui element|\())|set\s+(?:the\s+)?value\s+of(?=\s+(?:the\s+|first\s+)*(?:checkbox|radio button|button|ui element)))(?![-\w])";
    ACTION = r#"(?i)^\s+(?:the\s+)?(?:first\s+)?action\s+"(AX\w+)"\s+(?:of|on)(?=\s)"#;
    NAMED = concat!(
        r"(?i)^\s+(?:on\s+)?(?:the\s+)?(?:first\s+)?",
        r"(menu bar item|menu item|menu button|pop ?up button|radio button|tool ?bar button|checkbox|button|ui element|static text|image|row|tab group|tab|menu|link|cell)",
        r#"\s+"([^"\n]*)"(?!\s*&)([^\n]*)"#
    );
    QUOTED = r#""([^"\n]*)""#;
    LITERAL = r#""((?:[^"\\\n]|\\.)*)""#;
    PRESSING = r"(?i)AX(?:Press|Confirm|Pick)\b";
    KEYSTROKE = r"(?i)\bkeystroke\b";
    TAB = r"(?i)^\s+tab\b(?!\s*&)";
    TYPED = r#"(?i)^\s+\(?"([^"\n]*)"\)?(?!\s*&)(\s+using\s+(\{[^}\n]*\}|\w+\s+down))?"#;
    MOD = r"(?i)(shift|control|option|command)\s+down";
    KEY_CODE = r"(?i)\bkey\s+(?:code|down)\b";
    NUMBER = r"^\s+(\d+)\b";
    WITH_COMMAND = r"(?i)^\s+\d+\s+using[^\n]*command";
    // 터미널에 시키는 것도 든다: do script "sh a.sh", write text "sh a.sh"
    SHELL = r"(?i)\b(?:do ?(?:shell ?)?script|write text)\b[\s(]*";
    TOLD = r#"(?i)\btell\s+(?:app|application)\s+(?:id\s+)?"([^"\n]+)""#;
    HELPER = r"(?i)^(?:system events|com\.apple\.systemevents)$";
    // 펼쳐져 다른 이름이 될 수 있는 글자
    FILLED = r"[$`%\\{]";
}

const QUIET_ACTIONS: &[&str] = &["AXShowMenu", "AXRaise", "AXCancel", "AXIncrement", "AXDecrement", "AXScrollToVisible"];
/// 탭, esc, 지움, 이동, F 키
const KEY_CODES: &[u32] = &[48, 53, 51, 117, 115, 116, 119, 121, 123, 124, 125, 126, 96, 97, 98, 99, 100, 101, 103, 109, 111, 118, 120, 122];
const RUBOUT: &[u32] = &[51, 117];

/// 찾은 것마다 그 뒤에 이어지는 글과 함께.
fn each<'t>(rx: &'static Regex, text: &'t str) -> impl Iterator<Item = (Captures<'t, str>, &'t str)> {
    rx.captures_iter(text).filter_map(Result::ok).map(move |c| {
        let end = c.get(0).map_or(0, |m| m.end());
        (c, &text[end..])
    })
}

fn at<'t>(rx: &'static Regex, text: &'t str) -> Option<Captures<'t, str>> {
    rx.captures(text).ok().flatten()
}

fn bit<'t>(c: &Captures<'t, str>, n: usize) -> &'t str {
    c.get(n).map_or("", |m| m.as_str())
}

/// 걸린 것들. exact 는 osascript 가 받는 글 그대로인가(아니면 다른 코드에 적힌 것이라 따옴표에 \ 가 붙어 있다).
pub fn read(text: &str, exact: bool) -> Vec<Hit> {
    let mut out = pages(text);
    let text = text.replace(['“', '”'], "\"");
    let text = if exact { text } else { text.replace("\\\"", "\"") };
    if has(&JXA, &text) && has(&JXA_ACTS, &text) || has(&RAW, &text) || exact && opens(&text) {
        return vec![Hit::Unknown];
    }
    let clicks = clicks(&text);
    out.extend(clicks);
    out.extend(keys(&text));
    out
}

/// 글로 싸이지 않은 자리에 무엇이 들지 모르는 변수가 있나.
fn opens(text: &str) -> bool {
    let mut quoted = false;
    let mut before = '\0';
    for (i, c) in text.char_indices() {
        match c {
            '"' if before != '\\' => quoted = !quoted,
            '$' if !quoted && text[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '{' | '(')) => return true,
            _ => {}
        }
        before = c;
    }
    false
}

/// 브라우저에게 시키는 페이지 스크립트.
fn pages(text: &str) -> Vec<Hit> {
    let fine = |rest: &str| {
        let Some(c) = at(&JS_TEXT, rest) else { return false };
        let js = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        !js.contains(['$', '`']) && reads_only(&unescape(js))
    };
    each(&JS, text).filter(|(_, rest)| !fine(rest)).map(|_| Hit::Unknown).collect()
}

/// \" → "
fn unescape(s: &str) -> String {
    let (mut out, mut it) = (String::new(), s.chars());
    while let Some(c) = it.next() {
        out.extend(if c == '\\' { it.next() } else { Some(c) });
    }
    out
}

/// 어느 앱의 단추인지 단정하지 않고, 적힌 앱마다 보아 하나라도 걸리면 막는다. 이름으로 적지 않은 앱(맨 앞의 앱, 이름표로 찾은 앱)은 빈 말이다.
fn apps(text: &str) -> BTreeSet<&str> {
    let named = |rx| each(rx, text).map(|(c, _)| c.get(1).map_or("", |m| m.as_str())).map(|a| if tool::open(a) { "" } else { a });
    let mut out: BTreeSet<&str> = named(&PROCESS).collect();
    if out.is_empty() {
        out.extend(named(&TOLD).filter(|a| !has(&HELPER, a)));
    }
    if out.is_empty() || has(&SOME_PROCESS, text) {
        out.insert("");
    }
    out
}

/// 변수 자리에 넣어 볼 글의 수
const FEW: usize = 40;

/// do shell script 로 껍질에 시키는 글들과, 그 글을 볼 수 없는 것이 있는가. 변수가 섞이면 적힌 다른 글도 그 값일 수 있어 함께 준다.
pub fn shells(text: &str) -> (Vec<String>, bool) {
    let mut out: Vec<String> = each(&SHELL, text).map(|(_, rest)| told(rest)).collect();
    let mut put = vec![];
    if out.iter().any(|t| t.contains("$x")) {
        let (lines, names): (Vec<String>, Vec<String>) = each(&LITERAL, text).map(|(c, _)| unescape(bit(&c, 1))).partition(|t| t.contains(' '));
        // "sh " & quoted form of f 의 f 일 법한 이름을 그 자리에 넣어 본다
        put = out.iter().filter(|t| t.trim() != "$x").flat_map(|t| names.iter().map(|n| t.replace("$x", n))).take(FEW).collect();
        out.extend(lines);
    }
    let lost = out.iter().any(|t| t.trim() == "$x") && out.iter().all(|t| t.trim() == "$x");
    out.extend(put);
    (out, lost)
}

/// 이어 붙인 글(&, +) 하나. 글자 그대로가 아닌 조각은 $x 로 적는다.
fn told(mut rest: &str) -> String {
    let mut out = String::new();
    loop {
        rest = rest.trim_start_matches([' ', '\t', '\\']);
        if let Some(q) = rest.chars().next().filter(|c| matches!(c, '"' | '\'' | '“' | '”')) {
            let body = &rest[q.len_utf8()..];
            let mut slashed = false;
            let end = body.char_indices().find(|(_, c)| {
                let here = !slashed && (*c == q || q == '“' && *c == '”');
                slashed = *c == '\\' && !slashed;
                here
            });
            let Some((k, shut)) = end else { return out + rest };
            out += &unescape(&body[..k]);
            rest = &body[k + shut.len_utf8()..];
        } else {
            out += "$x";
            rest = rest.trim_start_matches(|c: char| !matches!(c, '&' | '+' | '\n' | ')'));
        }
        let Some(next) = rest.trim_start_matches([' ', '\t']).strip_prefix(['&', '+']) else { return out };
        rest = next;
    }
}

/// 이름을 적어 누르는 것들.
fn clicks(text: &str) -> Vec<Hit> {
    let apps = apps(text);
    let (mut out, mut seen) = (vec![], 0);
    for (c, mut rest) in each(&CLICK, text) {
        if bit(&c, 1).eq_ignore_ascii_case("perform") {
            let act = at(&ACTION, rest);
            if act.as_ref().is_some_and(|a| QUIET_ACTIONS.contains(&bit(a, 1))) {
                continue;
            }
            seen += usize::from(act.is_some());
            rest = act.map_or("", |a| &rest[a.get(0).map_or(0, |m| m.end())..]);
        }
        let Some(got) = at(&NAMED, rest).filter(|g| !has(&FILLED, bit(g, 2))) else {
            out.push(Hit::Unknown);
            continue;
        };
        let near: Vec<String> = each(&QUOTED, bit(&got, 3)).map(|(c, _)| bit(&c, 1).to_string()).collect();
        let one = Button { window: near.join(" "), role: bit(&got, 1).into(), name: bit(&got, 2).into(), near, ..Button::default() };
        out.extend(apps.iter().find_map(|a| Button { app: a.to_string(), ..one.clone() }.judge()));
    }
    if each(&PRESSING, text).count() > seen {
        out.push(Hit::Unknown);
    }
    out
}

/// 글쇠로 누르는 것들. plop 과 Claude 의 창에는 무엇도 치지 않는다(⌘Q 와 ⌘W 도 있다).
fn keys(text: &str) -> Vec<Hit> {
    if (has(&KEYSTROKE, text) || has(&KEY_CODE, text)) && [&PROCESS, &TOLD].iter().any(|rx| each(rx, text).any(|(c, _)| ours(bit(&c, 1)))) {
        return vec![Hit::Own];
    }
    let typed = each(&KEYSTROKE, text).filter(|(_, rest)| !types(rest)).map(|_| Hit::Unknown);
    let coded = each(&KEY_CODE, text).filter(|(_, rest)| !moves(rest)).map(|_| Hit::Unknown);
    typed.chain(coded).collect()
}

/// keystroke 뒤의 글이 글자를 적거나, 누르기가 되지 않는 글쇠인가.
fn types(rest: &str) -> bool {
    if has(&TAB, rest) {
        return true;
    }
    let Some(got) = at(&TYPED, rest) else { return false };
    let said = bit(&got, 1);
    // 빈칸도 단추를 누른다
    if said.trim().is_empty() || has(&FILLED, said) {
        return false;
    }
    if got.get(2).is_none() {
        return true;
    }
    let mods: Vec<String> = each(&MOD, bit(&got, 3)).map(|(c, _)| bit(&c, 1).to_lowercase()).collect();
    let mut keys: Vec<&str> = ["command", "control", "option", "shift"].into_iter().filter(|m| mods.iter().any(|x| x == m)).collect();
    let said = said.to_lowercase();
    keys.push(&said);
    tool::calm_keys(&keys.join("+"))
}

/// key code 뒤의 번호가 누르기가 되지 않는 글쇠인가. command 와 지움을 함께 누르면 휴지통으로 간다.
fn moves(rest: &str) -> bool {
    let number = at(&NUMBER, rest).and_then(|c| bit(&c, 1).parse::<u32>().ok());
    number.is_some_and(|n| KEY_CODES.contains(&n) && !(RUBOUT.contains(&n) && has(&WITH_COMMAND, rest)))
}

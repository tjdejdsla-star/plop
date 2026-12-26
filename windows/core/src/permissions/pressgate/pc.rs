//! 윈도우의 앱 화면을 누르는 코드(SendKeys, UI 자동화). 창과 단추의 이름을 글자 그대로 적어 찾은 것만 읽는다.
use super::super::chrome::name::{has, rx};
use super::name::{ours, Button};
use super::Hit;
use fancy_regex::{Captures, Regex};

rx! {
    // 아래 것들에 드는 이름. 큰 글에 하나씩 맞춰 보면 느려서 이것부터 찾는다
    ANY = concat!(
        r"(?i)sendkeys|sendwait|sendinput|mouse_event|keybd_event|setcursorpos|autohotkey|autoit|nircmd|click_input|pydirectinput|(?:import|from)\s+keyboard|",
        r"flaui|asbutton|(?:send|notify|post|thread)message|(?:invoke|toggle|selectionitem)pattern|dodefaultaction|pywinauto|uiautomation"
    );
    // 좌표, 글쇠, 창에 보내는 신호로 누르는 것
    BLIND = concat!(
        r"(?i)\b(?:SendInput|mouse_event|keybd_event|SetCursorPos)\b|AutoHotkey|\bAutoIt|\bnircmdc?\b[^\n]*\bsend|\.click_input\b|\bclick_input\(|\bpydirectinput\b|",
        r#"\bimport\s+keyboard\s*(?:[;,\n"']|as\b|$)|\bfrom\s+keyboard\s+import\b|\bFlaUI\b|\.AsButton\(\)|"#,
        r"(?:\]::|win32(?:api|gui)\.|user32\.|windll\.[\w.]{0,20})(?:Send(?:Notify)?|Post|PostThread)Message|DllImport[\s\S]*\b(?:Send(?:Notify)?|Post|PostThread)Message"
    );
    // 이어 붙인 글은 읽지 않는다
    SEND_KEYS = r#"(?i)\bSendKeys(?:\]::Send(?:Wait)?)?\s*\(?\s*(?:"([^"\n]*)"(?!\s*[-+&])|'([^'\n]*)'(?!\s*[-+&])|())"#;
    SEND_WAIT = r"(?i)\bSendWait\b";
    // 누르기가 되지 않는 글쇠와, 줄바꿈이 없는 글
    TYPES = r"(?i)^(?:[^~{}%^+()$`\r\n]*[^~{}%^+()$`\s][^~{}%^+()$`\r\n]*|\^[acvxzfs]|\{(?:TAB|ESC|DEL|DELETE|BS|BACKSPACE|LEFT|RIGHT|UP|DOWN|HOME|END|PGUP|PGDN)\})$";
    INVOKES = r"(?i)InvokePattern|TogglePattern|SelectionItemPattern|DoDefaultAction|pywinauto|\buiautomation\b[\s\S]*\.Click\(";
    NAMES = r"(?i)NameProperty|\btitle(?:_re)?\s*=|(?<!Assembly)\bName\s*=|\.Name\s+-c?(?:eq|like|match)\b";
    // 글자 그대로 적은 이름. 변수가 풀리거나 다른 글이 붙는 것은 아니다
    NAMED = r#"(?i)(?:NameProperty\s*,|\btitle\s*=|(?<!Assembly)\bName\s*=|\.Name\s+-c?eq)\s*\(?\s*(?:"([^"\n$`{]*)"|'([^'\n]*)')(?!\s*[-+&.%])"#;
    // 이름이 아니라 차례로 고르는 것
    NTH = r"(?i)FindAll\([^;\n]*\)\s*(?:\[|\.Item\()|\bfound_index\s*=|\bfoundIndex\s*=";
    QUOTED = r#""([^"\n]*)"|'([^'\n]*)'"#;
}

fn said(rx: &'static Regex, text: &str) -> Vec<String> {
    let one = |c: Captures<str>| c.get(1).or(c.get(2)).map_or(String::new(), |m| m.as_str().to_string());
    rx.captures_iter(text).filter_map(Result::ok).map(one).collect()
}

/// 걸린 것들.
pub fn read(text: &str) -> Vec<Hit> {
    if !has(&ANY, text) {
        return vec![];
    }
    let mut out: Vec<Hit> = said(&SEND_KEYS, text).iter().filter(|t| !has(&TYPES, t)).map(|_| Hit::Unknown).collect();
    let rest = SEND_KEYS.replace_all(text, " ");
    if has(&BLIND, text) || has(&SEND_WAIT, &rest) {
        out.push(Hit::Unknown);
    }
    if has(&INVOKES, text) {
        if said(&QUOTED, text).iter().any(|t| ours(t)) {
            return vec![Hit::Own];
        }
        let names = said(&NAMED, text);
        out.extend(names.iter().filter_map(|n| Button { role: "button".into(), name: n.clone(), ..Button::default() }.weigh()));
        // 창과 단추의 이름이 하나씩은 있어야 무엇을 누르는지 안다
        if names.len() < 2 || names.len() < NAMES.find_iter(text).count() || has(&NTH, text) {
            out.push(Hit::Unknown);
        }
    }
    out
}

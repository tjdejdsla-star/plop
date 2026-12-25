//! 윈도우의 앱 화면을 누르는 코드(SendKeys, UI 자동화). 이름을 글자 그대로 적어 찾은 단추만 읽는다.
use super::super::chrome::name::{has, rx};
use super::name::Button;
use super::Hit;

rx! {
    // 좌표와 글쇠로 누르는 것
    BLIND = r"(?i)\b(?:SendWait|SendInput|mouse_event|keybd_event|SetCursorPos)\b|AutoHotkey|\bAutoIt|\bnircmdc?\b[^\n]*\bsend|\.click_input\b|\bclick_input\(";
    SEND_KEYS = r#"(?i)\bSendKeys(?:\]::SendWait)?\s*\(?\s*(?:"([^"\n]*)"|'([^'\n]*)'|())"#;
    // 누르기가 되지 않는 글쇠와, 줄바꿈이 없는 글
    TYPES = r"(?i)^(?:[^~{}%^+()$`\r\n]*[^~{}%^+()$`\s][^~{}%^+()$`\r\n]*|\^[acvxzfs]|\{(?:TAB|ESC|DEL|DELETE|BS|BACKSPACE|LEFT|RIGHT|UP|DOWN|HOME|END|PGUP|PGDN)\})$";
    INVOKES = r"(?i)InvokePattern|TogglePattern|SelectionItemPattern|DoDefaultAction|pywinauto|\buiautomation\b[\s\S]*\.Click\(";
    BY_NAME = r"(?i)NameProperty|\btitle(?:_re)?\s*=|\bName\s*=";
    QUOTED = r#""([^"\n]*)"|'([^'\n]*)'"#;
}

/// 걸린 것들.
pub fn read(text: &str) -> Vec<Hit> {
    let said = |c: fancy_regex::Captures<str>| c.get(1).or(c.get(2)).map_or(String::new(), |m| m.as_str().to_string());
    let typed = SEND_KEYS.captures_iter(text).filter_map(Result::ok).map(said).filter(|t| !has(&TYPES, t));
    let mut out: Vec<Hit> = typed.map(|_| Hit::Unknown).collect();
    if has(&BLIND, &SEND_KEYS.replace_all(text, " ")) {
        out.push(Hit::Unknown);
    }
    if has(&INVOKES, text) {
        // 어느 글이 단추의 이름인지 몰라 적힌 글을 모두 본다
        let names = QUOTED.captures_iter(text).filter_map(Result::ok).map(said).filter(|n| !n.trim().is_empty());
        out.extend(names.filter_map(|name| Button { role: "button".into(), name, ..Button::default() }.judge()));
        out.extend((!has(&BY_NAME, text)).then_some(Hit::Unknown));
    }
    out
}

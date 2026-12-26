//! 껍질이 아닌 글(파이썬, 노드, 스위프트 … 과 프로그램에 준 글)에 화면을 누르는 흔적이 있나. 무엇을 누르는지는 읽지 않는다.
use super::super::chrome::name::{has, rx};
use super::{script, Hit};

/// agent-desktop 의 누르기들
macro_rules! acts {
    () => {
        r"(?<![\w-])(?:(?:double-|triple-|right-|mouse-)?click|mouse-down|drag|press|key-down|toggle|check|uncheck|select|type|batch|notification-action)(?![\w-])"
    };
}

rx! {
    // 화면을 만지는 것의 이름
    ANY = concat!(
        r"(?i)agent-desktop|osascript|osacompile|NSAppleScript|OSAScript|OSAKit|ScriptingBridge|appscript|cliclick|pyautogui|pynput|CGEvent|CGPost|(?:mouse|keyboard)EventSource|\.post\s*\(\s*tap|AXUIElement|",
        r"AXPress|vncdo|computer[-_]use|macview/|@s[a-z0-9]+:e[0-9]|mouse-click|/\.agent[-*?\[{]|refmap\.json|",
        // \b 를 쓰면 한글이 든 긴 글에서 몇 배 느리다
        r"(?:^|[^a-z0-9_])(?:hs[ \t\n]+-c|[dtr]?c:[0-9]+,[0-9]|kp:(?:return|enter|space)|(?:8790|5900)(?:[^a-z0-9_]|$))"
    );
    CODE = concat!(
        r#"import\s+pyautogui\s+as\b|from\s+pyautogui\s+import\b|\bhs\s+-c\b|["'](?:[\w./-]*/)?cliclick["']\s*,|pyautogui\s*\.\s*(?!position|size|screenshot|locate)\w+|\bpynput\b|"#,
        r"CGEventPost|CGPost(?:Mouse|Keyboard)|CGEventCreate(?:Mouse|Keyboard)|(?:mouse|keyboard)EventSource\s*:|\.post\s*\(\s*tap\s*:|\.postToPid\b|AXUIElementPerformAction|kAXPressAction|AXUIElementPostKeyboard|\bvncdo(?:tool)?\b"
    );
    // 화면 공유와 plop 의 화면 보기로 누르는 것
    PORT = r#"(?:127\.0\.0\.1|localhost|0\.0\.0\.0|\[?::1\]?)["'\s,:)/]{1,4}(?:8790|5900)\b|\bmacview/(?:open|send|stream)\b"#;
    WIRE = r#"(?i)ws://|-X\s*['"]?(?:POST|PUT)|--request|\s-d\b|--data|--json|\bsend|websocket|create_connection|\bconnect|\bPOST\b|\bdata\s*=|/dev/tcp/|(?:^|[\s;|&])(?:nc|ncat|socat|telnet)\s"#;
    AGENT = concat!(r#"(?i)agent-desktop["'\s,\])]+[^\n]{0,80}?"#, acts!());
    CLI = r#"(?i)cliclick["'\s,]+[^\n]{0,60}?\b(?:c|dc|tc|rc|dd|du|kp):"#;
    // 이름을 변수에 담아 부르거나, 다른 이름으로 부르는 것
    NICK = r#"(?i)=["']?(?:[\w./~-]*/)?(?:agent-desktop|cliclick)\b"#;
    ACTS = acts!();
    CLI_ACTS = r"\bk?[cp]:";
    ON_REF = concat!(
        acts!(),
        r"[^\n]{0,80}@s\w+:e\d|",
        r#"\$\{?\w+\}?["']?\s+(?:--\w[\w-]*\s+)*"#,
        acts!(),
        r#"\s+["']?[@$\d-]|"#,
        r"\bmouse-(?:click|down)\b[^\n]*--xy"
    );
    SCRIPT = r#"\b(?i:osa(?:script|compile))["']?(?:[\s,)]|$)|NSAppleScript|OSAScript|OSAKit|ScriptingBridge|\bappscript\b|(?<![\w.])Application\s*\(|\bcurrentApplication\s*\(|(?i:\btell\s+(?:app|process))"#;
    // 누를 것의 이름이 적힌 표를 고치는 것
    TABLE = r#"(?i)(?:^|[/\s"'])\.(?:agent-desktop\b|agent[-*?\[{]|(?:a|ag|age|agen|agent-[a-z]{0,7})[*?\[])|(?:~|\$HOME|\$\{HOME\})/\.[*?\[{]|\brefmap\.json"#;
    WRITES = r"(?i)>|\b(?:cp|mv|tee|sed|ln|dd|write|dump|open|rsync|install|python3?|node|perl|ruby|sh|bash|zsh)\b";
}

/// 따옴표와 역빗금을 뺀 글. agent-"desktop" 처럼 쪼갠 이름을 찾는다.
fn bare(text: &str) -> String {
    text.replace(['"', '\'', '\\'], "")
}

/// 화면을 만지는 것의 이름이 보이나.
pub fn mentions(text: &str) -> bool {
    has(&ANY, text) || has(&ANY, &bare(text))
}

/// AppleScript 나 JXA 로 적은 글로 보이나.
pub fn scripted(text: &str) -> bool {
    has(&SCRIPT, text)
}

/// 누르는 프로그램에 줄 법한 인자들인가.
pub fn acts(args: &str) -> bool {
    has(&ACTS, args) || has(&CLI_ACTS, args)
}

/// 표가 있는 폴더를 가리키나.
pub fn table(text: &str) -> bool {
    has(&TABLE, text)
}

/// 이름을 읽지 않고도 누르는 것임을 아나.
fn presses(text: &str) -> bool {
    let split = || {
        let (low, bare) = (text.to_lowercase(), bare(text).to_lowercase());
        ["agent-desktop", "osascript", "cliclick"].iter().any(|w| bare.matches(w).count() > low.matches(w).count())
    };
    table(text) && has(&WRITES, text)
        || split()
        || [&AGENT, &CLI, &ON_REF, &CODE].iter().any(|rx| has(rx, text))
        || has(&NICK, text) && acts(text)
        || has(&PORT, text) && has(&WIRE, text)
}

/// 걸린 것들. apple 은 이 글이 AppleScript 일 수 있나.
pub fn read(text: &str, apple: bool) -> Vec<Hit> {
    if !apple && !mentions(text) {
        return vec![];
    }
    let mut out = if presses(text) { vec![Hit::Unknown] } else { vec![] };
    if apple || has(&SCRIPT, text) {
        out.extend(script::read(text, false));
    }
    out
}

/// osascript 가 받는 글에 걸린 것들.
pub fn apple(text: &str) -> Vec<Hit> {
    let mut out = script::read(text, true);
    out.extend(presses(text).then_some(Hit::Unknown));
    out
}

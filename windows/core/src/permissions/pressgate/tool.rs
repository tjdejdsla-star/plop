//! 화면을 누르는 프로그램(agent-desktop, cliclick, osascript)에 준 인자를 읽는다. 껍질이 풀고 난 낱말들을 받는다.
use super::super::chrome::name::{has, rx};
use super::{name, refs, Hit};

/// 화면을 보거나 옮기기만 하는 것
const LOOK: &[&str] = &[
    "snapshot",
    "find",
    "screenshot",
    "get",
    "is",
    "focus",
    "focus-window",
    "resize-window",
    "move-window",
    "minimize",
    "maximize",
    "restore",
    "launch",
    "close-app",
    "scroll",
    "scroll-to",
    "hover",
    "mouse-move",
    "mouse-wheel",
    "wait",
    "status",
    "permissions",
    "version",
    "skills",
    "session",
    "trace",
    "help",
    "clipboard-get",
    "clipboard-set",
    "clipboard-clear",
    "expand",
    "collapse",
    "key-up",
    "cursor-overlay",
    "list-windows",
    "list-displays",
    "list-apps",
    "list-surfaces",
    "list-notifications",
    "open-system-surface",
    "dismiss-notification",
    "dismiss-all-notifications",
    "set-value",
    "clear",
];
const BY_REF: &[&str] = &["click", "double-click", "triple-click", "right-click", "toggle", "check", "uncheck", "select"];
const ALONE: &[&str] = &["-v", "--verbose", "--debug", "--trace-strict", "--headed", "-i", "--interactive-only", "--compact", "--exact"];
const HELP: &[&str] = &["-h", "--help", "-V", "--version"];
const VALUED: &[&str] = &[
    "--screenshot",
    "--session",
    "--agent-id",
    "--trace",
    "-w",
    "--wait-for",
    "--wait-for-gone",
    "--wait-timeout",
    "--timeout-ms",
    "--app",
    "--window-id",
    "--xy",
    "--text",
    "--value",
];

rx! {
    // 누르기가 되지 않는 글쇠: 옮기기, 지우기, 복사와 붙이기
    KEYS = concat!(
        r"(?i)^(?:(?:shift|ctrl|control|alt|option|cmd|command|fn)\+)*(?:tab|esc|escape|(?<=cmd\+)s|(?<=command\+)s|left|right|up|down|arrow-?(?:left|right|up|down)|home|end|page-?up|page-?down|f\d{1,2})$",
        r"|^(?:shift\+)?(?:delete|backspace|forward-?delete)$|^(?:cmd|command)\+(?:shift\+)?(?:[acvxzfglnwtomhq0,`+=-]|\[|\])$"
    );
    // cliclick 의 누르기가 아닌 것: 옮기기, 글 넣기, 옮기는 글쇠와 그 표시들. 파일에서 읽기(-f)는 들지 않는다
    STILL = concat!(
        r"(?i)^(?:(?:m|w|p|cp|ku):.*|p|cp|t:(?![\s\S]*[\n\r])\s*\S.*|kp:(?:arrow-\w+|tab|esc|delete|fwd-delete|home|end|page-up|page-down|f\d+)|",
        r"-(?:[rnvoh]+|[mwe]\S*)|\d+|verbose|test|stdout|stderr|clipboard|help)$"
    );
}

/// 껍질이 무엇으로 바꿀지 모르는 것이 든 낱말인가. 값을 적은 $5,000 은 아니다.
pub fn open(w: &str) -> bool {
    let var = |i: usize| w[i + 1..].chars().next().is_some_and(|c| !(c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',')));
    w.contains('`') || w.match_indices('$').any(|(i, _)| var(i))
}

/// agent-desktop 의 하위 명령이 무엇이고 거기에 무엇을 주었나.
struct Told<'a> {
    spots: Vec<&'a str>,
    help: bool,
}

/// 끝까지 읽을 수 없으면 Err. 보기만 하는 명령이면 거기서 그친다.
fn told(args: &[String]) -> Result<Told<'_>, Hit> {
    let mut out = Told { spots: vec![], help: false };
    let mut it = args.iter();
    while let Some(w) = it.next() {
        if w.len() < 2 || !w.starts_with('-') {
            out.spots.push(w);
            if LOOK.contains(&out.spots[0]) {
                break;
            }
            continue;
        }
        let key = w.split('=').next().unwrap_or(w);
        out.help |= HELP.contains(&key);
        let valued = VALUED.contains(&key);
        if !(valued || HELP.contains(&key) || ALONE.contains(&key)) || open(w) {
            return Err(Hit::Unknown); // 다음 낱말이 이 표시의 값인지 모른다
        }
        if valued && !w.contains('=') && it.next().is_some_and(|v| open(v)) {
            return Err(Hit::Unknown);
        }
    }
    Ok(out)
}

/// 화면을 보기만 하는 하위 명령이 바로 뒤에 오는가.
pub fn looks(args: &[String]) -> bool {
    told(args).is_ok_and(|t| t.spots.first().is_some_and(|s| LOOK.contains(s)))
}

pub fn agent(args: &[String]) -> Option<Hit> {
    let t = match told(args) {
        Ok(t) => t,
        Err(no) => return Some(no),
    };
    let Some((sub, more)) = t.spots.split_first() else { return (!args.is_empty() && !t.help).then_some(Hit::Unknown) };
    // plop 과 Claude 를 끄거나, 그 창에 글쇠를 치는 것(⌘Q)
    if *sub == "close-app" && args.iter().any(|a| name::ours(a)) || matches!(*sub, "press" | "key-down") && app(args).is_some_and(name::ours) {
        return Some(Hit::Own);
    }
    if LOOK.contains(sub) || more.is_empty() && t.help {
        return None;
    }
    let fine = match *sub {
        s if BY_REF.contains(&s) => {
            let alone = args.iter().filter(|w| w.contains('@')).count() == 1 && !args.iter().any(|w| w.starts_with("--xy"));
            return match more {
                [r] if alone => refs::find(r).map_or(Some(Hit::Unknown), |b| b.judge()),
                _ => Some(Hit::Unknown),
            };
        }
        "press" => matches!(more, [k] if has(&KEYS, k)),
        // 줄바꿈은 Enter 이고, 빈칸은 단추를 누른다
        "type" => {
            !args.iter().any(|w| w.contains(['\n', '\r']) || w.contains("\\n") || w.contains("\\r"))
                && more.len() > 1
                && !more[1..].concat().trim().is_empty()
                && !more.iter().any(|w| open(w))
        }
        _ => false, // 좌표 누르기, 끌기, 키 누르고 있기, 묶음, 알림 단추, 모르는 명령
    };
    (!fine).then_some(Hit::Unknown)
}

/// --app 으로 적은 앱.
fn app(args: &[String]) -> Option<&str> {
    let glued = args.iter().find_map(|a| a.strip_prefix("--app="));
    glued.or_else(|| args.iter().zip(args.iter().skip(1)).find(|(a, _)| *a == "--app").map(|(_, v)| v.as_str()))
}

pub fn cliclick(args: &[String]) -> Option<Hit> {
    args.iter().any(|w| open(w) || !has(&STILL, w)).then_some(Hit::Unknown)
}

/// 이 글쇠 묶음이 누르기가 되지 않는가: command+v
pub fn calm_keys(keys: &str) -> bool {
    has(&KEYS, keys)
}

/// osascript 와 osacompile 의 -e 로 적은 글(줄마다 하나)과, 파일로 준 것들.
pub fn scripts(args: &[String], compiles: bool) -> (Vec<&str>, Vec<&str>) {
    let (mut said, mut files) = (vec![], vec![]);
    let takes = if compiles { "elortc" } else { "els" };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let Some(flags) = a.strip_prefix('-').filter(|f| !f.is_empty()) else {
            files.push(a.as_str());
            if compiles {
                continue;
            }
            break; // 뒤는 스크립트가 받을 인자다
        };
        for (i, c) in flags.char_indices().filter(|(_, c)| takes.contains(*c)).take(1) {
            let glued = &flags[i + c.len_utf8()..];
            let value = if glued.is_empty() { it.next().map_or("", String::as_str) } else { glued };
            if c == 'e' {
                said.push(value);
            }
        }
    }
    if !said.is_empty() && !compiles {
        files.clear();
    }
    (said, files)
}

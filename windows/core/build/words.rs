//! 보이는 글을 윈도우의 말로: Mac → PC, 키체인 → 자격 증명 관리자. 화면과 사전은 Mac 판과 한 벌이라 담을 때 바꾼다.
//! 바뀐 낱말의 받침이 달라지면 뒤의 조사도 함께 맞춘다: Mac 을 → PC 를, Mac이 → PC가.
use serde_json::Value;

/// 낱말로는 맞출 수 없어 문장째 바꾸는 것. 사전의 열쇠도 같은 표로 바뀐다.
const LINES: [(&str, &str); 6] = [
    (
        "시스템 설정 › 네트워크 › 방화벽 › 옵션에서 plop 의 들어오는 연결을 허용해 주세요.",
        "Windows 보안 › 방화벽 및 네트워크 보호 › 방화벽에서 앱 허용에서 plop 을 켜 주세요.",
    ),
    ("시스템 설정의 로그인 항목에서 plop 이 꺼져 있어요", "작업 관리자의 시작 앱에서 plop 이 꺼져 있어요"),
    ("⌘ 나 ⌃ 를 함께", "Ctrl 이나 Alt 를 함께"),
    ("System Settings › Network › Firewall › Options", "Windows Security › Firewall & network protection › Allow an app through firewall"),
    ("Login Items in System Settings", "Startup apps in Task Manager"),
    ("with ⌘ or ⌃", "with Ctrl or Alt"),
];

/// (Mac 의 말, 윈도우의 말, 받침이 있다가 없어지나)
const WORDS: [(&str, &str, bool); 13] = [
    ("Mac mini", "PC", false),
    ("Mac 시스템 설정", "Windows 설정", false),
    ("Mac 키체인", "Windows 자격 증명 관리자", true),
    ("Mac 열쇠고리", "Windows 자격 증명 관리자", false),
    ("키체인", "자격 증명 관리자", true),
    ("열쇠고리", "자격 증명 관리자", false),
    ("시스템 설정", "Windows 설정", false),
    ("Finder", "파일 탐색기", false),
    ("macOS", "Windows", false),
    ("Mac Keychain", "Windows Credential Manager", false),
    ("Keychain", "Credential Manager", false),
    ("Mac", "PC", true),
    ("맥", "PC", true),
];

const JOSA: [(&str, &str); 12] = [
    ("이에요", "예요"),
    ("이었", "였"),
    ("이라", "라"),
    ("이랑", "랑"),
    ("이나", "나"),
    ("이면", "면"),
    ("으로", "로"),
    ("을", "를"),
    ("은", "는"),
    ("이", "가"),
    ("과", "와"),
    ("아", "야"),
];

fn hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

/// 글 하나를 담을 컴퓨터의 말로. Mac 에 담으면 그대로다.
pub fn text(s: &str) -> String {
    // PC 도 함께 적은 글은 이 컴퓨터가 아니라 다른 컴퓨터를 말한다: 다른 컴퓨터에서 이 Mac(PC) 쓰기
    if crate::for_mac() || s.contains("PC") {
        return s.to_string();
    }
    let mut s = LINES.iter().fold(s.to_string(), |s, (from, to)| s.replace(from, to));
    let korean = s.chars().any(hangul);
    for (from, to, josa) in WORDS {
        // 영어 글에서는 Finder 도 영어 이름으로
        let to = if !korean && to == "파일 탐색기" { "File Explorer" } else { to };
        if s.contains(from) {
            s = swap(&s, from, to, josa);
        }
    }
    if korean {
        s
    } else {
        s.replace("System Settings", "Windows Settings")
    }
}

/// 다른 낱말의 한 토막이면 바꾸지 않는다: MacBook, 문맥, 맥락
fn alone(word: &str, before: Option<char>, after: &str) -> bool {
    let next = after.chars().next();
    if word == "맥" {
        let josa = ["에", "의", "도", "용", "앱", "판", "만", "은", "이", "을", "과", "으로"].iter().any(|j| after.starts_with(j));
        return !before.is_some_and(char::is_alphanumeric) && (josa || !next.is_some_and(char::is_alphanumeric));
    }
    let glued = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    !word.is_ascii() || !glued(before) && !glued(next)
}

fn swap(s: &str, from: &str, to: &str, josa: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(from) {
        let (before, after) = (&rest[..at], &rest[at + from.len()..]);
        out.push_str(before);
        rest = after;
        if !alone(from, before.chars().next_back().or(out.chars().next_back()), after) {
            out.push_str(from);
            continue;
        }
        out.push_str(to);
        if josa {
            rest = follow(rest, &mut out);
        }
    }
    out.push_str(rest);
    out
}

/// 바뀐 낱말 뒤의 조사를 맞추고, 남은 글을 돌려준다.
fn follow<'a>(rest: &'a str, out: &mut String) -> &'a str {
    let gap = usize::from(rest.starts_with(' '));
    for (from, to) in JOSA {
        let Some(tail) = rest[gap..].strip_prefix(from) else { continue };
        // 한 글자 조사 뒤에 한글이 이어지면 다른 낱말이다: Mac 이름, Mac 은행
        if from.chars().count() > 1 || !tail.chars().next().is_some_and(hangul) {
            out.push_str(&rest[..gap]);
            out.push_str(to);
            return tail;
        }
        break;
    }
    rest
}

/// 화면 파일(HTML·JS·CSS): 따옴표, 꺾쇠, 줄로 나눈 토막마다. 코드(/Mac/.test)는 그대로 둔다.
pub fn screen(s: &str) -> String {
    let edge = |c: char| matches!(c, '"' | '\'' | '`' | '<' | '>' | '\n');
    let turn = |part: &str| if part.chars().any(hangul) || said(part.trim_end_matches(edge)) { text(part) } else { part.to_string() };
    s.split_inclusive(edge).map(turn).collect()
}

/// 한글이 없는 토막이 코드가 아니라 보이는 글인가: "Mac", "AI on this Mac". 앞뒤가 빈칸이나 문장 부호여야 한다.
fn said(part: &str) -> bool {
    ["Mac", "macOS", "Finder", "System Settings", "Keychain"].iter().any(|w| {
        part.split_once(w)
            .is_some_and(|(before, after)| (before.is_empty() || before.ends_with(' ')) && (after.is_empty() || after.starts_with([' ', ',', '.', '?', '’'])))
    })
}

/// 지시문: 줄마다. 받은 말에서 찾을 낱말을 적은 줄(when=)은 그대로 둔다. 사람은 윈도우에서도 "맥 앱"을 말할 수 있다.
pub fn prompt(s: &str) -> String {
    s.split_inclusive('\n').map(|l| if l.contains(" when=") { l.to_string() } else { text(l) }).collect()
}

/// JSON 안의 글 모두. 한글로 된 칸 이름(사전의 열쇠)도 화면 글과 똑같이 바꾼다.
pub fn json(v: Value, turn: fn(&str) -> String) -> Value {
    match v {
        Value::String(s) => Value::String(turn(&s)),
        Value::Array(a) => Value::Array(a.into_iter().map(|v| json(v, turn)).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (if k.chars().any(hangul) { turn(&k) } else { k }, json(v, turn))).collect()),
        v => v,
    }
}

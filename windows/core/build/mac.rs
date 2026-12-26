//! 윈도우의 말을 Mac 의 말로: PC → Mac, 자격 증명 관리자 → 키체인(build/words.rs 의 거꾸로).
//! 본체의 글은 한 벌만 적고 Mac 에서 지을 때 여기서 바꾼다. 글에는 pc!(src/spoken.rs)가, 사전의 en.json 에는 build.rs 가 쓴다.

/// (윈도우의 말, Mac 의 말, 받침이 생기나). 앞의 것이 먼저다.
const ROWS: [(&str, &str, bool); 17] = [
    ("Windows 자격 증명 관리자", "Mac 키체인", true),
    ("윈도우 자격 증명 관리자", "Mac 키체인", true),
    ("자격 증명 관리자", "키체인", true),
    ("Windows Credential Manager", "your Mac’s Keychain", false),
    ("파일 탐색기", "Finder", false),
    ("File Explorer", "Finder", false),
    ("시작 메뉴에서 plop 을", "응용 프로그램 폴더에서 plop 을", false),
    ("from the Start menu", "from the Applications folder", false),
    ("아직 윈도우에서는 ", "아직 ", false),
    ("윈도우용 plop", "plop", false),
    ("plop for Windows", "plop", false),
    (" on Windows yet", " yet", false),
    ("Windows", "macOS", false),
    ("윈도우", "macOS", false),
    ("Ctrl 이나 Alt 를 함께", "⌘ 나 ⌃ 를 함께", false),
    ("PCs", "Macs", false),
    ("PC", "Mac", true),
];

/// 받침이 생긴 낱말 뒤의 조사: PC 를 → Mac 을
const JOSA: [(&str, &str); 10] = [
    ("예요", "이에요"),
    ("였", "이었"),
    ("랑", "이랑"),
    ("를", "을"),
    ("는", "은"),
    ("가", "이"),
    ("와", "과"),
    ("로", "으로"),
    ("라", "이라"),
    ("나", "이나"),
];

const fn starts(s: &[u8], at: usize, with: &str) -> bool {
    let with = with.as_bytes();
    let mut i = 0;
    while i < with.len() {
        if at + i >= s.len() || s[at + i] != with[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// 영어 낱말의 한 토막이면 그 낱말이 아니다: RPC, PCI
const fn letter(s: &[u8], at: usize) -> bool {
    at < s.len() && (s[at].is_ascii_alphanumeric() || s[at] == b'_')
}

const fn hangul(s: &[u8], at: usize) -> bool {
    at < s.len() && s[at] >= 0xEA && s[at] <= 0xED
}

/// at 에서 시작하는 낱말의 줄.
const fn row(s: &[u8], at: usize) -> Option<(&'static str, &'static str, bool)> {
    let mut i = 0;
    while i < ROWS.len() {
        let (from, _, _) = ROWS[i];
        let end = at + from.len();
        let cut = (at > 0 && letter(s, at) && letter(s, at - 1)) || (letter(s, end - 1) && letter(s, end));
        if starts(s, at, from) && !cut {
            return Some(ROWS[i]);
        }
        i += 1;
    }
    None
}

/// 낱말 바로 뒤의 조사. 한 글자 조사 뒤에 한글이 이어지면 다른 낱말이다: PC 로그인
const fn josa(s: &[u8], at: usize) -> Option<(&'static str, &'static str)> {
    let mut i = 0;
    while i < JOSA.len() {
        let (from, to) = JOSA[i];
        if starts(s, at, from) && (from.len() > 3 || !hangul(s, at + from.len())) {
            return Some((from, to));
        }
        i += 1;
    }
    None
}

const fn put(out: &mut [u8], at: usize, text: &[u8]) -> usize {
    let mut i = 0;
    while i < text.len() {
        if at + i < out.len() {
            out[at + i] = text[i];
        }
        i += 1;
    }
    at + text.len()
}

/// 바꾼 글을 out 에 담고 그 길이를 준다. 담을 자리가 모자라면 세기만 한다.
pub const fn fill(text: &str, out: &mut [u8]) -> usize {
    let s = text.as_bytes();
    let (mut at, mut n) = (0, 0);
    while at < s.len() {
        let Some((from, to, closed)) = row(s, at) else {
            n = put(out, n, &[s[at]]);
            at += 1;
            continue;
        };
        n = put(out, n, to.as_bytes());
        at += from.len();
        let gap = (at < s.len() && s[at] == b' ') as usize;
        if let (true, Some((from, to))) = (closed, josa(s, at + gap)) {
            if gap == 1 {
                n = put(out, n, b" ");
            }
            n = put(out, n, to.as_bytes());
            at += gap + from.len();
        }
    }
    n
}

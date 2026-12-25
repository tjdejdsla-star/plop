//! 화면에 적힌 이름을 읽는 법. 안 보이는 글자를 끼우거나, 띄우거나, 붙여 써서 다른 말로 보이게 한 것까지 풀어 읽는다.
use fancy_regex::Regex;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(pub static $name: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| fancy_regex::Regex::new($pat).unwrap());)* };
}
pub(in crate::permissions) use rx;

/// 뜻이 없는 글자: 폭 없는 것, 위에 얹는 것, 그림 글꼴의 글자(이름 앞뒤에 흔히 붙는다)
static THIN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"[\p{Cf}\p{Mn}\p{Me}\p{Co}]").unwrap());
/// 빈칸처럼 보이지만 빈칸이 아닌 글자. 이런 것이 든 이름은 바로 읽었다고 믿을 수 없다
static WIDE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"[\x{115f}\x{1160}\x{2800}\x{3164}\x{ffa0}\x{fffc}\x{1d159}\p{Cn}[\p{Cc}--[\t\n\r]]]").unwrap());
static BETWEEN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"[0-9A-Za-z가-힣][\p{Cf}\p{Mn}\p{Me}\p{Co}]+[0-9A-Za-z가-힣]").unwrap());

rx! {
    SPACED = r"(?<!\S)(\S)\s+(?=[가-힣]|\S(?!\S))";
    SECRET = r"비밀 ?번호|비번|패스워드|암호|(?:인증|보안) ?(?:번호|코드)|핀 ?번호|카드 ?(?:번호|정보)|유효 ?기간|주민|계좌|(?i:passw|passcode|(?<![0-9A-Za-z_])(?:pin|otp|cvc2?|cvv2?|pw|2fa|ssn)(?![0-9A-Za-z_])|verification code|security code|api key|card number)";
}
static SECRET1: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"card(?:number|num|no$)|ccnum|securitycode|verificationcode|onetime(?:code|pass)|passw|passcode").unwrap());

/// 같은 뜻의 글자를 한 꼴로(Ｐａｙ → Pay).
pub fn plain(s: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfkc().normalize(s).into_owned()
}

/// 안 보이는 글자를 모두 뺀 것.
pub fn seen_only(s: &str) -> String {
    WIDE.replace_all(&THIN.replace_all(s, ""), "").into_owned()
}

/// 글자처럼 보이는 것이 그림 글꼴이나 안 보이는 글자로만 되어 있지 않은가.
pub fn drawn(s: &str) -> bool {
    !THIN.is_match(s) && !WIDE.is_match(s)
}

/// 읽을 수 없는 글자가 있거나, 폭 없는 글자가 낱말 속에 끼어 있다.
pub fn strange(s: &str) -> bool {
    let s = plain(s);
    WIDE.is_match(&s) || BETWEEN.is_match(&s)
}

/// 판정할 때 읽는 이름들. 안 보이는 글자는 뺀 것과 빈칸으로 바꾼 것을 따로 보고, 띄어 쓴 낱말(결 제)은 붙이고, 붙여 쓴 영어(PlaceOrder)는 뗀 것도 본다.
pub fn reads(s: &str) -> Vec<String> {
    let s = plain(s).replace('_', " ");
    let mut out: Vec<String> = vec![];
    for way in ["", " "] {
        let x = WIDE.replace_all(&THIN.replace_all(&s, way), way).into_owned();
        let x = SPACED.replace_all(&x, "$1").into_owned();
        let apart = split_words(&x);
        for y in [x, apart] {
            if !out.contains(&y) {
                out.push(y);
            }
        }
    }
    out
}

fn split_words(s: &str) -> String {
    let mut out = String::new();
    let mut low = false;
    for c in s.chars() {
        if low && c.is_ascii_uppercase() {
            out.push(' ');
        }
        low = c.is_ascii_lowercase();
        out.push(c);
    }
    out
}

pub fn has(rx: &Regex, s: &str) -> bool {
    rx.is_match(s).unwrap_or(true) // 다 읽지 못한 이름은 걸린 것으로 본다
}

/// 어느 읽는 법으로든 걸리나.
pub fn hit(rx: &Regex, s: &str) -> bool {
    reads(s).iter().any(|x| has(rx, x))
}

/// 글자와 숫자만 남겨 붙인 이름과, 원래 이름에서 낱말이 시작하던 자리들.
fn glue(s: &str) -> (String, Vec<usize>) {
    let (mut out, mut at) = (String::new(), vec![]);
    let mut before: Option<char> = None;
    for c in plain(s).chars() {
        if c.is_alphanumeric() {
            if before.is_none_or(|b| !b.is_alphanumeric() || !b.is_ascii() || c.is_uppercase() && b.is_lowercase()) {
                at.push(out.len());
            }
            out.extend(c.to_lowercase());
        }
        before = Some(c);
    }
    (out, at)
}

/// 붙인 이름의 낱말이 시작하는 자리에서 찾는다. rx 는 ^ 로 시작한다.
pub fn glued(rx: &regex::Regex, s: &str) -> bool {
    let (out, at) = glue(s);
    at.iter().any(|i| rx.is_match(&out[*i..]))
}

/// 비밀번호, 인증 번호, 카드 번호를 적는 칸인가.
pub fn secret(name: &str) -> bool {
    secret_words(name) || strange(name)
}

pub fn secret_words(s: &str) -> bool {
    hit(&SECRET, s) || SECRET1.is_match(&glue(s).0)
}

/// 카드와 기록에 적을 짧은 글.
pub fn clean(s: &str, n: usize) -> String {
    let s: String = s.chars().map(|c| if "\"'`<>\n".contains(c) { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

// ---------------------------------------------------------------- 주소
/// 주소를 조각으로 나눈 것. 고쳐 적지 않고 있는 그대로 나눈다.
#[derive(Default)]
pub struct Place {
    pub scheme: String,
    /// 이름과 포트까지
    pub net: String,
    /// 이름만, 작은 글자로
    pub host: String,
    pub path: String,
    pub query: String,
    pub frag: String,
}

impl Place {
    /// 물음표와 # 까지 붙인 뒤쪽.
    pub fn rest(&self) -> String {
        let add = |mark: &str, s: &str| if s.is_empty() { String::new() } else { format!("{mark}{s}") };
        self.path.clone() + &add("?", &self.query) + &add("#", &self.frag)
    }
}

/// 읽을 수 없는 주소면 None.
pub fn place(url: &str) -> Option<Place> {
    let url: String = url.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).collect();
    let mut out = Place::default();
    let mut rest = url.as_str();
    if let Some((s, r)) = rest.split_once(':') {
        let named = s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        if named {
            (out.scheme, rest) = (s.to_lowercase(), r);
        }
    }
    if let Some(r) = rest.strip_prefix("//") {
        let end = r.find(['/', '?', '#']).unwrap_or(r.len());
        out.net = r[..end].into();
        rest = &r[end..];
        if out.net.contains('[') != out.net.contains(']') {
            return None;
        }
        let who = out.net.rsplit('@').next().unwrap_or("");
        let host = match who.strip_prefix('[').and_then(|h| h.split_once(']')) {
            Some((h, _)) => h,
            None => who.split(':').next().unwrap_or(""),
        };
        out.host = host.to_lowercase();
    }
    let (rest, frag) = rest.split_once('#').unwrap_or((rest, ""));
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    (out.path, out.query, out.frag) = (path.into(), query.into(), frag.into());
    Some(out)
}

/// %EA%B0%80 → 가
pub fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = |at: usize| b.get(at).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(hi), Some(lo)) => {
                out.push((hi * 16 + lo) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

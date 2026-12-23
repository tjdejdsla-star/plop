//! 기억할 말을 다듬고 견준다(server/aboutme.py): 어느 칸에 둘지, 적으면 안 되는 말인지, 같은 말인지.
use crate::prelude::*;
use fancy_regex::Regex;
use std::collections::HashSet;

/// 고정 정규식을 이름 붙여 한 번만 만든다.
macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => {
        $(pub(super) static $name: std::sync::LazyLock<fancy_regex::Regex> =
            std::sync::LazyLock::new(|| fancy_regex::Regex::new($pat).expect("고정 정규식"));)*
    };
}
pub(super) use rx;

/// 기억의 칸(종류)과 그 이름. 나.md 의 ## 제목이 된다.
pub(super) const KINDS: [(&str, &str); 5] = [("base", "기준"), ("tone", "답하는 방식"), ("place", "자리"), ("me", "나에 대해"), ("etc", "그 밖")];
/// 말로 넣는 기억 하나의 글자 한도.
const MOST: usize = 200;
const NO_SECRET: &str = "비밀번호나 개인정보처럼 보이는 것은 기억하지 않아요.";

rx! {
    SECRET = r"(?i)비밀\s*번호|비번|암호|패스\s*워드|password|passwd|토큰|token|api[\s_-]*key|secret|시크릿|주민\s*(등록)?\s*번호|카드\s*번호|계좌\s*번호|인증\s*(번호|코드)|\botp\b|\b\d{6}\s*-\s*\d{7}\b|\b(?:\d[ -]?){13,19}\b|[A-Za-z0-9_\-]{32,}|학번|\b[1-3]\d{4}\s+[가-힣]{2,4}\b";
    TONE = r"말투|존댓말|반말|짧게|길게|간단히|간결|자세히|이모지|(?<![가-힣])표로|목록으로|답(은|할\s*때|변)|불러|호칭|요약(은|할\s*때)|출처|한국어로|영어로|글머리|번호를\s*매";
    PLACE = r"(~|/Users/|/Volumes/|\b[A-Za-z]:[\\/])\S+|폴더|디렉터리|(에|에다)\s*(있|저장|둬|두|넣|모아)|바탕\s*화면|다운로드";
    BASE = r"기준|단위|기본(은|으로|값)|시간대|통화|원화|달러|섭씨|화씨|(로|으로)\s*(계산|환산|맞춰|잡아)";
    ABOUT_ME = r"^(나는|난|내|내가|저는|전|제|제가|우리)\s|(이야|야|입니다|이에요|예요|이다|임)[\s.!~]*$";
    EDGE = r"(으로|로|이야|야|임|입니다|이에요|예요|이다|해\s*줘|해줘|해\s*주세요|줘|주세요)$";
    JOSA = r"(으로|에서|에게|한테|까지|부터|처럼|보다|이랑|랑|은|는|이|가|을|를|도|에|의|로|와|과|만)$";
}

pub(super) fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

/// 이름 붙은 묶음 하나의 글.
pub(super) fn grab(re: &Regex, s: &str, name: &str) -> Option<String> {
    re.captures(s).ok().flatten().and_then(|c| c.name(name).map(|m| m.as_str().to_string()))
}

fn strip(re: &Regex, s: &str) -> String {
    re.replace(s, "").into_owned()
}

/// 비밀번호, 열쇠, 개인정보처럼 보이는 글인가. 기억에도, AI 에게 줄 글에도 넣지 않는다.
pub fn secret(text: &str) -> bool {
    has(&SECRET, text)
}

/// 어느 칸에 둘 말인지 낱말로 짐작한다.
pub(super) fn kind(text: &str) -> &'static str {
    let t = text.trim();
    [(&PLACE, "place"), (&BASE, "base"), (&TONE, "tone"), (&ABOUT_ME, "me")].into_iter().find(|(re, _)| has(re, t)).map_or("etc", |(_, k)| k)
}

/// 앞뒤의 글머리와 따옴표를 떼고 한 줄로.
pub(super) fn clean(text: &str) -> String {
    let edge = |c: char| c.is_whitespace() || "-·•\"'“”‘’".contains(c);
    one_line(text).trim_matches(edge).to_string()
}

/// 적으면 안 되는 글이면 그 까닭.
pub(super) fn refuse(text: &str) -> Option<String> {
    let t = clean(text);
    let n = t.chars().count();
    if n < 2 {
        return Some("기억할 말이 비어 있어요.".into());
    }
    if n > MOST {
        return Some(format!("기억할 말은 {MOST}자까지예요. 한 문장으로 줄여 주세요."));
    }
    if secret(&t) {
        return Some(NO_SECRET.into());
    }
    let block = conf::get()["me"]["block"].as_array().cloned().unwrap_or_default();
    let hit = block.iter().filter_map(Value::as_str).filter_map(|p| Regex::new(&format!("(?i){p}")).ok()).any(|re| has(&re, &t));
    hit.then(|| "기억하지 않기로 정해 둔 말이 들어 있어요.".into())
}

/// 비밀이라 뺀 줄을 알리는 한 칸. 그 줄의 글은 싣지 않는다.
pub(super) fn hidden() -> Value {
    json!({"line": "(비밀처럼 보이는 줄)", "why": NO_SECRET})
}

/// 견줄 때 쓰는 꼴: 빈칸과 문장 부호를 뺀 소문자.
pub(super) fn norm(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace() && !".,!?~'\"“”‘’·".contains(*c)).collect::<String>().to_lowercase()
}

/// 말끝을 뗀 낱말들.
pub(super) fn tokens(t: &str) -> Vec<String> {
    let plain = t.replace(['.', ',', '!', '?', '~'], " ");
    let bare = |w: &str| Some(strip(&EDGE, w)).filter(|s| !s.is_empty()).unwrap_or_else(|| w.to_string());
    plain.split_whitespace().map(bare).collect()
}

/// 이번 말과 겹치는지 볼 낱말들(끝의 조사까지 뗀다: "날씨는" → "날씨").
pub(super) fn words(t: &str) -> HashSet<String> {
    let bare = |w: String| if w.chars().count() >= 3 { strip(&JOSA, &w) } else { w };
    tokens(t).into_iter().map(bare).filter(|w| w.chars().count() >= 2).collect()
}

/// 한 낱말만 다르면 같은 것을 고쳐 말한 것으로 본다("날씨는 서울 기준" → "날씨는 부산 기준"). 세 낱말 이상일 때만.
pub(super) fn same_frame(a: &str, b: &str) -> bool {
    let (x, y) = (tokens(a), tokens(b));
    x.len() == y.len() && x.len() >= 3 && x[0] == y[0] && x.iter().zip(&y).filter(|(p, q)| p != q).count() == 1
}

/// 고쳐 쓴 같은 줄인가: 글의 80% 가 같은 차례로 겹친다. 견줄 글은 norm 을 거친 것.
pub(super) fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (all, less) = (a.len() + b.len(), a.len().min(b.len()));
    a.len() >= 4 && 10 * less >= 4 * all && 10 * common(&a, &b) >= 4 * all
}

/// 가장 긴 같은 토막을 찾고 그 앞과 뒤에서 되풀이해 센 글자 수(파이썬 difflib 과 같은 셈).
fn common(a: &[char], b: &[char]) -> usize {
    let (mut best, mut from) = (0, (0, 0));
    let mut run = vec![0usize; b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        for j in (0..b.len()).rev() {
            run[j + 1] = if *x == b[j] { run[j] + 1 } else { 0 };
            if run[j + 1] > best {
                (best, from) = (run[j + 1], (i + 1 - run[j + 1], j + 1 - run[j + 1]));
            }
        }
    }
    if best == 0 {
        return 0;
    }
    let (i, j) = from;
    best + common(&a[..i], &b[..j]) + common(&a[i + best..], &b[j + best..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_refused() {
        for s in ["집 와이파이 비밀번호는 abc123", "api_key 는 여기", "900101-1234567", "학번은 20301", "1234 5678 9012 3456"] {
            assert!(refuse(s).is_some(), "{s}");
        }
        assert!(secret(&format!("열쇠 sk-{}", "abcdefgh".repeat(4))));
        assert!(refuse("날씨는 서울 기준").is_none());
        assert!(refuse(&"가".repeat(201)).unwrap().contains("200자까지"));
    }

    #[test]
    fn each_word_finds_its_shelf() {
        let of = |t: &str| kind(t);
        assert_eq!((of("날씨는 서울 기준"), of("답은 짧게 해 줘"), of("나는 디자이너야")), ("base", "tone", "me"));
        assert_eq!((of(r"사진은 D:\사진 에 모아"), of("아침 회의는 8시 40분")), ("place", "etc"));
    }

    #[test]
    fn a_reworded_line_is_the_same_line() {
        assert!(close(&norm("날씨는 서울 기준"), &norm("날씨는 서울 기준으로")));
        assert!(!close(&norm("날씨는 서울 기준"), &norm("돈은 원화 기준")));
        assert!(same_frame("날씨는 서울 기준", "날씨는 부산 기준") && !same_frame("서울 기준", "부산 기준"));
        assert_eq!(common(&"abxcd".chars().collect::<Vec<_>>(), &"abcd".chars().collect::<Vec<_>>()), 4);
    }
}

//! 말에서 폴더 이름으로 볼 낱말을 고른다. 문장의 낱말이 어쩌다 폴더 이름과 같은 것은 이름으로 치지 않는다.
use fancy_regex::{escape, Regex};
use std::collections::HashSet;
use std::sync::LazyLock;

/// 폴더 이름으로 보지 않는 흔한 낱말.
static STOP: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("stop.txt").split_whitespace().collect());

macro_rules! rx {
    ($($(#[$doc:meta])* $name:ident = $pat:expr;)*) => { $($(#[$doc])* static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    ACTION = concat!(
        "(?i)수정|고쳐|고치|수리|고장|바꿔|개선|개편|찾아|추가|오류|버그|개발|빌드|테스트|리팩터|업데이트|작업해|편집|점검|실행|살펴|열어|검토|분석|조사|정리|검색|확인|폴더|저장소|프로젝트|코드|앱|화면|",
        r"\b(?:edit|improve|fix|change|open|build|work on|update|project|repository|folder|debug|review|check|search|refactor|add|inspect)\b"
    );
    /// 지난 일을 묻는 말. 폴더에서 할 일이 아니다.
    LOOKING_BACK = r"(?:요청\s*#\d+\s*)?결과(?:를|들|들을)?\s*(?:모아|취합|요약|정리)|진행\s*상황|어디까지";
    ON_FILES = "수정|고쳐|개발|실행|폴더|저장소|코드|빌드|테스트|파일|찾아";
    WORD = r"\w[\w.+-]{0,61}";
    QUOTED = r#"["“'‘]([^"'”’\n/\\]{2,48})[”"'’]"#;
    ATTACHED = r"^([a-zA-Z][a-zA-Z0-9_+-]{1,48})(?:수정|화면|고쳐|고치|페이지|개선|앱|홈페이지|프로젝트|폴더|버그|빌드|테스트|코드)";
    LATIN = r"^[a-zA-Z][a-zA-Z0-9_+-]{2,38}$";
    SUFFIX = "(?:프로젝트|폴더|저장소|에서|으로|관련|부터|하고|이랑|처럼|에게|는|은|를|을|에|의|도|로|가|와|과|앱)$";
    CLAUSE_END = "(?:에서|으로|부터|까지|처럼|에게|하고|인데|는데|했고|했는데|주고|되고|하면|되면|해서|돼서|하지|않고|없이|있게|없게|이나|거나|지만|니까|려고|도록|라는|하는|했던|되는|같은|있는|없는)$";
    REQUEST_PART = concat!(
        "(?:홈페이지|프로젝트|저장소|폴더|페이지|화면|코드|앱|버그|오류|에서|수정|개선|고쳐|고치|빌드|테스트|업데이트|리팩터)",
        "(?=$|[을를이가는은도와과의에]|으?로|부터|좀|해|하|줘|주|기|수정|고쳐|개선|빌드)"
    );
    PLACE = r#"(?i)^["'”’]?\s*(?:프로젝트|폴더|저장소|레포|리포|project|folder|directory|repo)"#;
    /// "X 처럼", "X 앱 같은": 고칠 것이 아니라 본받을 것
    LIKE = concat!(
        r#"^["'”’]?(?:\s*(?:앱|화면|홈페이지|페이지|사이트|프로젝트|서비스))?"#,
        r"(?:처럼|같이|만큼|보다|(?:이?랑|과|와|하고)?\s*(?:같은|비슷|똑같)|\s*(?:스타일|느낌))"
    );
}

/// 한국어 이름 뒤에 올 수 있는 것. 더 긴 낱말의 한 토막이면 이름이 아니다.
const AFTER: &str = concat!(
    r"(?=(?:에서|에게|으로|까지|부터|하고|이랑|처럼|같이|만큼|보다|이나|[을를이가은는의도와과에로만나랑]){0,2}(?:$|[^\w-])",
    "|(?:에서)?(?:앱|화면|코드|홈페이지|페이지|프로젝트|폴더|저장소|수정|고쳐|고치|개선|빌드|테스트|업데이트|버그|오류))"
);

pub fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

pub fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// 띄어쓰기와 이음표를 뺀 이름. 같은 폴더를 부르는 여러 꼴을 하나로 본다.
pub fn alias(s: &str) -> String {
    norm(s).chars().filter(|c| !c.is_whitespace() && !['_', '-', '·'].contains(c)).collect()
}

pub fn common(name: &str) -> bool {
    STOP.contains(norm(name).as_str())
}

fn stem(s: &str) -> String {
    SUFFIX.replace(s, "").into_owned()
}

/// 이름 끝에 붙은 조사를 뗀 것. 길에 적힌 폴더 이름에도 쓴다.
pub fn unsuffixed(s: &str) -> String {
    stem(s)
}

/// 폴더에서 할 만한 일을 시키는 말인가.
pub fn asks_work(text: &str) -> bool {
    has(&ACTION, text) && !(has(&LOOKING_BACK, text) && !has(&ON_FILES, text))
}

fn number(s: &str) -> bool {
    s.chars().all(char::is_numeric)
}

fn long(s: &str) -> usize {
    s.chars().count()
}

/// 부탁하는 낱말 바로 앞의 이름. 띄어 쓴 이름도 네 낱말까지 붙여 본다.
fn subjects(text: &str) -> Vec<String> {
    let found: Vec<_> = WORD.find_iter(text).flatten().take(48).collect();
    let mut out: Vec<String> = vec![];
    for (i, m) in found.iter().enumerate() {
        let Some(cut) = REQUEST_PART.find(m.as_str()).ok().flatten() else { continue };
        let mut name = m.as_str()[..cut.start()].to_string();
        let mut start = m.start();
        for j in (i.saturating_sub(3)..=i).rev() {
            if j != i {
                let gap = &text[found[j].end()..start];
                if gap.is_empty() || !gap.chars().all(char::is_whitespace) || gap.contains('\n') {
                    break;
                }
                name = format!("{} {name}", found[j].as_str()).trim().to_string();
                start = found[j].start();
            }
            let plain = |w: &str| STOP.contains(w) || STOP.contains(stem(w).as_str()) || has(&CLAUSE_END, w);
            if long(&name) > 48 || norm(&name).split_whitespace().any(plain) {
                break;
            }
            if long(&name) >= 2 && !number(&name) && !out.contains(&name) {
                out.push(name.clone());
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.split_whitespace().count()));
    out
}

/// 영어로 된 이름들. 붙어 있는 한국어 부탁("plop수정")과 조사는 뗀다.
fn latin(text: &str, quoted: &[String], subjects: &[String]) -> Vec<String> {
    let parts: Vec<String> = WORD.find_iter(text).flatten().map(|m| m.as_str().to_string()).filter(|s| long(s) >= 2).take(40).collect();
    let attached = parts.iter().filter_map(|s| ATTACHED.captures(s.as_str()).ok().flatten().map(|c| c[1].to_string()));
    let all: Vec<String> = quoted.iter().cloned().chain(attached).chain(subjects.iter().cloned()).chain(parts.iter().cloned()).collect();
    let mut out: Vec<String> = vec![];
    for s in all {
        let s = s.trim_end_matches('.').to_string();
        let bare = stem(&s);
        if common(&s) || (bare != s && common(&bare)) {
            continue;
        }
        for x in [s, bare] {
            if has(&LATIN, &x) && !common(&x) && !out.iter().any(|o| norm(o) == norm(&x)) {
                out.push(x);
            }
        }
    }
    out
}

/// 말에 나온 이름 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub key: String,
    pub name: String,
    /// "○○ 폴더", "○○ 프로젝트"처럼 폴더라고 불렀나
    pub folder: bool,
}

/// 일할 곳이나 만들 것으로 나온 이름들.
pub fn said(text: &str) -> Vec<Said> {
    let quoted: Vec<String> = QUOTED.captures_iter(text).flatten().map(|c| c[1].to_string()).collect();
    let subjects = subjects(text);
    let latin = latin(text, &quoted, &subjects);
    let mut out: Vec<Said> = vec![];
    for name in subjects.into_iter().chain(quoted).chain(latin) {
        let key = alias(&name);
        if long(&key) < 2 || out.iter().any(|s| s.key == key) || common(&name) || number(&name) {
            continue;
        }
        if let Some(folder) = mentioned(name.trim(), text) {
            out.push(Said { key, name: name.trim().into(), folder });
        }
    }
    out
}

/// 이름이 제 낱말로 서 있나("X 처럼"은 빼고). 폴더나 프로젝트라고까지 불렀으면 Some(true).
pub fn mentioned(name: &str, text: &str) -> Option<bool> {
    let korean = name.chars().last().is_some_and(|c| ('가'..='힣').contains(&c));
    let after = if korean { AFTER } else { r"(?=$|[^\w@-]|[가-힣])" };
    let re = Regex::new(&format!(r"(?i)(?<![\w=/\\.:@-]){}{after}", escape(name))).ok()?;
    let rests: Vec<&str> = re.find_iter(text).flatten().map(|m| &text[m.end()..]).filter(|r| !has(&LIKE, r)).collect();
    (!rests.is_empty()).then(|| rests.iter().any(|r| has(&PLACE, r)))
}

/// 부탁이 이 이름을 두고 한 말인가: 문장을 열거나, 프로젝트나 앱이라고 불렀다.
pub fn addressed(name: &str, text: &str) -> bool {
    let name = escape(name);
    let pat = format!(r#"(?i)^\W*{name}(?=$|\W|[가-힣])|(?<![\w-]){name}["'”’]?\s*(?:프로젝트|폴더|저장소|앱|홈페이지|사이트|코드|[~～])"#);
    Regex::new(&pat).is_ok_and(|re| has(&re, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        said(text).into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn a_name_before_a_request_is_found() {
        assert_eq!(names("유리 정원 홈페이지 고쳐 줘"), ["유리 정원 홈페이지", "유리 정원", "정원 홈페이지", "정원", "홈페이지"]);
        assert_eq!(names("dotori수정해 줘"), ["dotori"]);
        assert_eq!(names("\"달빛 서재\" 빌드해 줘"), ["달빛 서재"]);
        assert_eq!(names("달빛 서재 앱처럼 도토리 앱 만들어 줘"), ["도토리"]);
        let two = names("my-shop 결제 버그 고쳐줘 그리고 blog도 업데이트해줘");
        assert_eq!(two, ["my-shop 결제 버그", "my-shop 결제", "결제 버그", "결제", "버그", "blog도", "blog", "my-shop"]);
    }

    #[test]
    fn ordinary_words_are_not_names() {
        assert!(names("로그인 화면 오류 좀 확인해 줘").is_empty());
        assert!(names("test 폴더 정리해 줘").is_empty());
        assert!(names("하고 싶은 것 정리해 줘").is_empty());
    }

    #[test]
    fn something_to_follow_is_not_the_place() {
        assert_eq!(mentioned("dotori", "dotori 앱처럼 만들어 줘"), None);
        assert_eq!(mentioned("dotori", "dotori 폴더에서 찾아 줘"), Some(true));
        assert_eq!(mentioned("dotori", "dotori 고쳐 줘"), Some(false));
        assert_eq!(mentioned("dotori", "https://x.com/dotori 봐 줘"), None);
    }

    #[test]
    fn a_question_about_past_work_needs_no_folder() {
        assert!(!asks_work("어제 결과 모아 줘"));
        assert!(asks_work("결과 정리하는 코드 고쳐 줘"));
        assert!(!asks_work("안녕"));
    }
}

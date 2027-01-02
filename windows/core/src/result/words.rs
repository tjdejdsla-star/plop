//! 보고에 쓰면 안 되는 말 가려내기: 영어 문장, 처음 쓰는 사람에게 낯선 말, 위치와 명령(server/outgate.py 의 검사).
use super::plain::{self, has, names_only, rx, sub};
use crate::util::*;
use crate::voice;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

/// 카드의 문장에 지킬 것. 일하는 AI 의 지시문과 고쳐 쓰는 AI 의 지시문에 함께 들어간다.
pub const RULE: &str = "- 읽는 사람은 처음 쓰는 사람이다. 무엇이 어땠고 무엇을 했는지만 분명하고 쉬운 말로 쓴다. 파일 이름, 폴더 위치, 주소, 출처, 명령, 코드, 프로그래밍 낱말(함수, 서버 코드, 커밋, 빌드, 경로, 저장소, 오탐, 회귀 시험, 네이티브 등)과 영어 낱말은 쓰지 않고 일상어로 바꾼다. 외부 전송, 업데이트, 테스트, 복원처럼 널리 쓰는 말은 그대로 쓰고 지어낸 말로 풀지 않는다. 예: 'server.py 를 고침' → 'plop 이 일을 받는 부분을 고쳤어요', '오탐 3건' → '문제가 없는데 잘못 알린 것 3건'. '물음' 대신 '질문', '견주기' 대신 '비교하기'처럼 흔히 쓰는 말로 적는다(단계 이름과 중간 안내도 같다).
- 한 문장에는 한 가지 이야기만, 60자 안으로 쓴다. 더 있으면 문장을 나눈다. 읽는 사람이 겪는 일부터 쓰고 속에서 어떻게 했는지는 뺀다.";

/// 보고 수준(설정 report_level). 카드의 문장은 수준과 상관없이 늘 쉬운 말이고, 펼쳐 보는 것에 위치를 둘지만 정한다. 기본은 초급자.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Easy,
    Mid,
    Pro,
}

pub const LEVELS: [(Level, &str, &str, &str); 3] = [
    (Level::Easy, "easy", "초급자", "쉬운 말로만. 파일 위치·출처·코드 말은 빼요"),
    (Level::Mid, "mid", "중급자", "자세히 볼 때 파일 이름까지 보여요"),
    (Level::Pro, "pro", "고급자", "자세히 볼 때 위치·명령·출처까지 모두 보여요"),
];

impl Level {
    pub fn now() -> Level {
        Level::of(st(&crate::conf::get()["report_level"])).unwrap_or(Level::Easy)
    }

    pub fn of(id: &str) -> Option<Level> {
        LEVELS.iter().find(|l| l.1 == id).map(|l| l.0)
    }

    pub fn id(self) -> &'static str {
        LEVELS.iter().find(|l| l.0 == self).map(|l| l.1).unwrap_or("easy")
    }

    /// 파일 위치를 보일 만큼만 남긴 글과, 남은 것을 그대로 둘지. 고급자는 위치까지, 중급자는 이름만, 초급자는 쉬운 말로 본다.
    pub fn places(self, text: &str) -> (Cow<'_, str>, bool) {
        (if self == Level::Mid { names_only(text).into() } else { text.into() }, self != Level::Easy)
    }

    /// 기호를 걷은 한 줄.
    pub fn line(self, text: &str) -> String {
        let (text, places) = self.places(text);
        plain::one_line(&text, places)
    }
}

fn set(words: &str) -> HashSet<String> {
    words.split_whitespace().map(str::to_lowercase).collect()
}

/// 카드에 그대로 둘 이름
static EASY_KEEP: LazyLock<HashSet<String>> = LazyLock::new(|| {
    set("plop Claude Gemini Codex ChatGPT GPT Opus Sonnet Haiku Fable PC Windows Mac iPhone iPad Apple App Store TestFlight Safari
         Google Chrome Gmail Drive YouTube Instagram Telegram Notion GitHub Android AI Wi-Fi Wi Fi PDF OK")
});
/// 영어로 남아도 되는 낱말(고유한 이름, 흔한 약자)
static KEEP: LazyLock<HashSet<String>> = LazyLock::new(|| {
    set("plop Claude Code Codex Gemini Gemma Fable Opus Sonnet Haiku GPT ChatGPT OpenAI Anthropic Google LM Studio Ollama
         Mac macOS iPhone iPad iOS Apple Xcode Swift SwiftUI Safari Chrome Finder Dock Spotlight Tailscale Cloudflare
         Windows PC Edge Explorer PowerShell Terminal Outlook Excel Word Office Microsoft winget
         GitHub git Telegram YouTube Instagram Notion Slack Drive Gmail Calendar Docs Sheets Wi Fi Wi-Fi
         AI API CLI MCP URL HTML CSS JS JSON PDF SVG PNG JPG CSV MD SQL SQLite DB RAM CPU GPU SSD USB SSH VNC QR OS UI UX
         OK ID PR CI TestFlight launchd cron python python3 node npm brew pip zsh bash sh curl yt-dlp ffmpeg sips")
});

rx!(CODE, r"`[^`\n]*`");
rx!(WEB, r"https?://\S+");
rx!(PLACE, r"(?:~|/Users|/home|/tmp|/mnt|/opt|/var)/\S+|(?<![\w가-힣])[A-Za-z]:\\\S+|_AI작업실[/\\]\S+|작업실[/\\]\S+|\b\w+[/\\]\w+[/\\]\S+");
rx!(
    FILEISH,
    r"(?:~|\.{0,2})?/[\w.\-/가-힣~]+|(?<![\w가-힣])[A-Za-z]:\\\S+|[\w\-가-힣]+\.(?:py|md|html|json|js|swift|sh|txt|csv|svg|png|jpg|pdf|plist|db|tgz|log|command|rs|toml|exe|ps1|bat)\b|\b\w+_\w+\b|\b[a-z]+[A-Z]\w*\b"
);
rx!(ENGLISH, r"[A-Za-z][A-Za-z'\-]*");
rx!(KOREAN, r"[가-힣]");
rx!(
    JARGON,
    r"함수|변수|스크립트|커밋|브랜치|빌드|컴파일|파싱|정규식|엔드포인트|포트\s*\d|프로세스|토큰|백엔드|프론트엔드|프런트엔드|배포|패치|모듈|저장소|레포|디렉터리|디렉토리|경로|절대 경로|설정 파일|서버 코드|코드를|코드 |소스|로그 파일|터미널|명령어|명령을|환경 변수|의존성|라이브러리|패키지|시뮬레이터|오탐|미탐|회귀 (?:시험|테스트)|로직|네이티브|번들|렌더링|렌더러|(?:태그|기호) 원문|격리 화면|교차 검증|연속 프레임|디버그|디버깅|리팩터링|리팩토링|핸들러|콜백|파서|캐시(?!백)|쿼리|스키마|폴백|롤백|마이그레이션|파라미터|매개변수|워크트리|훅(?=[을이은의] )|\bAPI\b|\bJSON\b|\bHTML\b|\bCSS\b|\bSQL\b|\bCLI\b|\bMCP\b|\bURL\b"
);
// 문서나 기록 안의 번호(4절, 884번). 읽는 사람은 무엇인지 모른다
rx!(INNER, r"(?<![\d.])\d+\s*절(?![가-힣])|(?<![\d.,-])\d{3,}번(?!째|\s*(?:버스|출구|국도|넘|이상|반복|더|만에))");
rx!(BRAND, r"\bF[Ll][Oo][Pp]s?\b|\bflop\b|플랍");
rx!(EMPTY_PAREN, r"\(\s*[,·]?\s*\)");
rx!(GAP, r"\s+([,.)])");
rx!(SENTENCE_GAP, r"(?<=[.!?。])\s+");
// 앞 이야기가 끝나고 다른 이야기로 넘어가는 자리: "…고쳤고, " "…있는데 "
rx!(JOINT, r"([가-힣])(?:고|는데|지만|으며)[, ]");

/// 이보다 짧은 앞 이야기만으로는 무슨 말인지 모른다
const CLAUSE_MIN: usize = 12;

fn finds(re: &fancy_regex::Regex, s: &str) -> Vec<String> {
    re.find_iter(s).flatten().map(|m| m.as_str().trim().to_string()).filter(|w| !w.is_empty()).collect()
}

fn blank(re: &fancy_regex::Regex, s: &str) -> String {
    sub(re, s, |_| " ".into())
}

fn known(set: &HashSet<String>, w: &str) -> bool {
    set.contains(w.to_lowercase().trim_matches(['\'', '-']))
}

/// 처음 쓰는 사람에게 낯선 말들: 파일·코드 이름, 프로그래밍 낱말, 영어 낱말. 일 제목(title)에 있는 말은 맡긴 사람이 아는 말이라 뺀다.
pub fn hard(s: &str, title: &str) -> Vec<String> {
    let t = blank(&WEB, &blank(&CODE, s));
    let t = sub(&ENGLISH, &t, |m| if known(&EASY_KEEP, &m[0]) { " ".into() } else { m[0].to_string() });
    let mut out = finds(&FILEISH, &t);
    out.extend(finds(&JARGON, &t));
    out.extend(finds(&ENGLISH, &blank(&FILEISH, &t)).into_iter().filter(|w| w.chars().count() >= 2));
    let (mut seen, title) = (HashSet::new(), title.to_lowercase());
    out.retain(|w| !title.contains(&w.to_lowercase()) && seen.insert(w.clone()));
    out
}

/// 카드에 보이면 안 되는 것이 들었나.
pub fn techy(s: &str, title: &str) -> bool {
    !s.is_empty() && (has(&CODE, s) || has(&WEB, s) || has(&PLACE, s) || !hard(s, title).is_empty())
}

/// 문서 안 번호로만 말한 데가 있나.
pub fn numbered(s: &str) -> bool {
    has(&INNER, s)
}

/// AI 없이 할 수 있는 만큼: 코드 표시, 주소, 위치를 걷는다.
pub fn soften(s: &str) -> String {
    // 위치는 쉬운 말('글', '화면')로 바꾸는 편이 지우는 것보다 말이 된다
    let s = super::plain::inline(&sub(&WEB, s, |_| String::new()), false);
    let s = sub(&EMPTY_PAREN, &s, |_| String::new());
    let s = sub(&GAP, &one_line(&s), |m| super::plain::grp(m, 1).to_string());
    s.trim_matches([' ', ',', '·']).to_string()
}

/// 코드·주소·위치·고유한 이름을 빼고 남은 영어 낱말들.
fn english(s: &str) -> Vec<String> {
    let t = blank(&FILEISH, &blank(&WEB, &blank(&CODE, s)));
    finds(&ENGLISH, &t).into_iter().filter(|w| w.chars().count() >= 2 && !known(&KEEP, w)).collect()
}

/// 영어 문장이 섞였나. short 는 요약 한 줄처럼 짧은 글(낱말 셋이면 걸린다).
pub fn not_korean(s: &str, short: bool) -> bool {
    let words = english(s);
    if words.is_empty() || short {
        return words.len() >= 3;
    }
    let han = finds(&KOREAN, s).len() as f64;
    let latin: usize = words.iter().map(|w| w.chars().count()).sum();
    words.len() >= 6 && latin as f64 > 0.25 * (latin as f64 + han)
}

pub fn sentences(s: &str) -> Vec<String> {
    let s = one_line(s);
    let parts: Vec<String> = SENTENCE_GAP.split(&s).flatten().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    parts
}

/// 앞 이야기가 끝난 자리들. ㅆ 받침으로 맺은 말의 바로 뒤다.
fn joints(s: &str) -> Vec<usize> {
    let past = |c: char| (c as u32 - 0xAC00) % 28 == 20;
    JOINT.captures_iter(s).flatten().filter_map(|m| m.get(1)).filter(|m| m.as_str().chars().all(past)).map(|m| m.end()).collect()
}

/// 긴 문장을 앞 이야기가 끝난 자리에서 끊어 "…고쳤어요."로 맺는다.
fn clause(s: &str) -> Option<String> {
    let end = joints(s).into_iter().rfind(|e| s[..*e].chars().count() > CLAUSE_MIN)?;
    Some(format!("{}어요.", &s[..end]))
}

/// bad 에 걸리는 이야기가 나오기 전까지만 남긴 문장. 첫 이야기부터 걸리면 빈 글.
pub fn until(s: &str, bad: &fancy_regex::Regex) -> String {
    let mut from = 0;
    for to in joints(s).into_iter().chain([s.len()]) {
        if has(bad, &s[from..to]) {
            return if from > 0 { format!("{}어요.", &s[..from]) } else { String::new() };
        }
        from = to;
    }
    s.into()
}

/// n 글자 안으로. 문장이나 이야기가 끝나는 데서 자르고, 그럴 데가 없으면 낱말 뒤에 … 를 붙인다.
pub fn fit(s: &str, n: usize) -> String {
    let s = one_line(s);
    if s.chars().count() <= n {
        return s;
    }
    let mut out = String::new();
    for p in sentences(&s) {
        if out.chars().count() + p.chars().count() + 1 > n {
            break;
        }
        out = format!("{out} {p}").trim().to_string();
    }
    if !out.is_empty() {
        return out;
    }
    clause(&head(&s, n)).unwrap_or_else(|| {
        let s = head(&s, n - 1);
        format!("{}…", s.rsplit_once(' ').map_or(s.as_str(), |x| x.0).trim_end_matches([' ', ',', '·']))
    })
}

/// 앱 이름은 plop. 나머지 말투는 voice 가 맞춘다.
pub fn brand(s: &str) -> String {
    voice::polish(&sub(&BRAND, s, |_| "plop".into()), false)
}

/// 사람에게 보이는 글: 이름을 맞추고 해요체로.
pub fn say(s: &str) -> String {
    voice::polish(&sub(&BRAND, s, |_| "plop".into()), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_words_are_noticed() {
        for bad in ["server.py 를 고쳤어요", r"C:\Users\kim\a 를 봤어요", "오탐 3건을 없앴어요", "번들을 줄였어요", "userName 을 고쳤어요"]
        {
            assert!(techy(bad, ""), "{bad}");
        }
        for fine in ["iPhone 과 PC 에서 잘 보여요", "TestFlight 와 GitHub 를 봤어요", "캐시백을 받았어요"] {
            assert!(!techy(fine, ""), "{fine}");
        }
        assert!(techy("Oven 을 고쳤어요", "") && !techy("Oven 을 고쳤어요", "oven 소리 고치기"), "맡긴 사람이 쓴 말은 안다");
        assert_eq!(soften("보고서(`drafts/a.md`)를 썼어요"), "보고서를 썼어요");
        assert_eq!(soften("`drafts/a.md` 를 썼어요"), "글을 썼어요");
        assert_eq!(soften("사과 · 배 · 감을 샀어요"), "사과 · 배 · 감을 샀어요");
    }

    #[test]
    fn numbers_only_the_writer_knows_are_noticed() {
        assert!(numbered("점검표 4절 884번 첫 줄이 사실과 달라요"));
        for fine in ["146번 버스를 타요", "100번째 글", "010-1234-567번", "제2절에서", "120번 넘게"] {
            assert!(!numbered(fine), "{fine}");
        }
    }

    #[test]
    fn two_stories_in_one_sentence_are_told_apart() {
        let two = "목록을 누르면 바로 열리게 고쳤고, 옛 화면이 잠깐 보이던 것도 없앴으며, 그 밖에 글자가 겹치던 곳과 단추가 밀리던 곳까지 맞췄어요";
        assert_eq!(fit(two, 60), "목록을 누르면 바로 열리게 고쳤고, 옛 화면이 잠깐 보이던 것도 없앴어요.");
        assert!(fit("받침이 있었고 다음 말", 9).ends_with('…'), "앞 이야기가 너무 짧다");
        let wait = fancy_regex::Regex::new("기다").unwrap();
        assert_eq!(until("웹은 고쳤고, 앱은 기다려요.", &wait), "웹은 고쳤어요.");
        assert_eq!([until("앱은 기다려요.", &wait), until("웹은 고쳤고, 앱도 고쳤어요.", &wait)], ["", "웹은 고쳤고, 앱도 고쳤어요."]);
    }

    #[test]
    fn english_sentences_are_noticed() {
        assert!(not_korean("I fixed the login page", true));
        assert!(!not_korean("Claude Code 와 GitHub 를 이었어요", true));
        assert!(!not_korean("로그인 화면 login page 를 고쳤어요", false));
    }

    #[test]
    fn long_text_is_cut_at_a_sentence() {
        let s = "첫 문장이에요. 둘째 문장이에요. 셋째 문장이에요.";
        assert_eq!(fit(s, 20), "첫 문장이에요. 둘째 문장이에요.");
        assert_eq!(fit("아주 긴 한 문장이 이어져요", 8), "아주 긴 한…");
    }
}

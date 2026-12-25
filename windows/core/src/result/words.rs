//! 보고에 쓰면 안 되는 말 가려내기: 영어 문장, 처음 쓰는 사람에게 낯선 말, 위치와 명령(server/outgate.py 의 검사).
use super::plain::{has, rx, sub};
use crate::util::*;
use crate::voice;
use std::collections::HashSet;
use std::sync::LazyLock;

/// 보고 수준(설정 report_level). 기본은 초급자.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Easy,
    Mid,
    Pro,
}

pub const LEVELS: [(Level, &str, &str, &str); 3] = [
    (Level::Easy, "easy", "초급자", "쉬운 말로만. 파일 위치·출처·코드 말은 빼요"),
    (Level::Mid, "mid", "중급자", "파일 이름까지 보여요"),
    (Level::Pro, "pro", "고급자", "위치·명령·출처까지 모두 보여요"),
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

    /// 파일 위치를 그대로 보이나
    pub fn places(self) -> bool {
        self == Level::Pro
    }

    /// 일하는 AI 의 지시문에 넣을 말
    pub fn rule(self) -> &'static str {
        match self {
            Level::Easy => "- 읽는 사람은 처음 쓰는 사람이다. 무엇이 어땠고 무엇을 했는지만 분명하고 쉬운 말로 쓴다. 파일 이름, 폴더 위치, 주소, 출처, 명령, 코드, 프로그래밍 낱말(함수, 서버 코드, 커밋, 빌드, 경로, 저장소 등)과 영어 낱말은 쓰지 않고 일상어로 바꾼다. 예: 'server.py 를 고침' → 'plop 이 일을 받는 부분을 고쳤어요'.",
            Level::Mid => "- 파일 이름은 써도 되지만 긴 폴더 위치, 주소, 코드, 명령은 쓰지 않는다.",
            Level::Pro => "- 파일 이름, 위치, 명령을 그대로 써도 된다.",
        }
    }
}

fn set(words: &str) -> HashSet<String> {
    words.split_whitespace().map(str::to_lowercase).collect()
}

/// 초급자에게도 그대로 둘 이름
static EASY_KEEP: LazyLock<HashSet<String>> =
    LazyLock::new(|| set("plop Claude Gemini Codex ChatGPT PC Windows Mac iPhone iPad Apple Google YouTube Instagram Telegram AI Wi-Fi Wi Fi PDF OK"));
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
    r"함수|변수|스크립트|커밋|브랜치|빌드|컴파일|파싱|정규식|엔드포인트|포트\s*\d|프로세스|토큰|백엔드|프론트엔드|프런트엔드|배포|패치|모듈|저장소|레포|디렉터리|디렉토리|경로|절대 경로|설정 파일|서버 코드|코드를|코드 |소스|로그 파일|터미널|명령어|명령을|환경 변수|의존성|라이브러리|패키지|시뮬레이터|\bAPI\b|\bJSON\b|\bHTML\b|\bCSS\b|\bSQL\b|\bCLI\b|\bMCP\b|\bURL\b"
);
// 문서나 기록 안의 번호(4절, 884번). 읽는 사람은 무엇인지 모른다
rx!(INNER, r"(?<![\d.])\d+\s*절(?![가-힣])|(?<![\d.,-])\d{3,}번(?!째|\s*(?:버스|출구|국도|넘|이상|반복|더|만에))");
rx!(BRAND, r"\bF[Ll][Oo][Pp]s?\b|\bflop\b|플랍");
rx!(EMPTY_PAREN, r"\(\s*[,·]?\s*\)");
rx!(GAP, r"\s+([,.·)])");
rx!(SENTENCE_GAP, r"(?<=[.!?。])\s+");

fn finds(re: &fancy_regex::Regex, s: &str) -> Vec<String> {
    re.find_iter(s).flatten().map(|m| m.as_str().trim().to_string()).filter(|w| !w.is_empty()).collect()
}

fn blank(re: &fancy_regex::Regex, s: &str) -> String {
    sub(re, s, |_| " ".into())
}

fn known(set: &HashSet<String>, w: &str) -> bool {
    set.contains(w.to_lowercase().trim_matches(['\'', '-']))
}

/// 처음 쓰는 사람에게 낯선 말들: 파일·코드 이름, 프로그래밍 낱말, 영어 낱말.
pub fn hard(s: &str) -> Vec<String> {
    let t = blank(&WEB, &blank(&CODE, s));
    let t = sub(&ENGLISH, &t, |m| if known(&EASY_KEEP, &m[0]) { " ".into() } else { m[0].to_string() });
    let mut out = finds(&FILEISH, &t);
    out.extend(finds(&JARGON, &t));
    out.extend(finds(&ENGLISH, &blank(&FILEISH, &t)).into_iter().filter(|w| w.chars().count() >= 2));
    let mut seen = HashSet::new();
    out.retain(|w| seen.insert(w.clone()));
    out
}

/// 이 수준에서 보이면 안 되는 것이 들었나.
pub fn techy(s: &str, level: Level) -> bool {
    if s.is_empty() || level == Level::Pro {
        return false;
    }
    has(&CODE, s) || has(&WEB, s) || has(&PLACE, s) || (level == Level::Easy && !hard(s).is_empty())
}

/// 문서 안 번호로만 말한 데가 있나.
pub fn numbered(s: &str, level: Level) -> bool {
    level != Level::Pro && has(&INNER, s)
}

/// AI 없이 할 수 있는 만큼: 코드 표시, 주소, 위치를 걷는다.
pub fn soften(s: &str, level: Level) -> String {
    if level == Level::Pro {
        return s.into();
    }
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

/// n 글자 안으로. 문장이 끝나는 데서 자르고, 첫 문장부터 길면 … 를 붙인다.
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
    if out.is_empty() {
        cut(&s, n)
    } else {
        out
    }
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
        assert!(techy("server.py 를 고쳤어요", Level::Easy));
        assert!(techy(r"C:\Users\kim\a 를 봤어요", Level::Mid));
        assert!(!techy("iPhone 과 PC 에서 잘 보여요", Level::Easy));
        assert!(!techy("server.py 를 고쳤어요", Level::Mid));
        assert!(!techy("server.py 를 고쳤어요", Level::Pro));
        assert_eq!(soften("보고서(`drafts/a.md`)를 썼어요", Level::Easy), "보고서를 썼어요");
        assert_eq!(soften("`drafts/a.md` 를 썼어요", Level::Easy), "글을 썼어요");
    }

    #[test]
    fn numbers_only_the_writer_knows_are_noticed() {
        assert!(numbered("점검표 4절 884번 첫 줄이 사실과 달라요", Level::Easy));
        assert!(!numbered("점검표 4절이 달라요", Level::Pro));
        for fine in ["146번 버스를 타요", "100번째 글", "010-1234-567번", "제2절에서", "120번 넘게"] {
            assert!(!numbered(fine, Level::Easy), "{fine}");
        }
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

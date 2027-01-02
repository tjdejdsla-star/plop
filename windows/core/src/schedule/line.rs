//! 받은 한 줄이 예약인지 읽는다(server/schedule.py read_line, _extras, _remind_text).
use super::row::{Checks, More, New, REMIND, RUN};
use super::when::{self, Rule, When};
use crate::prelude::*;
use crate::rules::{self, Kind};
use fancy_regex::Regex;
use std::sync::LazyLock;

type Captures<'t> = fancy_regex::Captures<'t, str>;

/// 줄 끝에 붙어도 되는 것
pub const END: &str = r"[\s.!~?？요]*$";
const KOREAN: &str = when::NUMBERS;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&$pat.replace("{N}", KOREAN).replace("{END}", END)).unwrap());)*
    };
}

rx! {
    // 알림: "열쇠 반납하라고 알려 줘", "회의 알림 줘", "깨워 줘"
    TOLD = r"^(.{1,200}?)\s*(하라고|으라고|이라고|라고|다고|자고)\s*(?:나한테\s*|나에게\s*)?(?:알려|말해|얘기해|알림|깨워)\s*(?:줘|주세요|줄래){END}";
    BELL = r"^(.{1,200}?)\s*(?:알림|알람)\s*(?:해|보내|울려|맞춰)?\s*(?:줘|주세요|줄래){END}";
    WAKE = r"^(?:나\s*)?(?:좀\s*)?깨워\s*(?:줘|주세요|줄래){END}";
    // "붙이라고"는 움직임, "쉬는 날이라고"는 이름
    I_VERB = r"(?:붙|끓|줄|먹|높|녹|섞|들|모|움직)$";
    // "꺼내라고"는 움직임, "회의라고"는 이름
    VERB = r"[가오자사보주내기시나치리우쓰끄켜르지추구꾸누루]$";
    // "온도 재라고"는 움직임, "전세라고"·"만두라고"는 이름: 이름의 끝에도 흔한 소리는 한 글자로 떨어져 있을 때만
    SHORT_VERB = r"(?:^|\s)(?:안\s*|못\s*)?[재빼깨캐매세떼메째대싸까따짜파타두서펴개베뛰쉬]$";
    TIMES = r"[\s,]*(?:총\s*)?(\d{1,3}|{N})\s*번(?:만|까지만)\s*";
    UNTIL = r"[\s,]*((?:\d{1,2}\s*월\s*)?\d{1,2}\s*일|이번\s*주|이번\s*달|다음\s*주|다음\s*달|올해|연말)\s*까지(?:만)?\s*";
    FOR = r"[\s,]*(\d{1,3}|{N})\s*(일|주|달|개월)\s*동안(?:만)?\s*";
    QUIET = r"(?:달라진|바뀐|변한)\s*(?:게|것이|거|점이|것)?\s*없으면\s*(?:조용히|알리지\s*말고|알림\s*없이|알리지\s*마)";
    CHECK_FILE = r"((?:~[\\/]|/|[A-Za-z]:[\\/])[^\s,]+)\s*(?:파일|폴더)?\s*(?:이|가)?\s*(?:바뀌면|바뀌었으면|달라지면|달라졌으면)";
    CHECK_URL = r"(https?://[^\s,]+)\s*(?:페이지|주소)?\s*(?:이|가)?\s*(?:바뀌면|바뀌었으면|달라지면|달라졌으면)";
    CHECK_MAIL = r"새\s*메일(?:이)?\s*(?:오면|왔으면|있으면)";
    PROJECT = r"(?:^|\s)([^\s,]{1,30})\s*프로젝트(?:에서|에|로)\s";
    // 사용자가 한 말에 때나 예약 얘기가 있는가
    TIMED = concat!(
        r"(?i)\d+\s*(?:시|분|일|월|주|개월|년|초)|매[일주달월년번]|매시간|마다|내일|모레|글피|오늘|이따|나중|다음\s*[주달날]|주말|평일|월말|월초|연말|[월화수목금토일]요일|",
        r"아침|점심|저녁|새벽|밤|오전|오후|정오|자정|전날|당일|날(?!씨)|(?<!어)때|(?:되|지나|끝나|시작하|열리|오)면|예약|일정|알림|깨워|챙겨|",
        r"every|daily|weekly|monthly|tomorrow|tonight|later|remind|when|schedule|\bat\s+\d|\bin\s+\d"
    );
    MONTH_DAY = r"(?<![\d/])(\d{1,2})/(\d{1,2})(?![\d/])";
}

pub fn has(re: &Regex, t: &str) -> bool {
    re.is_match(t).unwrap_or(false)
}

pub fn find<'t>(re: &Regex, t: &'t str) -> Option<Captures<'t>> {
    re.captures(t).ok().flatten()
}

/// 때나 예약 얘기가 있는 말인가. 링크나 웹처럼 남이 쓴 글을 읽은 차례에, 그 글이 시켜서 생긴 예약을 가려내는 데 쓴다.
/// 주소에 든 낱말(dailymail, /remind)은 때를 말한 것이 아니라서 빼고 본다.
pub fn asks_time(said: &str) -> bool {
    let words: Vec<&str> = said.split_whitespace().filter(|w| !w.contains("://")).collect();
    has(&TIMED, &words.join(" "))
}

/// "약 먹으라고"의 알릴 말은 "약 먹기", "회의 있다고"는 "회의 있다", "쉬는 날이라고"는 "쉬는 날".
fn told(said: &str, tail: &str) -> String {
    match tail {
        "으라고" => format!("{said}기"),
        // 받침이 있는 이름에는 "이라고"가 붙으므로 "문 열라고"는 움직임이다
        "라고" if jong(said) || has(&VERB, said) || has(&SHORT_VERB, said) => format!("{said}기"),
        "이라고" if has(&I_VERB, said) => format!("{said}이기"),
        "다고" => format!("{said}다"),
        "자고" => format!("{said}자"),
        _ => said.into(),
    }
}

/// 알림이면 알릴 말.
pub fn remind_text(rest: &str) -> Option<String> {
    let t = rest.trim();
    let text = match (find(&TOLD, t), find(&BELL, t)) {
        (Some(c), _) => told(&c[1], &c[2]),
        (_, Some(c)) => c[1].to_string(),
        _ if has(&WAKE, t) => "일어날 시간이에요".into(),
        _ => return None,
    };
    Some(text.trim_matches([' ', ',', '.']).to_string())
}

/// 때를 뗀 나머지가 혼자서도 부탁으로 서는가("내일 9시에 회의 있어"는 예약이 아니다).
pub fn actionable(rest: &str) -> bool {
    rules::kind(rest) == Kind::Task || rules::tells(rest)
}

/// 사람이 적은 때를 읽는 꼴로: "12/24 9:00" → "12월 24일 9:00".
pub fn phrase(at: &str) -> String {
    MONTH_DAY.replace_all(&one_line(at), "${1}월 ${2}일").into_owned()
}

fn cut_out(t: &str, c: &Captures) -> String {
    let (a, b) = c.get(0).map_or((0, 0), |m| (m.start(), m.end()));
    one_line(&format!("{} {}", &t[..a], &t[b..]))
}

/// 글에 붙은 덧말.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    pub more: More,
    pub quiet: bool,
    pub checks: Checks,
    pub project: Option<String>,
}

/// '언제까지·몇 번만'은 떼고, '바뀌었으면·조용히·프로젝트에서'는 남긴 채 읽는다 → (남은 글, 덧말).
pub fn extras(s: &Store, line: &str, now: f64) -> (String, Extras) {
    let (mut t, mut got) = (one_line(line), Extras::default());
    let number = |c: &Captures| when::count(&c[1]).filter(|n| *n >= 1);
    if let Some((c, n)) = find(&TIMES, &t).and_then(|c| number(&c).map(|n| (c, n))) {
        (got.more.max_runs, t) = (Some(n), cut_out(&t, &c));
    }
    if let Some(c) = find(&UNTIL, &t) {
        if let Some(end) = when::until(&c[1], now) {
            (got.more.until, t) = (Some(end), cut_out(&t, &c));
        }
    } else if let Some((c, n)) = find(&FOR, &t).and_then(|c| number(&c).map(|n| (c, n))) {
        let days = n * match &c[2] {
            "일" => 1,
            "주" => 7,
            _ => 30,
        };
        if days <= 366 {
            (got.more.until, t) = (Some(now + days as f64 * 86400.0), cut_out(&t, &c));
        }
    }
    got.quiet = has(&QUIET, &t);
    got.checks.url = find(&CHECK_URL, &t).map(|c| c[1].to_string());
    got.checks.file = find(&CHECK_FILE, &t).filter(|_| got.checks.url.is_none()).map(|c| c[1].to_string());
    got.checks.mail = has(&CHECK_MAIL, &t);
    got.project = find(&PROJECT, &t).filter(|c| crate::threads::projects::find(s, &c[1]).is_some()).map(|c| c[1].to_string());
    (t.trim_matches([' ', ',']).to_string(), got)
}

/// 한 줄이 예약이면 읽는다. lenient 는 예약하려는 말임을 이미 아는 때.
pub fn read(s: &Store, line: &str, lenient: bool, now: f64) -> Option<New> {
    if rules::is_mine(line) || rules::is_feedback(line) {
        return None; // "내일 3시에 병원 가야 해"는 일정
    }
    let line = when::dates_in_words(line);
    let (bare, got) = extras(s, &line, now);
    // 한 번짜리에 '언제까지·몇 번'은 뜻이 없으니 원래 글로 읽는다
    let odd = |rule: &Rule| !rule.repeats() && (got.more.until.is_some() || got.more.max_runs.is_some());
    let first = (got != Extras::default()).then(|| when::find_in(&bare, now, lenient)).flatten().filter(|f| !odd(&f.when.rule));
    let (found, got) = match first {
        Some(f) => (f, got),
        None => (when::find_in(&line, now, lenient)?, Extras::default()),
    };
    let remind = remind_text(&found.rest);
    if remind.is_none() && !found.lenient && !lenient && !actionable(&found.rest) {
        return None;
    }
    let kind = if remind.is_some() { REMIND } else { RUN };
    Some(New { more: got.more, quiet: got.quiet, checks: got.checks, project: got.project, ..New::of(&remind.unwrap_or(found.rest), found.when, kind) })
}

/// 때만 적은 칸("매일 아침 8시, 10번만") → 때와 끝. 한 번짜리에는 '언제까지·몇 번'이 뜻이 없다.
pub fn read_when(s: &Store, at: &str, now: f64) -> Option<(When, More)> {
    let (bare, got) = extras(s, &phrase(at), now);
    let when = when::read(&bare, now)?;
    let more = if when.rule.repeats() { got.more } else { More::default() };
    Some((when, more))
}

/// 때를 따로 적은 것(화면의 when, 대화 AI 의 앞 칸)과 할 일로 만든다. 할 일 글의 '바뀌었으면·조용히·프로젝트에서'도 읽는다.
pub fn with_when(s: &Store, at: &str, what: &str, kind: &'static str, now: f64) -> Option<New> {
    let ((when, more), (_, inner)) = (read_when(s, at, now)?, extras(s, what, now));
    Some(New { more, quiet: inner.quiet, checks: inner.checks, project: inner.project, ..New::of(what.trim(), when, kind) })
}

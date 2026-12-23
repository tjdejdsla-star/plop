//! AI 가 낸 끝 글에서 무엇이 잘못됐는지 가린다(server/engines/base.py).
//! 프로그램마다 오류를 알리는 법이 달라, 정상으로 끝난 것처럼 보이는 한도 안내와 빈 답까지 여기서 걸러 낸다.
use super::{Fail, Outcome};
use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;

fn words(pattern: &str) -> Regex {
    RegexBuilder::new(pattern).case_insensitive(true).build().unwrap()
}

static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"usage limit|rate limit|limit reached|hit your [\w\- ]*limit|5-hour limit|weekly limit|out of (extra )?usage|overloaded|quota|RESOURCE_EXHAUSTED|too many requests|\b429\b",
    )
});
static BILLING: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"credit balance is too low|insufficient (?:credit|balance|funds)|purchase (?:more )?credits|add (?:more )?credits|payment required|billing (?:issue|error|problem)|\b402\b",
    )
});
static LOGIN: LazyLock<Regex> =
    LazyLock::new(|| words(r"/login|not logged in|invalid api key|authentication|OAuth token|unauthorized|sign in|UNAUTHENTICATED|\b401\b"));
/// 정상 답 속의 "quota", "429" 같은 낱말에 걸리지 않게 안내문 꼴만 본다.
static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"quota (reached|exceeded|exhausted)|usage limit|rate limit (reached|exceeded)|limit reached|hit your [\w\- ]*limit|out of (extra )?usage|RESOURCE_EXHAUSTED|too many requests",
    )
});
static RESET: LazyLock<Regex> = LazyLock::new(|| words(r"(?:resets?|try again|retry|available)(?: again)? in ((?:\s*\d+\s*[a-z]+,?(?: and)?)+)"));
static SPAN: LazyLock<Regex> = LazyLock::new(|| words(r"(\d+)\s*([a-z]+)"));
static SUMMARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*요약\s*[:：]").unwrap());

fn korean(s: &str) -> bool {
    s.chars().any(|c| ('가'..='힣').contains(&c))
}

/// 오류 글에서 종류를 짐작한다.
pub fn classify(why: &str) -> Fail {
    if billing(why) || LIMIT.is_match(why) {
        Fail::Limit
    } else if LOGIN.is_match(why) {
        Fail::Login
    } else {
        Fail::Other
    }
}

/// 종량제 열쇠의 충전 잔액이 바닥났나. 한도처럼 쉬게 하고 다른 AI 로 넘긴다.
pub fn billing(why: &str) -> bool {
    BILLING.is_match(why)
}

/// 정상으로 끝난 답이 사실은 한도 안내뿐인가. plop 의 답은 한국어이고 끝에 "요약:" 이 붙으므로, 한글 없는 짧은 안내문만 걸린다.
fn limit_notice(text: &str) -> bool {
    if SUMMARY.is_match(text) {
        return false;
    }
    let last = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    !last.is_empty() && last.chars().count() <= 300 && !korean(last) && NOTICE.is_match(last)
}

/// 안내문에 적힌 "풀릴 때까지"(초): "Resets in 1h13m29s" → 4409
pub fn reset_in(why: &str) -> Option<f64> {
    let span = RESET.captures(why)?.get(1)?.as_str();
    let mut sec = 0u64;
    for c in SPAN.captures_iter(span) {
        let unit = match c[2].to_lowercase().as_str() {
            "d" | "day" | "days" => 86400,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            _ => break,
        };
        sec = sec.saturating_add(c[1].parse::<u64>().unwrap_or(0).saturating_mul(unit));
    }
    (1..=8 * 86400).contains(&sec).then_some(sec as f64)
}

/// 끝난 결과를 마지막으로 본다: 한도 안내만 온 것과 빈 답은 끝남이 아니다.
pub fn settle(mut out: Outcome) -> Outcome {
    let text = out.text.trim().to_string();
    let short = text.chars().count() <= 300 && !korean(&text);
    let fail = match () {
        _ if billing(&text) && (!out.ok() || short) => Fail::Limit,
        _ if out.ok() && limit_notice(&text) => Fail::Limit,
        _ if out.ok() && text.is_empty() && out.data.is_none() => Fail::Down,
        _ => return out,
    };
    out.fail = Some(fail);
    if out.why.is_empty() {
        out.why = if text.is_empty() { "빈 답이 왔어요.".into() } else { text };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Outcome {
        settle(Outcome { text: text.into(), ..Default::default() })
    }

    #[test]
    fn a_limit_notice_is_not_an_answer() {
        assert_eq!(answer("⚠ Individual quota reached. Resets in 1h13m29s.").fail, Some(Fail::Limit));
        assert_eq!(answer("Credit balance is too low").fail, Some(Fail::Limit));
        assert_eq!(answer("").fail, Some(Fail::Down));
        assert_eq!(answer("사용 한도(usage limit)는 다섯 시간마다 풀려요.").fail, None);
        assert_eq!(answer("Rate limit exceeded 를 고쳤음\n요약: rate limit exceeded").fail, None);
    }

    #[test]
    fn kinds_of_trouble() {
        assert_eq!(classify("You've hit your 5-hour limit · resets 10:20am"), Fail::Limit);
        assert_eq!(classify("Not logged in · Please run /login"), Fail::Login);
        assert_eq!(classify("402 payment required"), Fail::Limit);
        assert_eq!(classify("something else"), Fail::Other);
    }

    #[test]
    fn the_wait_is_read_from_the_notice() {
        assert_eq!(reset_in("Resets in 1h13m29s"), Some(4409.0));
        assert_eq!(reset_in("try again in 5 minutes and 10 seconds."), Some(310.0));
        assert_eq!(reset_in("available in 3 bananas"), None);
        assert_eq!(reset_in("resets 10:20am"), None);
    }
}

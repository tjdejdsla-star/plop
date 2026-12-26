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
/// 인터넷이 끊겼거나 회사 서버가 받지 않는다.
static NETWORK: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"error sending request|stream disconnected|unable to connect|fetch failed|connection[ _](?:error|refused|reset|closed|failed)|network (?:error|is unreachable)|could not resolve|getaddrinfo|dns error|dial tcp|no such host|\b(?:ECONNREFUSED|ECONNRESET|ENOTFOUND|ETIMEDOUT|EAI_AGAIN|ENETUNREACH|EHOSTUNREACH)\b",
    )
});
/// 정상 답 속의 "quota", "429" 같은 낱말에 걸리지 않게 안내문 꼴만 본다.
static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"quota (reached|exceeded|exhausted)|usage limit|rate limit (reached|exceeded)|limit reached|hit your [\w\- ]*limit|out of (extra )?usage|RESOURCE_EXHAUSTED|too many requests",
    )
});
/// Gemini 는 시작하지 못한 까닭도 답 자리에 적고 정상으로 끝낸다: "⚠ failed to construct executor: …"
static NOT_BEGUN: LazyLock<Regex> = LazyLock::new(|| words(r"^⚠\s*(?:error|failed to|could not|cannot|unable to)\b"));
static RESET: LazyLock<Regex> = LazyLock::new(|| words(r"(?:resets?|try again|retry|available)(?: again)? (?:in|after) ((?:\s*\d+\s*[a-z]+,?(?: and)?)+)"));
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
    } else if offline(why) {
        Fail::Down
    } else {
        Fail::Other
    }
}

/// 인터넷이 끊긴 탓인가. 다시 물어도 같고, 하던 대화는 그대로 살아 있다.
pub fn offline(why: &str) -> bool {
    NETWORK.is_match(why)
}

/// AI 가 정해진 낱말이나 HTTP 번호로 알려 준 까닭. 글보다 이것이 정확하다. 모르는 것이면 None.
pub fn named(error: &str, status: i64) -> Option<Fail> {
    match (error, status) {
        ("authentication_failed" | "oauth_org_not_allowed", _) | (_, 401) => Some(Fail::Login),
        ("rate_limit" | "overloaded" | "billing_error", _) | (_, 402 | 429 | 529) => Some(Fail::Limit),
        ("server_error", _) | (_, 500..=599) => Some(Fail::Down),
        _ => None,
    }
}

/// 종량제 열쇠의 충전 잔액이 바닥났나. 한도처럼 쉬게 하고 다른 AI 로 넘긴다.
pub fn billing(why: &str) -> bool {
    BILLING.is_match(why)
}

/// 정상으로 끝난 답이 사실은 한도 안내뿐인가. plop 의 답은 한국어이고 끝에 "요약:" 이 붙으므로, 한글 없는 짧은 안내문만 걸린다.
pub fn limit_notice(text: &str) -> bool {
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

/// 끝난 결과를 마지막으로 본다: 한도 안내만 온 것, 시작하지 못했다는 말, 빈 답은 끝남이 아니다.
pub fn settle(mut out: Outcome) -> Outcome {
    let text = out.text.trim().to_string();
    let short = text.chars().count() <= 300 && !korean(&text);
    let fail = match () {
        _ if billing(&text) && (!out.ok() || short) => Fail::Limit,
        _ if out.ok() && limit_notice(&text) => Fail::Limit,
        _ if out.ok() && text.is_empty() && out.data.is_none() => Fail::Down,
        _ if out.ok() && NOT_BEGUN.is_match(&text) && !korean(&text) => match classify(&text) {
            Fail::Other => Fail::Down,
            known => known,
        },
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
    fn a_run_that_never_began_is_not_an_answer() {
        let cut = answer("⚠ failed to construct executor: fetching models: dial tcp: lookup example.com: no such host");
        assert!(cut.fail == Some(Fail::Down) && cut.offline());
        assert_eq!(answer("⚠ failed to construct executor: unknown component").fail, Some(Fail::Down));
        assert_eq!(answer("⚠ Failed to 로 시작하는 줄을 지웠어요.").fail, None);
        assert_eq!(answer("The build failed to start, so I fixed the path.").fail, None);
    }

    #[test]
    fn kinds_of_trouble() {
        assert_eq!(classify("You've hit your 5-hour limit · resets 10:20am"), Fail::Limit);
        assert_eq!(classify("Not logged in · Please run /login"), Fail::Login);
        assert_eq!(classify("402 payment required"), Fail::Limit);
        assert_eq!(classify("something else"), Fail::Other);
    }

    #[test]
    fn an_unreachable_server_is_not_a_refusal() {
        for why in [
            "error sending request for url (https://auth.openai.com/oauth/token)",
            "stream disconnected before completion: error sending request",
            "API Error: Unable to connect to API (ECONNREFUSED)",
            "getaddrinfo ENOTFOUND api.anthropic.com",
            "API Error: Something new | success | connection_failed",
        ] {
            assert_eq!(classify(why), Fail::Down, "{why}");
        }
    }

    #[test]
    fn a_named_reason_is_taken_as_it_is() {
        assert_eq!(named("authentication_failed", 0), Some(Fail::Login));
        assert_eq!(named("", 429), Some(Fail::Limit));
        assert_eq!(named("server_error", 503), Some(Fail::Down));
        assert_eq!(named("unknown", 0), None);
    }

    #[test]
    fn the_wait_is_read_from_the_notice() {
        assert_eq!(reset_in("Resets in 1h13m29s"), Some(4409.0));
        assert_eq!(reset_in("try again in 5 minutes and 10 seconds."), Some(310.0));
        assert_eq!(reset_in("Your quota will reset after 87h32m6s."), Some(315126.0));
        assert_eq!(reset_in("available in 3 bananas"), None);
        assert_eq!(reset_in("resets 10:20am"), None);
    }
}

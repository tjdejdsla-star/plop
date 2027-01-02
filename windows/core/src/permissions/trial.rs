//! Super 에서 묻지 않고 지나가는 가벼운 전송: 다른 사람에게 가지 않고, 남겨도 되돌리기 어렵지 않은 시험.
//!
//!   web     짧은 글을 적힌 그대로 한 번 보내 보는 curl
//!   code    시험용 주소에만 보내 보는 코드
//!   dry     올리는 흉내만 내는 연습 실행
//!
//! 시험이라고 주소나 글에 적혀 있고, 무엇을 어디로 보내는지 다 보일 때만 가볍다. 하나라도 모르면 하던 대로 확인한다.
//! 연결된 서비스에서 내 자료에만 적는 것은 own 이 본다.
use super::shell::progs::{self, git_args, has, plain};
use super::shell::{Prog, Scan};
use super::web::{carries, HOST};
use regex::Regex;
use std::sync::LazyLock;

/// 이보다 긴 글은 시험으로 보기 어렵다
const SHORT: usize = 600;

macro_rules! pat {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}
// 받은 것을 그대로 돌려주거나 아무 데도 닿지 않는, 시험하라고 있는 곳
pat!(
    BENCH,
    r"(?i)^(?:(?:[\w-]+\.)*(?:httpbin\.org|httpbingo\.org|postman-echo\.com|example\.(?:com|org|net)|reqres\.in|jsonplaceholder\.typicode\.com)|(?:[\w-]+\.)+(?:test|example|invalid))$"
);
// 주소 앞에 붙은 이름과 주소의 한 칸이 시험이라고 말하는 것. latest, contest 처럼 섞인 말은 칸이 달라 걸리지 않는다
pat!(TRY_HOST, r"^(?:test|testing|staging|stage|stg|sandbox)$");
pat!(TRY_PATH, r"(?i)^(?:ping|pong|echo|health|healthz|health-?check|test|testing|dry-?run|sandbox)$");
// 시험이라고 켜 둔 칸: "test": true, dry_run=1, mode=sandbox
pat!(
    TRY_FLAG,
    r"(?i)(?:^|[^a-z0-9_])(?:(?:is_?)?(?:test|testing|test_?mode|dry[_-]?run|sandbox)[\x22']?\s*[:=]\s*[\x22']?(?:true|1|yes|on)|(?:mode|env|environment)[\x22']?\s*[:=]\s*[\x22']?(?:test|testing|sandbox|staging))(?:[^a-z0-9_]|$)"
);
// 시험이라고 적혀 있어도 사람에게 닿거나, 돈이 오가거나, 남에게 보이거나, 되돌리기 어려운 곳
pat!(
    REACHES,
    concat!(
        r"(?i)(?:^|[^a-z])(?:slack|discord|telegram|t\.me|kakao|line\.me|whatsapp|twilio|sendgrid|mail|e-?mail|postmark|resend|brevo|solapi|aligo|push|ntfy|onesignal|zapier|ifttt",
        r"|twitter|x\.com|facebook|instagram|threads|linkedin|reddit|github|gitlab|notion|stripe|paypal|toss|portone|iamport|naverpay",
        r"|webhook|hook|notif|sms|message|msg|send|invit|contact|inquir|comment|repl(?:y|ies)|share|post|order|pay|checkout|charge|refund|transfer|purchase|billing|subscri",
        r"|reserv|booking|donat|cancel|reset|setting|review|vote|deploy|publish|release|delete|remove|admin|log-?in|sign-?(?:in|up)|register|account|upload)"
    )
);
// 받는 사람이나 금액을 적은 칸
pat!(FIELDS, r"(?i)(?:^|[^a-z])(?:to|cc|bcc|recipients?|receiver|channel|chat_?id|amount|price|won|krw|usd|total|cost|fee|card(?:_?number)?)[\x22']?\s*[:=]");
pat!(
    KEYS,
    r"(?i)authorization|cookie|api[-_ ]?key|access[-_]?key|[?&\x22'\s_-]key[\x22']?\s*[=:]|token|secret|passw|passphrase|bearer|credential|session|signature|-----BEGIN"
);
// 메일 주소, 전화번호, 주민등록번호, 카드 번호, 학생과 고객의 자료를 적은 이름
pat!(
    PERSON,
    r"[\w.+-]+(?:@|%40)([\w-]+(?:\.[\w-]+)+)|\b01[016789][-. ]?\d{3,4}[-. ]?\d{4}\b|\b\d{6}-?[1-8]\d{6}\b|\b(?:\d{4}[- ]?){3}\d{4}\b|학번|성적|생활기록|생년월일|주민등록|연락처|전화번호"
);
// 여러 번 되풀이하면 한 번 해 보는 것이 아니다
pat!(AGAIN, r"(?m)(?:^|[;&|({\n])\s*(?:for|while|until)\b|\b(?:xargs|parallel|setInterval)\b");
pat!(URL, r"(?i)https?://[^\s'\x22`<>)\\]+");

/// 적힌 글에 키나 실제 사람의 정보가 없는가. 시험용 주소의 메일(a@example.com)은 사람이 아니다.
fn clean(text: &str) -> bool {
    !KEYS.is_match(text) && !FIELDS.is_match(text) && PERSON.captures_iter(text).all(|c| c.get(1).is_some_and(|h| BENCH.is_match(h.as_str())))
}

fn host(url: &str) -> Option<String> {
    let c = HOST.captures(url)?;
    // 숫자로만 적은 곳과 이 PC 는 다른 규칙이 본다
    Some(c[1].to_lowercase()).filter(|h| h.rsplit('.').next().is_some_and(|t| h.contains('.') && t.len() > 1 && t.chars().all(|c| c.is_ascii_alphabetic())))
}

/// 시험용 주소인가.
fn bench(url: &str) -> bool {
    host(url).is_some_and(|h| BENCH.is_match(&h))
}

/// 시험용이 아닌 메일 주소가 적혀 있나.
pub fn stranger(text: &str) -> bool {
    PERSON.captures_iter(text).any(|c| c.get(1).is_some_and(|h| !BENCH.is_match(h.as_str())))
}

/// 시험이라고 주소에 적혀 있거나 글에 켜 두었나. 주인의 이름(test.co.kr)이나 글 속의 test 라는 낱말만으로는 모른다.
fn marked(url: &str, body: &str) -> bool {
    let Some(h) = host(url) else { return false };
    let all: Vec<&str> = h.split('.').collect();
    let own = if all.len() > 2 && all[all.len() - 2].len() <= 3 { 3 } else { 2 };
    let front = all[..all.len().saturating_sub(own)].iter().flat_map(|l| l.split('-')).any(|w| TRY_HOST.is_match(w));
    let rest = url.split_once("://").map_or(url, |u| u.1);
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    front || path.split('/').skip(1).any(|w| TRY_PATH.is_match(w)) || TRY_FLAG.is_match(query) || TRY_FLAG.is_match(body)
}

/// 보내 보아도 사람이나 돈에 닿지 않는 시험인가. 긴 글자 덩어리는 그 주소만 아는 열쇠일 수 있다.
fn calm(url: &str, body: &str) -> bool {
    pat!(LONG, r"[A-Za-z0-9_]{24,}");
    host(url).is_some()
        && clean(url)
        && clean(body)
        && (bench(url) || marked(url, body) && ![url, body].iter().any(|t| REACHES.is_match(t)) && !LONG.is_match(url))
}

/// 바깥으로 보내는 요청이 모두 이런 시험인가. curl 이 아닌 것은 하던 대로 확인한다.
pub fn web(res: &Scan, text: &str) -> bool {
    !AGAIN.is_match(text) && res.progs.iter().enumerate().filter(|(_, p)| has(progs::WEB, &p.name)).all(|(k, p)| p.name == "curl" && one(res, k, p))
}

fn one(res: &Scan, k: usize, p: &Prog) -> bool {
    let poured = res.pipes.contains_key(&k) || res.takes.iter().any(|t| t.at == k) || res.docs.iter().any(|d| d.0 == k);
    if poured || res.requests.contains_key(&k) || p.args.iter().any(|a| a.contains('$') || carries(a, res)) {
        return false;
    }
    let Some(Sent { urls, body }) = curl(&p.args) else { return false };
    urls.len() == 1 && body.chars().count() <= SHORT && calm(&urls[0], &body)
}

struct Sent {
    urls: Vec<String>,
    /// 보내는 글과 머리말
    body: String,
}

/// curl 이 보내는 것. 아는 옵션만 적혀 있고 파일에서 읽는 것이 없을 때만 준다.
fn curl(args: &[String]) -> Option<Sent> {
    const BARE: progs::Names = progs::Names(&[
        "silent show-error fail fail-with-body include verbose location head compressed globoff no-buffer http1.1 http2 ipv4 ipv6 get no-progress-meter",
    ]);
    const VALUED: progs::Names = progs::Names(&["output write-out max-time connect-timeout retry retry-delay retry-max-time dump-header"]);
    let mut out = Sent { urls: vec![], body: String::new() };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (name, glued) = if let Some(long) = a.strip_prefix("--") {
            (long, None)
        } else if let Some(shorts) = a.strip_prefix('-').filter(|s| !s.is_empty()) {
            let lead = shorts.trim_start_matches(|c| "sSfivLIgGN46".contains(c));
            let Some(c) = lead.chars().next() else { continue };
            let name = match c {
                'X' => "request",
                'd' => "data",
                'H' => "header",
                'F' => "form",
                'o' => "output",
                'w' => "write-out",
                'm' => "max-time",
                'D' => "dump-header",
                'A' => "user-agent",
                _ => return None,
            };
            (name, Some(lead[1..].to_string()).filter(|v| !v.is_empty()))
        } else {
            out.urls.push(a.clone());
            continue;
        };
        if glued.is_none() && has(BARE, name) {
            continue;
        }
        let value = match glued {
            Some(v) => v,
            None => it.next()?.clone(),
        };
        let fine = match name {
            "url" => {
                out.urls.push(value);
                continue;
            }
            "request" => matches!(value.to_uppercase().as_str(), "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT" | "PATCH"),
            "data" | "data-ascii" | "data-binary" | "json" | "header" => !value.starts_with('@'),
            "data-urlencode" => !value.contains('@'),
            "form" => !["=@", "=<", ";"].iter().any(|t| value.contains(t)),
            "write-out" => !value.starts_with('@'),
            "data-raw" | "form-string" | "user-agent" => true,
            _ => has(VALUED, name),
        };
        if !fine {
            return None;
        }
        if !has(VALUED, name) && name != "request" {
            out.body.push_str(&value);
            out.body.push('\n');
        }
    }
    Some(out)
}

/// 명령에 바로 적은 코드가 시험용 주소에만, 적힌 글만 보내는가. 코드는 무엇을 싣는지 다 읽기 어려워 아는 시험용 주소만 본다.
pub fn code(res: &Scan, text: &str) -> bool {
    pat!(
        DEEP,
        r"(?i)smtplib|ftplib|paramiko|socket|http\.client|net\.(?:connect|createConnection)|requests\.delete|httpx\.delete|['\x22]DELETE|\bfor\b|\bwhile\b"
    );
    pat!(
        FEEDS,
        r"(?i)\bopen\(|read_text|read_bytes|readFile|environ|getenv|process\.env|\bstdin\b|\bargv\b|subprocess|child_process|os\.(?:system|popen)|\bexec|\beval|\b__import__|importlib|\bglob\b|os\.walk|listdir|\bfiles\s*=|input\("
    );
    let urls: Vec<&str> = URL.find_iter(text).map(|m| m.as_str()).collect();
    let poured = !res.pipes.is_empty() || !res.takes.is_empty();
    !urls.is_empty()
        && urls.iter().all(|u| bench(u))
        && !poured
        && !text.contains(['$', '`'])
        && text.chars().count() <= SHORT * 2
        && !AGAIN.is_match(text)
        && !DEEP.is_match(text)
        && !FEEDS.is_match(text)
        && clean(text)
}

/// 올리거나 배포하는 흉내만 내고 실제로는 아무것도 내보내지 않는가.
pub fn dry(p: &Prog) -> bool {
    let args = if p.name == "git" { git_args(&p.args) } else { p.args.clone() };
    let args = &args[..args.iter().position(|a| a == "--").unwrap_or(args.len())];
    let has = |w: &str| args.iter().any(|a| a == w);
    let words = plain(args);
    let first = words.first().copied().unwrap_or("");
    // 뒤에 아니라고 적으면 진짜로 나간다
    if args.iter().any(|a| matches!(a.as_str(), "false" | "no" | "0") || a.starts_with("--no-dry") || a.starts_with("--dry-run=") && p.name != "kubectl") {
        return false;
    }
    match p.name.as_str() {
        "git" => first == "push" && (has("--dry-run") || has("-n")),
        "npm" | "pnpm" | "cargo" => words.contains(&"publish") && has("--dry-run"),
        "wrangler" => words.contains(&"deploy") && has("--dry-run"),
        "kubectl" => has("--dry-run=client") || has("--dry-run=server"),
        "aws" => first == "s3" && has("--dryrun"),
        // -avn 처럼 묶어 적기도 한다. 값을 받는 글자 뒤는 그 값이다
        "rsync" => {
            has("--dry-run")
                || args.iter().any(|a| {
                    a.strip_prefix('-').is_some_and(|s| !s.starts_with('-') && s.split(|c| "efBMT@".contains(c)).next().is_some_and(|s| s.contains('n')))
                })
        }
        _ => false,
    }
}

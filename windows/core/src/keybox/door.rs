//! 빌려주는 문: /keybox/use/<키>/<경로> 로 온 요청에 진짜 키를 끼워 그 곳으로 보내고, 답을 오는 대로 흘려 준다.
//! 일 AI 는 진짜 키 대신 제 표만 안다. 답에 진짜 키가 섞여 오면 가린다.
use super::lend::{self, Use, Want};
use super::shelf::{self, Key};
use crate::http::{Flow, Peer};
use crate::os::Holder;
use crate::permissions::plain::letter;
use crate::prelude::*;
use crate::{outside, work};
use regex::Regex;
use std::io::Read;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const FROM: &str = "/keybox/use/";
const MOST_BODY: usize = 50 << 20;
const QUIET: Duration = Duration::from_secs(600);
/// 쓴 토큰 수는 답의 끝에 있다. 그만큼만 들고 있는다
const TAIL: usize = 256 << 10;
const MASK: &[u8] = b"[plop key]";

/// 잇는 것마다 따로인 머리. 그대로 넘기지 않는다
const HOP: [&str; 12] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "host",
    "content-length",
    "accept-encoding",
    "x-forwarded-for",
];
const KEYS: [&str; 4] = ["authorization", "x-api-key", "x-goog-api-key", "api-key"];

static EMPTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)credit balance|insufficient_quota|billing|quota exceeded|payment required|exceeded your current quota").expect("고정된 꼴")
});
static TOKENS_IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""(?:prompt_tokens|input_tokens|promptTokenCount)"\s*:\s*(\d+)"#).expect("고정된 꼴"));
static TOKENS_OUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""(?:completion_tokens|output_tokens|candidatesTokenCount)"\s*:\s*(\d+)"#).expect("고정된 꼴"));

/// 빌려줘도 된다고 정해진 요청.
struct Pass {
    /// 쓴 기록이 될 것
    used: Use,
    key: Key,
    /// 표를 뺀 물음표 뒤
    query: Vec<String>,
}

/// 온 요청의 답. 안 되는 까닭에는 어디서 온 말인지 붙인다: AI 가 그 곳의 답으로 알지 않게.
pub fn serve(app: &A, rq: &Rq) -> Res {
    check(app, rq).and_then(|p| send(app, rq, p)).or_else(|b| Ok(Reply::Code(b.code, json!({"ok": false, "error": b.msg, "from": "plop 키 보관소"}))))
}

fn check(app: &A, rq: &Rq) -> Result<Pass, Bad> {
    let Peer::Local(peer) = rq.from else { return bad(403, pc!("키 빌려주기는 이 PC 에서 실행되는 작업만 쓸 수 있어요.")) };
    let (path, query) = rq.uri().split_once('?').unwrap_or((rq.uri(), ""));
    let (name, tail) = path.strip_prefix(FROM).unwrap_or("").split_once('/').unwrap_or((path.strip_prefix(FROM).unwrap_or(""), ""));
    let query: Vec<String> = query.split('&').filter(|p| !p.is_empty()).map(String::from).collect();
    let ticket = ticket(rq, &query);
    let Some(job) = ticket.as_deref().and_then(|t| lend::job_of(app, t)) else {
        return bad(401, "빌린 표가 없거나 끝났어요. plop 의 일 안에서 $PLOP_VAULT_TICKET 을 써 주세요.");
    };
    let Some(key) = shelf::one(&app.store, name) else {
        return bad(404, format!("키 보관소에 '{}' 키가 없어요.", head(name, 40)));
    };
    let Some(first) = key.hosts.first() else {
        return bad(403, format!("'{name}' 키는 쓸 수 있는 곳이 정해지지 않아 빌려줄 수 없어요."));
    };
    let host = rq.header("x-plop-host").map(|h| h.trim().to_lowercase()).filter(|h| !h.is_empty()).unwrap_or_else(|| first.clone());
    let used = Use { job, key: name.into(), host, path: format!("/{tail}"), method: rq.method.clone(), ..Use::default() };
    let refuse = |code, note: &str, say: String| {
        Use { note: note.into(), ..used.clone() }.record(&app.store);
        bad(code, say)
    };
    if !key.hosts.contains(&used.host) {
        let text = format!("{name} 키 → {} ('{}')", used.host, lend::label(&app.store, job));
        lend::say_once(app, &format!("host-{name}-{}", used.host), "키를 정해 두지 않은 곳으로 보내려 해서 막았어요", &text, 600.0);
        return refuse(403, "정해 두지 않은 곳", format!("'{name}' 키는 {} 에만 쓸 수 있어요.", key.hosts.join(", ")));
    }
    // 어느 일이 보냈는지 알 수 있으면, 다른 일의 표를 쓴 것은 막는다
    let sender = match crate::os::peer(peer.port(), app.port()) {
        Holder::Program(pid) => work::owner(app, pid),
        Holder::Gone | Holder::Unknown => None,
    };
    if sender.is_some_and(|owner| owner != job) {
        return refuse(403, "다른 일의 표", "이 표는 다른 일의 것이에요.".into());
    }
    if rq.raw.len() > MOST_BODY {
        return bad(413, "보내는 글이 너무 커요.");
    }
    let query: Vec<String> = query.into_iter().filter(|p| !p.strip_prefix("key=").is_some_and(lend::looks_like_ticket)).collect();
    if let Err(b) = lend::allow(app, job, name, &key, &want(rq, &used, &query)) {
        return if b.code == 403 { refuse(403, &b.msg, b.msg.clone()) } else { Err(b) };
    }
    Ok(Pass { used, key, query })
}

/// 바깥으로 그대로 넘기는 머리말인가.
fn passes(name: &str) -> bool {
    !(HOP.contains(&name) || KEYS.contains(&name) || name.starts_with("x-plop-"))
}

/// 허락을 물을 요청. 늘 붙는 것을 뺀 머리말까지 같아야 같은 요청이다.
fn want(rq: &Rq, used: &Use, query: &[String]) -> Want {
    const ALWAYS: [&str; 5] = ["user-agent", "accept", "accept-encoding", "content-length", "host"];
    let heads = rq.headers.iter().filter(|(k, _)| passes(k.as_str()) && !ALWAYS.contains(&k.as_str()));
    let mut heads: Vec<String> = heads.map(|(k, v)| format!("{k}: {}", String::from_utf8_lossy(v.as_bytes()))).collect();
    heads.sort();
    let sum = sha256_hex(&rq.raw);
    let body = match std::str::from_utf8(&rq.raw) {
        Ok("") => None,
        Ok(t) => Some(t.to_string()),
        Err(_) => Some(format!("글이 아닌 자료 {}바이트 (지문 {})", rq.raw.len(), &sum[..16])),
    };
    let print = sha256_hex(json!([heads, query, sum]).to_string().as_bytes());
    let text = heads.into_iter().chain(query.iter().cloned()).chain(body).collect::<Vec<_>>().join("\n");
    let sent = match std::str::from_utf8(&rq.raw).map(|t| letter(&[query.join(", ").as_str(), t])) {
        Err(_) => "글이 아닌 자료".into(),
        Ok(t) if t.is_empty() => "내용 없이 요청만".into(),
        Ok(t) => t,
    };
    Want { method: used.method.clone(), host: used.host.clone(), path: used.path.clone(), text, print, sent }
}

/// 키를 넣는 자리 어디에든 있는 표.
fn ticket(rq: &Rq, query: &[String]) -> Option<String> {
    let bearer = rq.header("authorization").and_then(|a| a.split_once(' ')).filter(|(how, _)| how.eq_ignore_ascii_case("bearer")).map(|(_, t)| t);
    let heads = ["x-api-key", "x-goog-api-key", "api-key", "x-plop-token"].iter().filter_map(|k| rq.header(k));
    let asked = query.iter().filter_map(|p| p.strip_prefix("key="));
    bearer.into_iter().chain(heads).chain(asked).map(str::trim).find(|t| lend::looks_like_ticket(t)).map(String::from)
}

/// 바깥의 주소. 이 PC 안의 곳은 화면에서 넣을 수 없고(shelf::HOST) 시험만 쓴다.
pub fn base(host: &str) -> String {
    format!("{}://{host}", if host.starts_with("127.0.0.1:") { "http" } else { "https" })
}

/// 진짜 키를 붙일 머리. 주소에 붙이는 키면 None.
pub fn header_for(auth: &str, real: &str) -> Option<(&'static str, String)> {
    match auth {
        "x-api-key" => Some(("x-api-key", real.into())),
        "x-goog-api-key" => Some(("x-goog-api-key", real.into())),
        "query-key" => None,
        _ => Some(("authorization", format!("Bearer {real}"))),
    }
}

fn send(app: &A, rq: &Rq, mut p: Pass) -> Res {
    let Some(real) = shelf::value(&p.used.key) else { return bad(503, "키 보관소에서 키를 불러오지 못했어요.") };
    shelf::edit(&app.store, &p.used.key, |k| (k.used, k.uses) = (Some(now()), k.uses + 1));
    if p.key.auth == "query-key" {
        p.query.push(format!("key={}", url_part(&real)));
    }
    let query = if p.query.is_empty() { String::new() } else { format!("?{}", p.query.join("&")) };
    let mut out = ureq::http::Request::builder().method(rq.method.as_str()).uri(format!("{}{}{query}", base(&p.used.host), p.used.path));
    for (k, v) in &rq.headers {
        if passes(k.as_str()) {
            out = out.header(k.as_str(), v.as_bytes());
        }
    }
    out = out.header("host", &p.used.host).header("accept-encoding", "identity");
    if let Some((k, v)) = header_for(&p.key.auth, &real) {
        out = out.header(k, v);
    }
    let began = Instant::now();
    let agent = outside::agent(0, QUIET);
    let bare = rq.raw.is_empty() && !["POST", "PUT", "PATCH"].contains(&rq.method.as_str());
    let got = if bare { out.body(()).map(|r| agent.run(r)) } else { out.body(rq.raw.to_vec()).map(|r| agent.run(r)) };
    let r = match got {
        Ok(Ok(r)) => r,
        failed => {
            let why = failed.map_or("알 수 없는 요청", |f| f.err().map_or("", |e| outside::why(&e)));
            p.used.ms = began.elapsed().as_millis() as i64;
            Use { note: format!("보내기 실패 {why}"), ..p.used.clone() }.record(&app.store);
            return bad(502, format!("{} 에 연결하지 못했어요.", p.used.host));
        }
    };
    p.used.code = r.status().as_u16();
    Ok(Reply::Flow(answer(app, r, p.used, real, began)))
}

/// 받은 답을 그대로 넘길 꼴로. 다 읽었거나 받는 쪽이 끊으면 쓴 기록을 남긴다.
fn answer(app: &A, r: ureq::http::Response<ureq::Body>, used: Use, real: String, began: Instant) -> Flow {
    let clean = |v: &str| v.replace(&real, "[plop key]");
    let heads = r.headers().iter().filter(|(k, _)| !HOP.contains(&k.as_str())).filter_map(|(k, v)| Some((k.to_string(), clean(v.to_str().ok()?))));
    let mut headers: Vec<(String, String)> = heads.collect();
    headers.push(("x-plop-key".into(), used.key.clone()));
    let code = used.code;
    let from = r.into_body().into_with_config().limit(u64::MAX).reader();
    let body = Pipe { app: app.clone(), from: Veil::new(from, real.into_bytes()), used, began, tail: vec![] };
    Flow { code, headers, body: Box::new(body) }
}

/// 답이 지나가는 관. 끝을 조금 들고 있다가 쓴 토큰 수와 잔액 없음을 읽는다.
struct Pipe<R> {
    app: A,
    from: Veil<R>,
    used: Use,
    began: Instant,
    tail: Vec<u8>,
}

impl<R: Read> Read for Pipe<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(buf)?;
        self.tail.extend_from_slice(&buf[..n]);
        if self.tail.len() > TAIL * 2 {
            self.tail.drain(..self.tail.len() - TAIL);
        }
        Ok(n)
    }
}

impl<R> Drop for Pipe<R> {
    fn drop(&mut self) {
        let text = String::from_utf8_lossy(&self.tail);
        let most = |r: &Regex| r.captures_iter(&text).filter_map(|c| c[1].parse::<i64>().ok()).max().unwrap_or(0);
        (self.used.tin, self.used.tout, self.used.ms) = (most(&TOKENS_IN), most(&TOKENS_OUT), self.began.elapsed().as_millis() as i64);
        if [400, 402, 403, 429].contains(&self.used.code) && EMPTY.is_match(&text) {
            self.used.note = "잔액 없음".into();
            let name = &self.used.key;
            shelf::edit(&self.app.store, name, |k| k.empty_at = Some(now()));
            let text = "6시간 뒤에 다시 시도해요. 그동안 이 키가 필요한 작업은 다른 방법으로 진행해요.";
            lend::say_once(&self.app, &format!("empty-{name}"), &format!("{name} 키 잔액이 없대요"), text, lend::REST);
        }
        self.used.record(&self.app.store);
    }
}

/// 지나가는 글에서 진짜 키를 가린다. 두 덩어리에 걸친 것도 놓치지 않게, 키의 앞부분으로 끝난 만큼은 다음까지 들고 있는다.
pub struct Veil<R> {
    from: R,
    secret: Vec<u8>,
    /// 받아서 아직 살피지 못한 것
    raw: Vec<u8>,
    /// 내보낼 것
    ready: std::collections::VecDeque<u8>,
    done: bool,
}

impl<R> Veil<R> {
    pub fn new(from: R, secret: Vec<u8>) -> Veil<R> {
        Veil { from, secret, raw: vec![], ready: Default::default(), done: false }
    }

    fn sift(&mut self) {
        let k = &self.secret;
        while let Some(at) = self.raw.windows(k.len()).position(|w| w == k) {
            self.ready.extend(self.raw.drain(..at));
            self.raw.drain(..k.len());
            self.ready.extend(MASK);
        }
        let held = if self.done { 0 } else { (1..k.len().min(self.raw.len() + 1)).rev().find(|n| self.raw.ends_with(&k[..*n])).unwrap_or(0) };
        let free = self.raw.len() - held;
        self.ready.extend(self.raw.drain(..free));
    }
}

impl<R: Read> Read for Veil<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.ready.is_empty() && !self.done {
            let mut piece = [0u8; 16 << 10];
            let n = self.from.read(&mut piece)?;
            self.done = n == 0;
            self.raw.extend_from_slice(&piece[..n]);
            self.sift();
        }
        self.ready.read(buf)
    }
}

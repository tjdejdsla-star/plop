//! 요청을 받아 조각에 나눠 주는 곳.
//!
//! 조각은 보통 함수(동기)만 쓴다: `fn r_seen(app: &A, rq: &Rq) -> Res`. 여기서 따로 마련한 스레드에서 돌리므로 오래 기다려도 된다.
//!
//! 주소 꼴(Router): 글자는 그대로, `{n}` 은 숫자, `{s}` 는 / 없는 아무 글, `{a|b|c}` 는 그 가운데 하나, `{*}` 는 나머지 모두.
//!   r.get("/jobs/{n}", job); r.post("/jobs/{n}/{cancel|retry}", act);
//! 잡힌 것은 차례대로 rq.n(0), rq.s(1) 로 꺼낸다.
use crate::app::A;
use crate::i18n;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request, State as Ax};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::Response;
use futures_util::stream;
use hyper::upgrade::{OnUpgrade, Upgraded};
use hyper_util::rt::TokioIo;
use serde_json::{json, Map, Value};
use std::future::Future;
use std::io::{Read, Seek, SeekFrom};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;
use tokio_tungstenite::tungstenite::{handshake::derive_accept_key, protocol::Role};

/// 안 되는 까닭. 화면에 그대로 보이는 말이라 해요체로 쓴다.
#[derive(Debug, Clone)]
pub struct Bad {
    pub code: u16,
    pub msg: String,
}

pub fn bad<T>(code: u16, msg: impl Into<String>) -> Result<T, Bad> {
    Err(Bad { code, msg: msg.into() })
}

impl Bad {
    pub fn new(code: u16, msg: impl Into<String>) -> Bad {
        Bad { code, msg: msg.into() }
    }
}

/// 답.
pub enum Reply {
    Json(Value),
    /// 다른 번호로 주는 JSON
    Code(u16, Value),
    Text(String),
    Bytes(Blob),
    /// 디스크의 파일(부분 요청 Range 를 알아듣는다)
    File(FileReply),
    /// /events 흐름
    Events(crate::feed::Seat, bool),
    /// 받아 둔 것과 같음(304)
    Same(String),
    /// 다른 주소로 보냄(302)
    Go(&'static str),
    /// 다른 곳의 답을 오는 대로 흘려 보냄
    Flow(Flow),
    /// 웹소켓으로 바꾸고 나서 할 일. 이 PC 에서 온 연결만 바꿀 수 있다
    Socket(Talk),
}

/// 오는 대로 흘려 보내는 답(다른 곳의 답을 옮길 때).
pub struct Flow {
    pub code: u16,
    pub headers: Vec<(String, String)>,
    pub body: Box<dyn Read + Send>,
}

pub type Socket = tokio_tungstenite::WebSocketStream<TokioIo<Upgraded>>;
pub type Talk = Box<dyn FnOnce(Socket) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>;

/// 메모리에 있는 내용 한 덩어리.
#[derive(Default)]
pub struct Blob {
    pub ctype: String,
    pub body: Bytes,
    pub headers: Vec<(&'static str, String)>,
}

#[derive(Default)]
pub struct FileReply {
    pub path: PathBuf,
    pub ctype: String,
    pub headers: Vec<(&'static str, String)>,
}

pub type Res = Result<Reply, Bad>;

impl From<Value> for Reply {
    fn from(v: Value) -> Reply {
        Reply::Json(v)
    }
}

/// 잘 됐다는 답 {"ok": true}
pub fn ok() -> Res {
    Ok(json!({"ok": true}).into())
}

/// 어디서 온 요청인가.
#[derive(Clone, Debug, PartialEq)]
pub enum Peer {
    /// 이 컴퓨터의 연결(주소)
    Local(SocketAddr),
    /// 연결된 아이폰(기기 번호). 잠긴 길로 들어와 이미 누구인지 안다.
    Phone(String),
}

pub struct Rq {
    pub method: String,
    pub path: String,
    pub from: Peer,
    pub headers: HeaderMap,
    pub raw: Bytes,
    uri: String,
    query: Vec<(String, String)>,
    args: Vec<String>,
}

impl Rq {
    pub fn new(method: &str, uri: &str, headers: HeaderMap, raw: Bytes, from: Peer) -> Rq {
        let whole = uri.to_string();
        let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
        let path = tidy(&unquote(path, false));
        let query = query
            .split('&')
            .filter(|s| !s.is_empty())
            .map(|kv| kv.split_once('=').unwrap_or((kv, "")))
            .map(|(k, v)| (unquote(k, true), unquote(v, true)))
            .collect();
        Rq { method: method.into(), path, from, headers, raw, uri: whole, query, args: vec![] }
    }

    /// 온 그대로의 주소(풀지 않은 %XX 와 물음표 뒤까지). 다른 곳으로 옮길 때 쓴다.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// 주소에서 잡힌 i 번째 숫자.
    pub fn n(&self, i: usize) -> i64 {
        self.s(i).parse().unwrap_or(0)
    }

    /// 주소에서 잡힌 i 번째 글.
    pub fn s(&self, i: usize) -> &str {
        self.args.get(i).map(String::as_str).unwrap_or("")
    }

    /// 물음표 뒤의 값. 비었으면 None.
    pub fn q(&self, k: &str) -> Option<&str> {
        self.query.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }

    pub fn q_int(&self, k: &str, default: i64, min: i64, max: i64) -> i64 {
        self.q(k).and_then(|v| v.parse().ok()).unwrap_or(default).clamp(min, max)
    }

    pub fn q_on(&self, k: &str) -> bool {
        matches!(self.q(k), Some("1" | "true" | "yes"))
    }

    pub fn header(&self, k: &str) -> Option<&str> {
        self.headers.get(k).and_then(|v| v.to_str().ok())
    }

    /// 이 PC 의 plop 화면이 보냈나. 브라우저는 웹소켓에 늘 Origin 을 붙이므로 없는 것도 받지 않는다.
    pub fn from_own_screen(&self) -> bool {
        let from = self.header("origin").and_then(|o| o.split_once("://")).map(|(_, h)| h);
        matches!(self.from, Peer::Local(_)) && from.is_some_and(|h| self.header("host").is_some_and(|own| own.eq_ignore_ascii_case(h)))
    }

    /// 보낸 JSON 객체.
    pub fn body(&self) -> Result<Map<String, Value>, Bad> {
        if self.raw.is_empty() {
            return Ok(Map::new());
        }
        match serde_json::from_slice(&self.raw) {
            Ok(Value::Object(m)) => Ok(m),
            Ok(_) => bad(400, "JSON 객체여야 해요."),
            Err(_) => bad(400, "JSON 형식이 아니에요."),
        }
    }

    /// 보낸 JSON 을 Value 로(칸을 body["이름"] 으로 읽을 때 편하다).
    pub fn json(&self) -> Result<Value, Bad> {
        self.body().map(Value::Object)
    }
}

/// 겹친 빗금과 끝의 빗금을 뗀다. 주소를 견주는 모든 곳(guard, link, Router)이 같은 글을 보게 한다.
fn tidy(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    format!("/{}", parts.join("/"))
}

/// %XX 를 푼다. plus 면 + 는 빈칸.
fn unquote(s: &str, plus: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(x) => {
                    out.push(x);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            b'+' if plus => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub type Handler = fn(&A, &Rq) -> Res;

enum Part {
    Lit(&'static str),
    Num,
    Seg,
    OneOf(Vec<&'static str>),
    Rest,
}

struct Route {
    method: &'static str,
    /// 적은 그대로의 주소 꼴
    pattern: &'static str,
    parts: Vec<Part>,
    run: Handler,
}

#[derive(Default)]
pub struct Router {
    routes: Vec<Route>,
}

impl Router {
    pub fn get(&mut self, pattern: &'static str, run: Handler) {
        self.add("GET", pattern, run)
    }
    pub fn post(&mut self, pattern: &'static str, run: Handler) {
        self.add("POST", pattern, run)
    }
    pub fn delete(&mut self, pattern: &'static str, run: Handler) {
        self.add("DELETE", pattern, run)
    }

    pub fn add(&mut self, method: &'static str, pattern: &'static str, run: Handler) {
        let parts = pattern
            .trim_matches('/')
            .split('/')
            .filter(|p| !p.is_empty())
            .map(|p| match p.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
                Some("n") => Part::Num,
                Some("s") => Part::Seg,
                Some("*") => Part::Rest,
                Some(list) => Part::OneOf(list.split('|').collect()),
                None => Part::Lit(p),
            })
            .collect();
        self.routes.push(Route { method, pattern, parts, run });
    }

    pub fn find(&self, method: &str, path: &str) -> Option<(Handler, Vec<String>)> {
        self.place(method, path).map(|(i, args)| (self.routes[i].run, args))
    }

    /// 몇 번째로 적은 주소인가와 그 주소에 든 값들. 먼저 적은 것이 이긴다.
    fn place(&self, method: &str, path: &str) -> Option<(usize, Vec<String>)> {
        let segs: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
        self.routes.iter().enumerate().filter(|(_, r)| r.method == method).find_map(|(i, r)| fits(&r.parts, &segs).map(|a| (i, a)))
    }

    /// 붙은 주소 모두(방법, 꼴). 빠진 문이 없는지 시험이 살핀다.
    pub fn list(&self) -> Vec<(&'static str, String)> {
        self.routes.iter().map(|r| (r.method, r.pattern.to_string())).collect()
    }
}

fn fits(parts: &[Part], segs: &[&str]) -> Option<Vec<String>> {
    let mut args = vec![];
    let mut i = 0;
    for p in parts {
        if let Part::Rest = p {
            args.push(segs[i.min(segs.len())..].join("/"));
            return Some(args);
        }
        let s = *segs.get(i)?;
        match p {
            Part::Lit(l) if *l == s => {}
            Part::Num if !s.is_empty() && s.len() < 19 && s.bytes().all(|b| b.is_ascii_digit()) => args.push(s.into()),
            Part::Seg => args.push(s.into()),
            Part::OneOf(l) if l.contains(&s) => args.push(s.into()),
            _ => return None,
        }
        i += 1;
    }
    (i == segs.len()).then_some(args)
}

// ---------------------------------------------------------------- 받아서 답하기
/// 사진 한 묶음까지 받는다.
const MAX_BODY: usize = 110 * 1024 * 1024;

/// 요청 하나를 끝까지. 아이폰 연결(link)도 이것을 부른다.
pub fn handle(app: &A, rq: Rq) -> Reply {
    let headers = rq.headers.clone();
    i18n::during(&headers, || i18n::reply(answer(app, rq)))
}

fn answer(app: &A, mut rq: Rq) -> Reply {
    let run = || -> Res {
        crate::guard::enter(app, &rq)?;
        i18n::seen(&rq.headers);
        let method = if rq.method == "HEAD" { "GET" } else { &rq.method };
        let Some((run, args)) = app.router.find(method, &rq.path) else {
            return bad(404, "그런 주소는 없어요.");
        };
        rq.args = args;
        run(app, &rq)
    };
    app.store.lost();
    // 조각 하나가 잘못돼도 나머지는 돈다
    let mut out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| bad(500, "서버 안에서 문제가 생겼어요."));
    if app.store.lost() {
        crate::diag::look(app, false);
        out = bad(507, "PC 에 적지 못했어요. 디스크에 남은 곳이 있는지 확인한 뒤 다시 해 주세요.");
    }
    out.unwrap_or_else(|b| Reply::Code(b.code, json!({"ok": false, "error": b.msg})))
}

// ---------------------------------------------------------------- axum 과 잇는 곳
pub async fn serve(app: A, listener: tokio::net::TcpListener) -> std::io::Result<()> {
    let service = axum::Router::new().fallback(take).with_state(app);
    axum::serve(listener, service.into_make_service_with_connect_info::<SocketAddr>()).await
}

async fn take(Ax(app): Ax<A>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Response {
    let (mut head, body) = req.into_parts();
    let upgrade = head.extensions.remove::<OnUpgrade>().zip(head.headers.get(header::SEC_WEBSOCKET_KEY).cloned());
    let raw = match axum::body::to_bytes(body, MAX_BODY).await {
        Ok(b) => b,
        Err(_) => return json_response(413, &json!({"ok": false, "error": "글이 너무 길어요."})),
    };
    let uri = head.uri.path_and_query().map(|p| p.as_str()).unwrap_or("/").to_string();
    let range = head.headers.get(header::RANGE).and_then(|v| v.to_str().ok()).map(String::from);
    let only_head = head.method == Method::HEAD;
    let rq = Rq::new(head.method.as_str(), &uri, head.headers, raw, Peer::Local(peer));
    let reply = tokio::task::spawn_blocking(move || handle(&app, rq))
        .await
        .unwrap_or_else(|_| Reply::Code(500, json!({"ok": false, "error": "서버 안에서 문제가 생겼어요."})));
    let mut out = match (reply, upgrade) {
        (Reply::Socket(talk), Some((upgrade, key))) => return switch(upgrade, &key, talk),
        (reply, _) => respond(reply, range),
    };
    if only_head {
        *out.body_mut() = Body::empty();
    }
    out
}

/// 웹소켓으로 바꾼다는 답을 주고, 바뀐 연결을 talk 에 넘긴다.
fn switch(upgrade: OnUpgrade, key: &HeaderValue, talk: Talk) -> Response {
    tokio::spawn(async move {
        if let Ok(io) = upgrade.await {
            talk(Socket::from_raw_socket(TokioIo::new(io), Role::Server, None).await).await;
        }
    });
    let accept = derive_accept_key(key.as_bytes());
    build(101, "", &[("connection", "Upgrade".into()), ("upgrade", "websocket".into()), ("sec-websocket-accept", accept)], Body::empty())
}

fn build(code: u16, ctype: &str, headers: &[(&'static str, String)], body: Body) -> Response {
    let mut r = Response::new(body);
    *r.status_mut() = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(ctype) {
        if !ctype.is_empty() {
            h.insert(header::CONTENT_TYPE, v);
        }
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    // 다른 사이트가 plop 을 제 틀 안에 띄워 놓고 허용을 누르게 하지 못한다
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    for (k, v) in headers {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.insert(HeaderName::from_static(k), v);
        }
    }
    r
}

fn json_response(code: u16, v: &Value) -> Response {
    let keep = [("cache-control", "no-store".to_string()), ("x-plop-api", "1".to_string())];
    build(code, "application/json; charset=utf-8", &keep, Body::from(v.to_string()))
}

/// 답을 HTTP 로. 아이폰 연결(link)도 이것을 틀로 나눠 보낸다.
pub fn respond(reply: Reply, range: Option<String>) -> Response {
    match reply {
        Reply::Json(v) => json_response(200, &v),
        Reply::Code(c, v) => json_response(c, &v),
        Reply::Text(t) => build(200, "text/plain; charset=utf-8", &[("cache-control", "no-store".into())], Body::from(t)),
        Reply::Bytes(b) => build(200, &b.ctype, &b.headers, Body::from(b.body)),
        Reply::Same(tag) => build(304, "", &[("etag", tag), ("cache-control", "no-cache".into())], Body::empty()),
        Reply::Go(to) => build(302, "", &[("location", to.into()), ("cache-control", "no-store".into())], Body::empty()),
        Reply::Events(seat, pulse) => events(seat, pulse),
        Reply::Flow(f) => flow(f),
        Reply::Socket(_) => json_response(400, &json!({"ok": false, "error": "이 길로는 웹소켓을 쓸 수 없어요."})),
        Reply::File(f) => file(f, range).unwrap_or_else(|| json_response(404, &json!({"ok": false, "error": "그 파일을 찾지 못했어요."}))),
    }
}

/// /events: 처음에는 전체 상태, 그 뒤로는 바뀐 것. 25초 동안 조용하면 살아 있다는 표시를 보낸다.
fn events(seat: crate::feed::Seat, pulse: bool) -> Response {
    const QUIET: u64 = 25;
    let idle = move || if pulse { format!("event: pulse\ndata: {QUIET}\n\n") } else { ":\n\n".into() };
    let body = stream::unfold((seat, true), move |(seat, first)| async move {
        let text = match tokio::time::timeout(Duration::from_secs(QUIET), seat.feed.next()).await {
            Ok((name, data)) => {
                let mut t = format!("event: {name}\ndata: {data}\n\n");
                if first && pulse {
                    t.push_str(&idle());
                }
                t
            }
            Err(_) => idle(),
        };
        Some((Ok::<_, std::convert::Infallible>(Bytes::from(text)), (seat, false)))
    });
    build(200, "text/event-stream; charset=utf-8", &[("cache-control", "no-store".into())], Body::from_stream(body))
}

fn flow(f: Flow) -> Response {
    let body = stream::unfold(Some(f.body), |from| async move {
        let mut from = from?;
        let read = tokio::task::spawn_blocking(move || {
            let mut buf = vec![0u8; 64 * 1024];
            from.read(&mut buf).map(|n| {
                buf.truncate(n);
                (buf, from)
            })
        });
        match read.await.ok()? {
            Ok((buf, _)) if buf.is_empty() => None,
            Ok((buf, from)) => Some((Ok(Bytes::from(buf)), Some(from))),
            Err(e) => Some((Err(e), None)),
        }
    });
    let mut r = build(f.code, "", &[], Body::from_stream(body));
    for (k, v) in &f.headers {
        if let (Ok(k), Ok(v)) = (HeaderName::try_from(k), HeaderValue::from_str(v)) {
            r.headers_mut().append(k, v);
        }
    }
    r
}

/// "bytes=0-99" → (처음, 끝). 알아듣지 못하면 None.
fn span(range: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = range.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) {
        (Some(a), b) if a < size => Some((a, b.unwrap_or(size - 1).min(size - 1))).filter(|(a, b)| a <= b),
        (None, Some(last)) if last > 0 && size > 0 => Some((size - last.min(size), size - 1)),
        _ => None,
    }
}

fn file(f: FileReply, range: Option<String>) -> Option<Response> {
    let mut fh = std::fs::File::open(&f.path).ok()?;
    let size = fh.metadata().ok().filter(|m| m.is_file())?.len();
    let mut headers = f.headers;
    headers.push(("accept-ranges", "bytes".into()));
    let (code, from, len) = match range.as_deref().and_then(|r| span(r, size)) {
        Some((a, b)) => {
            headers.push(("content-range", format!("bytes {a}-{b}/{size}")));
            (206, a, b - a + 1)
        }
        None => (200, 0, size),
    };
    headers.push(("content-length", len.to_string()));
    fh.seek(SeekFrom::Start(from)).ok()?;
    const PIECE: u64 = 256 * 1024;
    let body = stream::unfold((fh, len), |(mut fh, left)| async move {
        if left == 0 {
            return None;
        }
        let read = tokio::task::spawn_blocking(move || {
            let mut buf = vec![0u8; left.min(PIECE) as usize];
            fh.read_exact(&mut buf).map(|_| (buf, fh))
        })
        .await
        .ok()?;
        match read {
            Ok((buf, fh)) => {
                let left = left - buf.len() as u64;
                Some((Ok(Bytes::from(buf)), (fh, left)))
            }
            Err(e) => Some((Err(e), (std::fs::File::open(std::env::current_exe().ok()?).ok()?, 0))),
        }
    });
    Some(build(code, &f.ctype, &headers, Body::from_stream(body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yes(_: &A, _: &Rq) -> Res {
        ok()
    }

    #[test]
    fn addresses_are_matched_by_shape() {
        let mut r = Router::default();
        r.get("/jobs/{n}", yes);
        r.post("/jobs/{n}/{cancel|retry}", yes);
        r.get("/att/{s}/{s}", yes);
        r.get("/welcome/{*}", yes);
        let args = |m: &str, p: &str| r.find(m, p).map(|(_, a)| a);
        assert_eq!(args("GET", "/jobs/12"), Some(vec!["12".into()]));
        assert_eq!(args("POST", "/jobs/12/retry"), Some(vec!["12".into(), "retry".into()]));
        assert_eq!(args("POST", "/jobs/12/other"), None);
        assert_eq!(args("GET", "/jobs/x"), None);
        assert_eq!(args("GET", "/welcome"), Some(vec!["".into()]));
        assert_eq!(args("GET", "/welcome/a/b.js"), Some(vec!["a/b.js".into()]));
    }

    /// 이 꼴에 맞는 주소의 보기. 고르는 자리가 있으면 고를 수 있는 것마다 하나씩.
    fn examples(parts: &[Part]) -> Vec<String> {
        parts.iter().fold(vec![String::new()], |out, p| {
            let words = match p {
                Part::Lit(l) => vec![*l],
                Part::Num => vec!["7"],
                Part::Seg | Part::Rest => vec!["아무것"],
                Part::OneOf(l) => l.clone(),
            };
            out.iter().flat_map(|o| words.iter().map(move |w| format!("{o}/{w}"))).collect()
        })
    }

    #[test]
    fn no_piece_takes_an_address_of_another() {
        let r = crate::pieces::router();
        for (i, route) in r.routes.iter().enumerate() {
            for path in examples(&route.parts) {
                let won = r.place(route.method, &path).map(|(k, _)| k);
                assert_eq!(won, Some(i), "{} {path}: 앞에 적은 {:?} 가 먼저 받는다", route.method, won.map(|k| r.routes[k].pattern));
            }
        }
    }

    #[test]
    fn addresses_are_unquoted() {
        let rq = Rq::new("GET", "/project/%EC%97%AC%ED%96%89/room/?q=a+b%26c&limit=9999", HeaderMap::new(), Bytes::new(), Peer::Phone("x".into()));
        assert_eq!(rq.path, "/project/여행/room");
        assert_eq!(rq.q("q"), Some("a b&c"));
        assert_eq!(rq.q_int("limit", 60, 1, 200), 200);
        assert_eq!(unquote("100%", false), "100%");
        let path = |uri: &str| Rq::new("GET", uri, HeaderMap::new(), Bytes::new(), Peer::Phone("x".into())).path;
        assert_eq!((path("//internal//link/").as_str(), path("/%2Fterm/1/ws").as_str(), path("").as_str()), ("/internal/link", "/term/1/ws", "/"));
    }

    #[test]
    fn a_full_disk_is_told_and_not_answered_as_done() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut app = crate::app::App::with(rt.handle().clone(), crate::store::memory_store());
        std::sync::Arc::get_mut(&mut app).unwrap().router.post("/test/save", |app, _| {
            app.store.set("적을 것", "가".repeat(50_000));
            ok()
        });
        let save = || match handle(&app, Rq::new("POST", "/test/save", HeaderMap::new(), Bytes::new(), Peer::Phone("x".into()))) {
            Reply::Code(code, v) => (code, v["error"].to_string()),
            _ => (200, String::new()),
        };
        app.store.script("PRAGMA max_page_count=1");
        let (code, why) = save();
        assert!(code == 507 && why.contains("디스크"), "{code} {why}");
        app.store.script("PRAGMA max_page_count=1000000");
        assert_eq!(save().0, 200);
    }

    #[test]
    fn ranges() {
        assert_eq!(span("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(span("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(span("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(span("bytes=2000-", 1000), None);
    }
}

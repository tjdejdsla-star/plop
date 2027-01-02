//! 요청을 받아 조각에 나눠 주는 곳.
//!
//! 조각은 보통 함수(동기)만 쓴다: `fn r_seen(app: &A, rq: &Rq) -> Res`. 여기서 따로 마련한 스레드에서 돌리므로 오래 기다려도 된다.
//!
//! 주소 꼴(Router): 글자는 그대로, `{n}` 은 숫자, `{s}` 는 / 없는 아무 글, `{a|b|c}` 는 그 가운데 하나, `{*}` 는 나머지 모두.
//!   r.get("/jobs/{n}", job); r.post("/jobs/{n}/{cancel|retry}", act);
//! 잡힌 것은 차례대로 rq.n(0), rq.s(1) 로 꺼낸다.
mod send;

use crate::app::A;
use crate::i18n;
use crate::util::from_url;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request, State as Ax};
use axum::http::{header, HeaderMap, HeaderValue, Method};
use axum::response::Response;
use hyper::upgrade::{OnUpgrade, Upgraded};
use hyper_util::rt::TokioIo;
pub use send::respond;
use send::{build, json_response};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU32, Ordering};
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
    /// /events 흐름: 자리, 살아 있다는 표시를 사건으로 보내나, 옮겨 보낼 언어(한국어면 없음)
    Events(crate::feed::Seat, bool, Option<String>),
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
    pub(crate) args: Vec<String>,
}

impl Rq {
    pub fn new(method: &str, uri: &str, headers: HeaderMap, raw: Bytes, from: Peer) -> Rq {
        let whole = uri.to_string();
        let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
        let path = tidy(&from_url(path));
        let query = query
            .split('&')
            .filter(|s| !s.is_empty())
            .map(|kv| kv.split_once('=').unwrap_or((kv, "")))
            .map(|(k, v)| (from_url(&k.replace('+', " ")), from_url(&v.replace('+', " "))))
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
    /// 붙인 조각의 이름과 불린 횟수
    owner: &'static str,
    calls: AtomicU32,
}

#[derive(Default)]
pub struct Router {
    routes: Vec<Route>,
    owner: &'static str,
}

impl Router {
    /// 이다음에 붙는 주소의 임자.
    pub fn owned(&mut self, name: &'static str) {
        self.owner = name;
    }

    /// 조각마다 지난번에 물은 뒤로 불린 횟수.
    pub fn calls(&self) -> BTreeMap<&'static str, u32> {
        let mut out = BTreeMap::new();
        for r in &self.routes {
            *out.entry(r.owner).or_insert(0) += r.calls.swap(0, Ordering::Relaxed);
        }
        out
    }

    pub fn owners(&self) -> BTreeSet<&'static str> {
        self.routes.iter().map(|r| r.owner).filter(|o| !o.is_empty()).collect()
    }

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
        self.routes.push(Route { method, pattern, parts, run, owner: self.owner, calls: AtomicU32::new(0) });
    }

    pub fn find(&self, method: &str, path: &str) -> Option<(Handler, Vec<String>)> {
        self.place(method, path).map(|(i, args)| {
            self.routes[i].calls.fetch_add(1, Ordering::Relaxed);
            (self.routes[i].run, args)
        })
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
pub const MAX_BODY: usize = 110 * 1024 * 1024;

/// 요청 하나를 끝까지. 아이폰 연결(link)도 이것을 부른다.
pub fn handle(app: &A, rq: Rq) -> Reply {
    let headers = rq.headers.clone();
    i18n::during(&headers, || i18n::reply(answer(app, rq)))
}

fn answer(app: &A, mut rq: Rq) -> Reply {
    let run = || -> Res {
        if let Some(home) = crate::guard::astray(&rq, || crate::firstrun::waiting(app)) {
            // 어느 길로 왔는지 다음에 알 수 있게 (주소의 물음표 뒤는 적지 않는다)
            crate::note!("다른 곳에서 넘어온 열기를 첫 화면으로 보냈어요: {}", rq.path);
            return Ok(Reply::Go(home));
        }
        crate::guard::enter(app, &mut rq)?;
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
        out = bad(507, pc!("PC 에 저장하지 못했어요. 저장 공간이 남아 있는지 확인한 뒤 다시 해 주세요."));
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

/// 시험: 화면이 부르듯 주소표를 거쳐 부르고 (번호, 답)을 받는다.
#[cfg(test)]
pub fn test_call(app: &A, method: &str, path: &str, body: Value) -> (u16, Value) {
    let raw = if body.is_null() { Bytes::new() } else { Bytes::from(body.to_string()) };
    match handle(app, Rq::new(method, path, HeaderMap::new(), raw, Peer::Phone("test".into()))) {
        Reply::Json(v) => (200, v),
        Reply::Code(code, v) => (code, v),
        _ => (0, Value::Null),
    }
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
        assert!(code == 507 && why.contains("저장 공간"), "{code} {why}");
        app.store.script("PRAGMA max_page_count=1000000");
        assert_eq!(save().0, 200);
    }
}

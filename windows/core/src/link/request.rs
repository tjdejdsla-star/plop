//! 잠긴 길로 온 요청 하나(server/link.py 의 Req). 본체(http::handle)에 넘기고 답을 조각으로 나눠 돌려준다.
use super::frames::CHUNK;
use super::session::Line;
use crate::http::{self, Peer};
use crate::i18n;
use crate::prelude::*;
use axum::body::{Body, Bytes};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue};
use axum::response::Response;
use futures_util::StreamExt;
use std::io::Read;
use tokio::sync::Notify;

const MAX_BODY: usize = 100 * 1024 * 1024;
/// 먼저 나간 앱이 답에서 찾는 이름. 이름을 한꺼번에 바꾸는 도구가 건드리지 않게 나눠 적는다.
const OLD_API: &str = concat!("x-h", "ub-api");
const OLD_KEY: &str = concat!("x-h", "ub-key");
/// 요청과 답의 머리글 가운데 이 길로 오가는 것. 다른 컴퓨터의 화면을 여는 쪽(peers::screen)도 이것만 싣는다
pub const TAKE: [&str; 9] = ["content-type", "accept", "last-event-id", "x-plop-key", OLD_KEY, "accept-language", "x-plop-lang", "range", "if-none-match"];
pub const GIVE: [&str; 11] = [
    "content-type",
    "cache-control",
    "content-disposition",
    "x-plop-api",
    "content-security-policy",
    "x-content-type-options",
    "etag",
    "last-modified",
    "accept-ranges",
    "content-range",
    "location",
];

/// 폰이 부탁한 것. 몸은 조각으로 따로 온다.
pub struct Ask {
    pub id: u32,
    method: String,
    path: String,
    headers: HeaderMap,
    want: usize,
    body: Vec<u8>,
}

impl Ask {
    pub fn read(m: &Map<String, Value>) -> Ask {
        let word = |k: &str, or: &str| m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(or).to_string();
        let mut path = word("p", "/");
        if !path.starts_with('/') || path.starts_with("//") {
            path = "/".into();
        }
        let mut headers = HeaderMap::new();
        for (k, v) in m.get("h").and_then(Value::as_object).into_iter().flatten() {
            let k = k.to_lowercase();
            let name = if k == OLD_KEY { "x-plop-key" } else { &k };
            if let (true, Ok(name), Ok(v)) = (TAKE.contains(&k.as_str()), HeaderName::try_from(name), HeaderValue::from_str(st(v))) {
                headers.insert(name, v);
            }
        }
        let want = m.get("len").map(int).unwrap_or(0).max(0) as usize;
        Ask { id: m.get("id").map(int).unwrap_or(0) as u32, method: head(&word("m", "GET").to_uppercase(), 10), path, headers, want, body: vec![] }
    }

    pub fn too_big(&self) -> bool {
        self.want > MAX_BODY
    }

    pub fn whole(&self) -> bool {
        self.body.len() >= self.want
    }

    pub fn add(&mut self, piece: &[u8]) {
        if self.body.is_empty() {
            self.body.reserve_exact(self.want);
        }
        self.body.extend(piece);
    }

    /// 본체의 답. 본체가 멈췄으면 None.
    async fn answer(self, app: A, device: &str) -> Option<Response> {
        let range = self.headers.get(header::RANGE).and_then(|v| v.to_str().ok()).map(String::from);
        let from = Peer::Phone(device.to_string());
        tokio::task::spawn_blocking(move || {
            let rq = Rq::new(&self.method, &self.path, self.headers, Bytes::from(self.body), from);
            let reply = match closed(&rq) {
                Some((code, why)) => i18n::during(&rq.headers, || i18n::reply(Reply::Code(code, json!({"ok": false, "error": why})))),
                None => http::handle(&app, rq),
            };
            http::respond(reply, range)
        })
        .await
        .ok()
    }
}

/// 이 PC 안에서만 쓰는 주소(폰과 제 도메인으로 연 브라우저에 닫는다). 막는 까닭과 번호는 Mac 판과 같다.
pub fn closed(rq: &Rq) -> Option<(u16, &'static str)> {
    let parts: Vec<&str> = rq.path.split('/').filter(|p| !p.is_empty()).collect();
    let writes = !matches!(rq.method.as_str(), "GET" | "HEAD");
    Some(match parts.as_slice() {
        ["internal", ..] => (403, pc!("내부 연결은 PC 안에서만 쓸 수 있어요.")),
        ["v1", ..] => (401, pc!("이 PC 안에서만 쓸 수 있어요.")),
        ["keybox", "use", ..] => (403, pc!("키 빌려주기는 이 PC 에서 실행되는 작업만 쓸 수 있어요.")),
        ["browser", "save" | "forget"] => (403, pc!("사이트 로그인은 PC 화면에서만 저장·잊기 할 수 있어요.")),
        ["browser", "login"] => (403, pc!("로그인 창은 PC 화면에서만 열 수 있어요.")),
        ["cli", ..] if writes => (403, pc!("이 주소는 PC 안에서만 쓸 수 있어요.")),
        ["tidyweek", ..] => (403, pc!("이 주소는 PC 안에서만 쓸 수 있어요.")),
        _ => return None,
    })
}

/// 답의 머리글 가운데 폰에 넘기는 것.
fn headers(h: &HeaderMap) -> Map<String, Value> {
    let mut out = Map::new();
    for k in GIVE {
        if let Some(v) = h.get(k).and_then(|v| v.to_str().ok()) {
            out.insert(k.into(), v.into());
            if k == "x-plop-api" {
                out.insert(OLD_API.into(), v.into());
            }
        }
    }
    out
}

/// 눌러 담은 화면 파일은 풀어서 보낸다. 폰에는 눌러 담았다는 머리글이 가지 않는다.
async fn unpacked(res: Response) -> Option<Body> {
    let packed = res.headers().get(header::CONTENT_ENCODING).is_some_and(|v| v == "gzip");
    let body = res.into_body();
    if !packed {
        return Some(body);
    }
    let raw = axum::body::to_bytes(body, MAX_BODY).await.ok()?;
    let mut out = vec![];
    flate2::read::GzDecoder::new(&raw[..]).read_to_end(&mut out).ok()?;
    Some(Body::from(out))
}

/// 답이 다 나가거나 폰이 그만두라고 할 때까지.
pub async fn run(app: A, line: &Line, mut ask: Ask, stop: &Notify) {
    ask.headers.insert(super::WAY, HeaderValue::from_static(line.via));
    let (id, only_head) = (ask.id, ask.method == "HEAD");
    let sent = async {
        let res = tokio::select! {
            biased;
            _ = stop.notified() => return Some(()),
            r = ask.answer(app, &line.device) => r?,
        };
        let head = json!({"t": "head", "id": id, "s": res.status().as_u16(), "h": headers(res.headers())});
        let body = unpacked(res).await?;
        if !line.say(head).await || !only_head && !pour(line, id, body, stop).await? {
            return Some(());
        }
        line.say(json!({"t": "end", "id": id})).await;
        Some(())
    };
    if sent.await.is_none() {
        line.say(json!({"t": "err", "id": id, "msg": "plop-unreachable"})).await;
    }
}

/// 몸을 조각으로 보낸다. 그만두었으면 false, 읽다가 잘못되면 None.
async fn pour(line: &Line, id: u32, body: Body, stop: &Notify) -> Option<bool> {
    let mut body = body.into_data_stream();
    loop {
        let next = tokio::select! {
            biased;
            _ = stop.notified() => return Some(false),
            next = body.next() => next,
        };
        let Some(got) = next else { return Some(true) };
        for piece in got.ok()?.chunks(CHUNK) {
            if !line.piece(id, piece).await {
                return Some(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(v: Value) -> Ask {
        Ask::read(v.as_object().unwrap())
    }

    fn blocked(method: &str, path: &str) -> Option<u16> {
        closed(&Rq::new(method, path, HeaderMap::new(), Bytes::new(), Peer::Phone("p".into()))).map(|(c, _)| c)
    }

    #[test]
    fn addresses_for_this_pc_only_are_closed_to_phones() {
        assert_eq!(blocked("GET", "/internal/link"), Some(403));
        assert_eq!(blocked("GET", "/%2Finternal//link"), Some(403));
        assert_eq!(blocked("POST", "/v1/messages"), Some(401));
        assert_eq!(blocked("POST", "/keybox/use/x"), Some(403));
        assert_eq!(blocked("POST", "/cli/claude/login"), Some(403));
        assert_eq!(blocked("GET", "/cli"), None);
        assert_eq!(blocked("GET", "/state"), None);
        assert_eq!(blocked("POST", "/capture"), None);
        // 카드의 단추가 부르는 곳
        for path in ["/ask/1/again", "/ask/1/undo", "/threads/1/need/close", "/msg/1/close", "/site/1/both", "/site/1/redo"] {
            assert_eq!(blocked("POST", path), None, "{path}");
        }
        assert_eq!(blocked("GET", "/done/1/log"), None);
    }

    #[test]
    fn a_request_keeps_only_known_headers_and_a_safe_path() {
        let a = ask(json!({"id": 3, "m": "post", "p": "//evil/x", "h": {"Content-Type": "application/json", "Cookie": "x", OLD_KEY: "k"}, "len": 5}));
        assert_eq!((a.id, a.method.as_str(), a.path.as_str()), (3, "POST", "/"));
        assert_eq!(a.headers.len(), 2);
        assert_eq!(a.headers["x-plop-key"], "k");
        assert!(!a.whole() && !a.too_big());
        assert!(ask(json!({"id": 1, "len": 200 * 1024 * 1024})).too_big());
    }

    #[test]
    fn a_body_is_whole_when_all_pieces_came() {
        let mut a = ask(json!({"id": 1, "m": "POST", "p": "/capture", "len": 5}));
        a.add(b"abc");
        assert!(!a.whole());
        a.add(b"de");
        assert!(a.whole());
        assert_eq!(a.body, b"abcde");
    }

    #[test]
    fn the_screen_language_comes_along_and_unknown_headers_do_not() {
        let said =
            json!({"id": 3, "m": "get", "p": "/desktop", "h": {"X-Plop-Lang": "en", "Range": "bytes=0-1", "Host": "evil", "x-forwarded-for": "1.1.1.1"}});
        let ask = Ask::read(said.as_object().unwrap());
        assert_eq!(ask.headers.get("x-plop-lang").unwrap(), "en");
        assert_eq!(ask.headers.len(), 2);
    }
}

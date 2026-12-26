//! 답(Reply)을 HTTP 로 바꾼다: 글, 파일(부분 요청), 끊이지 않는 흐름.
use super::{FileReply, Flow, Reply};
use crate::i18n;
use axum::body::{Body, Bytes};
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::Response;
use futures_util::stream;
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::time::Duration;

pub(super) fn build(code: u16, ctype: &str, headers: &[(&'static str, String)], body: Body) -> Response {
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

pub(super) fn json_response(code: u16, v: &Value) -> Response {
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
        Reply::Events(seat, pulse, tongue) => events(seat, pulse, tongue),
        Reply::Flow(f) => flow(f),
        Reply::Socket(_) => json_response(400, &json!({"ok": false, "error": "이 길로는 웹소켓을 쓸 수 없어요."})),
        Reply::File(f) => file(f, range).unwrap_or_else(|| json_response(404, &json!({"ok": false, "error": "그 파일을 찾지 못했어요."}))),
    }
}

/// /events: 처음에는 전체 상태, 그 뒤로는 바뀐 것. 25초 동안 조용하면 살아 있다는 표시를 보낸다.
fn events(seat: crate::feed::Seat, pulse: bool, tongue: Option<String>) -> Response {
    const QUIET: u64 = 25;
    let idle = move || if pulse { format!("event: pulse\ndata: {QUIET}\n\n") } else { ":\n\n".into() };
    let body = stream::unfold((seat, tongue, true), move |(seat, tongue, first)| async move {
        let text = match tokio::time::timeout(Duration::from_secs(QUIET), seat.feed.next()).await {
            Ok((name, data)) => {
                let data = match &tongue {
                    Some(code) => told(data, code).await,
                    None => data,
                };
                let mut t = format!("event: {name}\ndata: {data}\n\n");
                if first && pulse {
                    t.push_str(&idle());
                }
                t
            }
            Err(_) => idle(),
        };
        Some((Ok::<_, std::convert::Infallible>(Bytes::from(text)), (seat, tongue, false)))
    });
    build(200, "text/event-stream; charset=utf-8", &[("cache-control", "no-store".into())], Body::from_stream(body))
}

/// 소식 하나를 그 언어로. 큰 상태를 옮기는 동안 다른 연결이 기다리지 않게 따로 돌린다.
async fn told(data: String, code: &str) -> String {
    let (from, code) = (data.clone(), code.to_string());
    tokio::task::spawn_blocking(move || i18n::told(&from, &code)).await.unwrap_or(data)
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

    #[test]
    fn ranges() {
        assert_eq!(span("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(span("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(span("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(span("bytes=2000-", 1000), None);
    }

    /// 화면의 언어를 알려 온 앱에는 소식도 그 언어로 가고, 알려 오지 않으면 그대로 간다.
    #[tokio::test]
    async fn news_come_in_the_language_of_the_screen() {
        async fn first(tongue: Option<&str>) -> String {
            let bus = std::sync::Arc::new(crate::feed::Bus::default());
            let seat = bus.join(true);
            bus.push("turn", json!({"label": "거절", "name": "거절"}).to_string());
            let mut body = events(seat, false, tongue.map(String::from)).into_body().into_data_stream();
            String::from_utf8(futures_util::StreamExt::next(&mut body).await.unwrap().unwrap().to_vec()).unwrap()
        }
        assert_eq!(first(None).await, "event: turn\ndata: {\"label\":\"거절\",\"name\":\"거절\"}\n\n");
        assert_eq!(first(Some("en")).await, "event: turn\ndata: {\"label\":\"Decline\",\"name\":\"거절\"}\n\n");
    }
}

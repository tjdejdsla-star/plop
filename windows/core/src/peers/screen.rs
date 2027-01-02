//! 붙인 컴퓨터의 plop 화면을 이 컴퓨터에서 통째로 쓰는 문. 여기로 온 요청을 그대로 그 컴퓨터에 보내고 답을 흘려 준다.
//!
//! 컴퓨터마다 이름이 다른 주소(plop-….localhost)라 화면이 적어 두는 것이 서로 섞이지 않고, 화면은 제가 다른 컴퓨터에서 열린 줄 안다.
//! 이 컴퓨터를 함께 쓰는 다른 사람도 이 주소를 두드릴 수 있으므로, open 이 준 한 번짜리 주소로 들어온 브라우저만 받는다.
use super::{book, road, said};
use crate::guard;
use crate::http::{Peer, MAX_BODY};
use crate::i18n;
use crate::link::far::Miss;
use crate::link::pipe::{Answer, Pipe};
use crate::link::{GIVE, TAKE};
use crate::prelude::*;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State as Ax};
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::Response;
use futures_util::stream;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// {port}: 화면이 적어 둔 것(크기, 고른 탭)은 주소에 딸리므로 다음에도 같은 번호로 연다
const DOOR: &str = "peers_door";
const ENTER: &str = "/.plop/enter";
const COOKIE: &str = "plop_door";
/// 한 번짜리 주소가 살아 있는 때
const TICKET: Duration = Duration::from_secs(60);
/// 화면이 이만큼 아무것도 부르지 않으면 길을 놓는다
const IDLE: Duration = Duration::from_secs(150);

#[derive(Default)]
struct Door {
    port: Mutex<Option<u16>>,
    /// 켤 때마다 새로 만드는 열쇠. 한 번짜리 주소로 들어온 브라우저만 쥔다
    key: OnceLock<String>,
    tickets: Mutex<Vec<(String, Instant)>>,
    /// 화면이 쓰는 동안 닫히지 않게 쥐고 있는 길과 마지막으로 쓴 때
    held: Mutex<HashMap<String, (Arc<Pipe>, Instant)>>,
}

impl Door {
    fn key(&self) -> &str {
        self.key.get_or_init(|| token(43))
    }

    /// 한 번짜리 표를 쓴다. 맞으면 true.
    fn spend(&self, ticket: &str) -> bool {
        let mut all = self.tickets.lock();
        all.retain(|(_, at)| at.elapsed() < TICKET);
        let had = all.iter().position(|(t, _)| t == ticket);
        had.map(|i| all.remove(i)).is_some()
    }
}

/// 그 컴퓨터의 주소 이름. 부르는 이름이 바뀌어도 같게 열쇠로 만든다.
fn host(v: &Value) -> String {
    format!("plop-{}.localhost", &sha256_hex(st(&v["k"]).as_bytes())[..10])
}

fn whose(s: &Store, host: &str) -> Option<String> {
    book::all(s).into_iter().find(|(_, v)| self::host(v) == host).map(|(name, _)| name)
}

/// 그 컴퓨터의 화면이 사는 주소("http://plop-….localhost:번호").
pub fn home(app: &A, name: &str) -> Result<String, Bad> {
    let Some(v) = book::all(&app.store).get(name).cloned() else {
        return bad(404, "연결된 컴퓨터가 아니에요.");
    };
    let port = stand(app).map_err(|e| Bad::new(500, format!("화면을 여는 주소를 만들지 못했어요: {e}")))?;
    Ok(format!("http://{}:{port}", host(&v)))
}

/// 그 화면들을 여는 문의 번호. 아직 열지 않았으면 없다.
pub fn port(app: &A) -> Option<u16> {
    *app.of::<Door>().port.lock()
}

/// 이 주소가 붙인 컴퓨터의 화면이면 그 이름. 창이 지금 무엇을 보이는지 이것으로 안다.
pub fn at(app: &A, uri: &str) -> Option<String> {
    let port = (*app.of::<Door>().port.lock())?;
    let (host, _) = uri.strip_prefix("http://")?.split_once(&format!(":{port}/"))?;
    whose(&app.store, host)
}

/// 그 화면으로 들어가는 주소. 1분 안에 한 번만 쓸 수 있다.
pub fn open(app: &A, name: &str) -> Result<String, Bad> {
    let (home, ticket) = (home(app, name)?, token(43));
    app.of::<Door>().tickets.lock().push((ticket.clone(), Instant::now()));
    Ok(format!("{home}{ENTER}?t={ticket}"))
}

/// 그 화면 안의 주소 하나를 다른 브라우저에서 열 주소. 그 브라우저는 아직 열쇠가 없다.
pub fn lend(app: &A, uri: &str) -> Option<String> {
    let name = at(app, uri)?;
    let path = uri.splitn(4, '/').nth(3)?;
    Some(format!("{}&to={}", open(app, &name).ok()?, url_part(&format!("/{path}"))))
}

/// 문이 없으면 연다 → 번호.
fn stand(app: &A) -> std::io::Result<u16> {
    let door = app.of::<Door>();
    let mut port = door.port.lock();
    if let Some(port) = *port {
        return Ok(port);
    }
    let was = u16::try_from(int(&app.store.get(DOOR)["port"])).unwrap_or(0);
    let bind = |p: u16| std::net::TcpListener::bind(("127.0.0.1", p));
    let listener = bind(was).or_else(|_| bind(0))?;
    listener.set_nonblocking(true)?;
    let at = listener.local_addr()?.port();
    let _in = app.rt.enter();
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let service = axum::Router::new().fallback(take).with_state(app.clone());
    app.rt.spawn(async move {
        if let Err(e) = axum::serve(listener, service.into_make_service_with_connect_info::<SocketAddr>()).await {
            note!("다른 컴퓨터의 화면을 여는 주소가 닫혔어요: {e}");
        }
    });
    if at != was {
        app.store.set(DOOR, json!({"port": at}));
    }
    *port = Some(at);
    Ok(at)
}

/// 쓰지 않는 길을 놓는다.
pub fn tidy(app: &A) {
    app.of::<Door>().held.lock().retain(|_, (pipe, at)| pipe.alive() && (pipe.busy() > 0 || at.elapsed() < IDLE));
}

pub fn forget(app: &A, name: &str) {
    app.of::<Door>().held.lock().remove(name);
}

// ---------------------------------------------------------------- 받아서 넘기기
enum Way {
    /// 들어왔다. 열쇠를 쥐여 주고 그 자리로
    In(String),
    To(String),
}

async fn take(Ax(app): Ax<A>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Response {
    let (head, body) = req.into_parts();
    let Ok(raw) = axum::body::to_bytes(body, MAX_BODY).await else {
        return crate::http::respond(Reply::Code(413, json!({"ok": false, "error": "글이 너무 길어요."})), None);
    };
    let uri = head.uri.path_and_query().map(|p| p.as_str()).unwrap_or("/").to_string();
    let rq = Arc::new(Rq::new(head.method.as_str(), &uri, head.headers, raw, Peer::Local(peer)));
    let (a, r) = (app.clone(), rq.clone());
    // 누가 보냈는지 찾는 것은 윈도우에 묻는 일이라 기다린다
    match tokio::task::spawn_blocking(move || enter(&a, &r, peer)).await {
        Ok(Ok(Way::In(to))) => welcome(&app, &to, guard::from_elsewhere(&rq, "")),
        Ok(Ok(Way::To(name))) => match pass(&app, &name, &rq).await {
            Ok(answer) => give(answer),
            Err(why) => missed(&rq, &name, &why),
        },
        Ok(Err(b)) => i18n::during(&rq.headers, || crate::http::respond(i18n::reply(Reply::Code(b.code, json!({"ok": false, "error": b.msg}))), None)),
        Err(_) => crate::http::respond(Reply::Code(500, json!({"ok": false, "error": "서버 안에서 문제가 생겼어요."})), None),
    }
}

/// 받아도 되는 요청인가 → 어느 컴퓨터로 보낼지.
fn enter(app: &A, rq: &Rq, peer: SocketAddr) -> Result<Way, Bad> {
    let door = app.of::<Door>();
    let port = door.port.lock().unwrap_or(0);
    let host = rq.header("host").unwrap_or("").to_lowercase();
    let Some(name) = host.strip_suffix(&format!(":{port}")).and_then(|h| whose(&app.store, h)) else {
        return bad(403, "허용되지 않은 주소로 들어왔어요.");
    };
    if guard::from_elsewhere(rq, &host) && !arriving(rq) {
        return bad(403, "다른 사이트에서 보낸 요청은 받지 않아요.");
    }
    if rq.path == ENTER && door.spend(rq.q("t").unwrap_or("")) {
        let inside = |p: &&str| p.starts_with('/') && !p[1..].starts_with(['/', '\\']);
        return Ok(Way::In(rq.q("to").filter(inside).unwrap_or("/").into()));
    }
    if !has_key(rq, door.key()) {
        return bad(401, "이 화면은 plop 창에서만 열 수 있어요. plop 에서 그 컴퓨터를 다시 골라 주세요.");
    }
    if !matches!(rq.method.as_str(), "GET" | "HEAD") && guard::from_job(app, peer, port) {
        return bad(403, "plop 이 맡긴 일 안에서는 다른 컴퓨터의 plop 을 다룰 수 없어요.");
    }
    Ok(Way::To(name))
}

/// 이 컴퓨터의 plop 에서 창째로 건너오는 길. 브라우저는 주소가 다르다고 다른 사이트에서 온 것으로 친다.
/// 한 번 쓰는 표가 있어야 들어온다.
fn arriving(rq: &Rq) -> bool {
    rq.path == ENTER && rq.header("sec-fetch-dest") == Some("document")
}

fn has_key(rq: &Rq, key: &str) -> bool {
    let given = rq.headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';'));
    given.filter_map(|c| c.trim().split_once('=')).any(|(k, v)| k == COOKIE && v == key)
}

/// 결과 글은 가둔 틀(sandbox) 안에서 제 그림을 부르는데, 브라우저는 그것을 다른 사이트로 쳐서 SameSite 가 있으면 열쇠를 싣지 않는다.
/// 다른 사이트가 부르는 것은 enter 가 머리말로 막는다.
///
/// 이 컴퓨터의 plop 화면에서 건너온 것(far)은 곧바로 넘기면 넘어간 뒤에도 다른 사이트에서 온 것으로 적혀 첫 화면밖에 못 연다.
/// 그래서 빈 화면을 한 번 딛고 이 주소 안에서 옮겨 간다.
fn welcome(app: &A, to: &str, far: bool) -> Response {
    let step = far && !matches!(to.split(['?', '#']).next(), Some("/"));
    let page = format!("<!doctype html><meta http-equiv=\"refresh\" content=\"0;url={}\">", plain_html(to));
    let mut r = Response::new(if step { Body::from(page) } else { Body::empty() });
    *r.status_mut() = if step { StatusCode::OK } else { StatusCode::FOUND };
    let cookie = format!("{COOKIE}={}; Path=/; HttpOnly; Secure; SameSite=None", app.of::<Door>().key());
    let h = r.headers_mut();
    if step {
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    } else {
        h.insert(header::LOCATION, HeaderValue::from_str(to).unwrap_or(HeaderValue::from_static("/")));
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        h.insert(header::SET_COOKIE, v);
    }
    r
}

async fn pass(app: &A, name: &str, rq: &Rq) -> Result<Answer, Miss> {
    let headers: Map<String, Value> = TAKE.iter().filter_map(|k| Some((k.to_string(), json!(rq.header(k)?)))).collect();
    // 끊긴 줄 모르던 길이면 한 번만 새로 붙어 다시 묻는다. 바꾸는 요청은 저쪽이 이미 했을 수 있어 다시 보내지 않는다
    let again = matches!(rq.method.as_str(), "GET" | "HEAD");
    for last in [!again, true] {
        let pipe = road::to(app, name).await?;
        app.of::<Door>().held.lock().insert(name.into(), (pipe.clone(), Instant::now()));
        match pipe.ask(&rq.method, rq.uri(), headers.clone(), rq.raw.clone()).await {
            Err(_) if !last && !pipe.alive() => {}
            done => return done,
        }
    }
    Err(Miss::Away)
}

/// 그 컴퓨터의 답을 그대로. 머리글은 폰에 주는 것만 받는다.
fn give(answer: Answer) -> Response {
    let body = stream::unfold(Some(answer.body), |body| async move {
        let mut body = body?;
        let got = body.next().await?;
        let left = got.is_ok().then_some(body);
        Some((got.map_err(|_| std::io::Error::other("끊겼어요")), left))
    });
    let mut r = Response::new(Body::from_stream(body));
    *r.status_mut() = StatusCode::from_u16(answer.code).unwrap_or(StatusCode::BAD_GATEWAY);
    let h = r.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    for (k, v) in &answer.headers {
        if let (true, Ok(k), Ok(v)) = (GIVE.contains(&k.as_str()), HeaderName::try_from(k), HeaderValue::from_str(st(v))) {
            h.insert(k, v);
        }
    }
    r
}

/// 닿지 않는다. 창을 여는 중이면 빈 화면 대신 까닭을 보이고, 닿을 때까지 스스로 다시 해 본다.
fn missed(rq: &Rq, name: &str, why: &Miss) -> Response {
    let why = said(why);
    if rq.header("sec-fetch-dest") != Some("document") {
        return i18n::during(&rq.headers, || {
            crate::http::respond(i18n::reply(Reply::Code(502, json!({"ok": false, "error": format!("{name}: {why}.")}))), None)
        });
    }
    let words =
        [("{name}", name.to_string()), ("{why}", i18n::note(why)), ("{hint}", i18n::note("켜지면 자동으로 연결돼요")), ("{again}", i18n::note("다시 해 보기"))];
    let page = words.iter().fold(include_str!("away.html").to_string(), |s, (k, v)| s.replace(k, &plain_html(v)));
    let mut r = Response::new(Body::from(page));
    *r.status_mut() = StatusCode::BAD_GATEWAY;
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn plain_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 브라우저는 다른 곳에서 넘어온 열기를 끝까지 다른 사이트의 것으로 적는다.
    #[test]
    fn a_window_opened_from_this_plop_steps_inside_before_it_goes_past_the_first_screen() {
        crate::temp::data("peers-screen");
        let p = crate::testing::Plop::new();
        let went = |to: &str, far: bool| {
            let r = welcome(&p.app, to, far);
            assert!(r.headers().contains_key(header::SET_COOKIE));
            (r.status().as_u16(), r.headers().get(header::LOCATION).map(|v| v.to_str().unwrap().to_string()))
        };
        assert_eq!(went("/macview/index.html", true), (200, None));
        for (to, far) in [("/macview/index.html", false), ("/", true), ("/#open=thread:3", true)] {
            assert_eq!(went(to, far), (302, Some(to.into())), "{to}");
        }
        assert_eq!(plain_html("/a\"><b>&"), "/a&quot;&gt;&lt;b&gt;&amp;");
    }
}

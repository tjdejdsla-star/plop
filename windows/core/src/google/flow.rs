//! 브라우저로 로그인하기. 답은 이 PC 의 잠깐 여는 주소(127.0.0.1 의 아무 포트)로만 받고, 한 번 쓰면 닫는다.
//! 물음표 뒤의 글은 남이 만들어 보낼 수도 있어, 우리가 연 요청의 표시(state)와 맞고 처음 온 것만 받는다.
use super::book::{self, Account, Book, Client, EMAIL, SERVICES};
use super::net::{self, Trouble};
use super::Live;
use crate::prelude::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(300);
const LATE: &str = "연결 시간이 지났어요. 다시 시도해 주세요.";
const SECRET_BYTES: usize = 48;

/// 진행 중인 로그인 하나.
pub struct Flow {
    /// 화면이 이 로그인을 알아보는 번호. 주소의 state 와는 상관없다
    pub id: String,
    state: String,
    verifier: String,
    until: Instant,
    client: Client,
    back: String,
    services: Vec<&'static str>,
    label: String,
    used: AtomicBool,
    closed: AtomicBool,
}

impl Flow {
    fn over(&self) -> bool {
        self.closed.load(Ordering::SeqCst) || Instant::now() >= self.until
    }
}

/// 마지막 로그인이 어떻게 됐나. state: waiting, done, again, partial, cancelled, expired, failed
#[derive(Clone)]
pub struct Last {
    pub id: String,
    pub state: &'static str,
    pub say: String,
}

/// 짐작할 수 없는 글.
fn unguessable() -> Result<String, Trouble> {
    let mut b = [0u8; SECRET_BYTES];
    getrandom::fill(&mut b).map_err(|_| Trouble::new(pc!("안전한 로그인 주소를 만들지 못했어요. PC를 다시 시작하고 해 보세요.")))?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

/// 로그인을 연다. 끝나지 않은 앞의 것은 거둔다: 브라우저를 닫았어도 다시 할 수 있게.
pub fn begin(app: &A, d: &Value) -> Result<Value, Trouble> {
    let services: Vec<&'static str> = {
        let asked: Vec<&str> = d["services"].as_array().into_iter().flatten().map(st).collect();
        let known: Vec<&'static str> = SERVICES.iter().map(|(k, _, _)| *k).filter(|k| asked.contains(k)).collect();
        if known.is_empty() || asked.iter().any(|a| !known.contains(a)) {
            return Err(Trouble::new("연결할 서비스를 골라 주세요."));
        }
        known
    };
    let label = book::label(&d["label"])?;
    let client = client(&d["desktop"])?;
    let door = TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.set_nonblocking(true).map(|()| l));
    let door = door.map_err(|_| Trouble::new(pc!("이 PC 에서 로그인 응답을 받을 준비를 하지 못했어요. 방화벽이나 백신을 확인해 주세요.")))?;
    let port = door.local_addr().map(|a| a.port()).unwrap_or_default();
    cancel(app);
    let flow = Arc::new(Flow {
        id: token(16),
        state: unguessable()?,
        verifier: unguessable()?,
        until: Instant::now() + WAIT,
        client,
        back: format!("http://127.0.0.1:{port}/"),
        services,
        label,
        used: AtomicBool::new(false),
        closed: AtomicBool::new(false),
    });
    let live = app.of::<Live>();
    live.tell(Last { id: flow.id.clone(), state: "waiting", say: "브라우저에서 Google 로그인을 마쳐 주세요.".into() });
    *live.pending.lock() = Some(flow.clone());
    let url = address(&live.places.lock().auth, &flow);
    let (a, f) = (app.clone(), flow.clone());
    App::thread("google-sign-in", move || listen(&a, &f, &door));
    Ok(json!({"id": flow.id, "url": url}))
}

/// 로그인에 쓸 앱: 등록한 것, 없으면 앞서 이은 계정의 것, 그것도 없으면 이번에 준 파일.
fn client(doc: &Value) -> Result<Client, Trouble> {
    let first = || Ok(Book::load()?.accounts.into_iter().next().map(|a| Client { id: a.id, secret: a.secret }));
    let mine = match book::client()? {
        Some(c) => Some(c),
        None => first()?,
    };
    match mine {
        Some(c) if doc.is_null() || book::client_of(doc)? == c => Ok(c),
        Some(_) => Err(Trouble::new(pc!("등록한 데스크톱 앱이 달라요. 먼저 이 PC의 등록을 확인하세요."))),
        None => book::client_of(doc),
    }
}

fn address(auth: &str, f: &Flow) -> String {
    let scopes: Vec<&str> = [EMAIL].into_iter().chain(f.services.iter().map(|s| book::scope(s))).collect();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(f.verifier.as_bytes()));
    let parts = [
        ("client_id", f.client.id.as_str()),
        ("redirect_uri", &f.back),
        ("response_type", "code"),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
        ("scope", &scopes.join(" ")),
        ("state", &f.state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    format!("{auth}?{}", parts.iter().map(|(k, v)| format!("{k}={}", url_part(v))).collect::<Vec<_>>().join("&"))
}

pub fn cancel(app: &A) {
    let now = app.of::<Live>().pending.lock().clone();
    if let Some(f) = now {
        close(app, &f, "cancelled", "Google 연결을 취소했어요.");
    }
}

/// 로그인 하나를 끝낸다. 이미 끝난 것이면 아무것도 하지 않는다.
fn close(app: &A, f: &Arc<Flow>, state: &'static str, say: &str) {
    let live = app.of::<Live>();
    let mut pending = live.pending.lock();
    if pending.as_ref().is_some_and(|p| Arc::ptr_eq(p, f)) {
        *pending = None;
        live.tell(Last { id: f.id.clone(), state, say: say.into() });
    }
    f.closed.store(true, Ordering::SeqCst);
}

fn listen(app: &A, f: &Arc<Flow>, door: &TcpListener) {
    while !f.over() && !app.closing() {
        match door.accept() {
            Ok((sock, from)) => answer(app, f, sock, from),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    close(app, f, "expired", LATE);
}

/// 브라우저가 돌아왔다. 창에는 짧게 말하고 닫게 한다.
fn answer(app: &A, f: &Arc<Flow>, mut sock: TcpStream, from: SocketAddr) {
    let _ = sock.set_nonblocking(false);
    let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
    let (code, say) = match read(&sock) {
        Some((path, host)) if from.ip().is_loopback() => came(app, f, &path, &host),
        _ => (400, NOT_OURS.to_string()),
    };
    let page = format!(
        "<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><title>plop</title><h2>plop</h2><p>{}</p><p>{}</p></html>",
        crate::i18n::home(),
        crate::i18n::note(&say),
        crate::i18n::note("창을 닫고 plop 으로 돌아가세요.")
    );
    let head = format!(
        "HTTP/1.1 {code} plop\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = sock.write_all(head.as_bytes()).and_then(|()| sock.write_all(page.as_bytes()));
}

const NOT_OURS: &str = "일치하는 요청이 없어요.";

/// 부른 주소와 Host.
fn read(sock: &TcpStream) -> Option<(String, String)> {
    let mut lines = BufReader::new(sock.take(16 * 1024)).lines();
    let first = lines.next()?.ok()?;
    let mut words = first.split(' ');
    let path = (words.next()? == "GET").then(|| words.next())??.to_string();
    let mut host = String::new();
    for line in lines {
        let line = line.ok()?;
        if line.is_empty() {
            return Some((path, host));
        }
        if let Some((_, v)) = line.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("host")) {
            host = v.trim().into();
        }
    }
    None
}

fn came(app: &A, f: &Arc<Flow>, path: &str, host: &str) -> (u16, String) {
    let query = path.strip_prefix("/?").unwrap_or("");
    let get = |name: &str| -> Vec<String> { url::form_urlencoded::parse(query.as_bytes()).filter(|(k, _)| k == name).map(|(_, v)| v.into_owned()).collect() };
    let ours = format!("http://{host}/") == f.back && matches!(&get("state")[..], [s] if same(s, &f.state));
    if !ours {
        return (400, NOT_OURS.into());
    }
    if f.over() || f.used.swap(true, Ordering::SeqCst) {
        return (410, "이 연결 요청은 끝났어요.".into());
    }
    let got = match (&get("error")[..], &get("code")[..]) {
        ([e], _) if e == "access_denied" => Err(Trouble::of("cancelled", "Google 연결을 취소했어요.")),
        ([], [code]) if !code.is_empty() => finish(app, f, code),
        (e, _) => {
            let name = e.first().map(|e| net::code(&json!(e))).unwrap_or_default();
            Err(Trouble::of(&name, "Google에서 연결을 마치지 못했어요. 다시 시도해 주세요."))
        }
    };
    match got {
        Ok((state, say)) => {
            close(app, f, state, &say);
            (200, say)
        }
        Err(t) => {
            note!("Google 로그인을 마치지 못했어요: {}", if t.kind.is_empty() { "problem" } else { &t.kind });
            let state = ["cancelled", "expired"].into_iter().find(|k| *k == t.kind).unwrap_or("failed");
            close(app, f, state, &t.say);
            (400, t.say)
        }
    }
}

/// 길이도 내용도 시간으로 새지 않게 견준다.
fn same(a: &str, b: &str) -> bool {
    Sha256::digest(a.as_bytes()).iter().zip(Sha256::digest(b.as_bytes())).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// 받은 번호를 토큰으로 바꿔 계정을 적는다 → (어떻게 됐나, 화면에 할 말)
fn finish(app: &A, f: &Arc<Flow>, code: &str) -> Result<(&'static str, String), Trouble> {
    let live = app.of::<Live>();
    let places = live.places.lock().clone();
    let form = [
        ("client_id", f.client.id.as_str()),
        ("client_secret", &f.client.secret),
        ("code_verifier", &f.verifier),
        ("code", code),
        ("redirect_uri", &f.back),
        ("grant_type", "authorization_code"),
    ];
    let got = net::token(&places, &form)?;
    let access = access_of(&got)?;
    // Google 의 동의 화면은 기능마다 네모를 따로 묻는다. 정말 허락한 것만 남긴다
    let given: Vec<&str> = st(&got["scope"]).split_whitespace().collect();
    let allowed: Vec<String> = f.services.iter().filter(|s| given.contains(&book::scope(s))).map(|s| s.to_string()).collect();
    if allowed.is_empty() {
        let names: Vec<&str> = SERVICES.iter().filter(|(k, _, _)| f.services.contains(k)).map(|(_, _, n)| *n).collect();
        return Err(Trouble::of("no_scope", format!("Google 화면에서 {} 항목에 체크해 주세요.", names.join("·"))));
    }
    let refresh = st(&got["refresh_token"]).to_string();
    if refresh.is_empty() {
        return Err(Trouble::new("지속 연결에 필요한 동의를 받지 못했어요. 다시 연결하세요."));
    }
    let who = net::who(&places, access)?;
    let (email, uid) = (st(&who["email"]).to_string(), st(&who["id"]).to_string());
    if who["verified_email"] != true || uid.is_empty() || !email.contains('@') || email.contains(char::is_whitespace) {
        return Err(Trouble::new("Google 계정의 확인된 이메일을 받지 못했어요."));
    }
    let part = allowed.len() < f.services.len();
    let new =
        Account { id: f.client.id.clone(), secret: f.client.secret.clone(), email, uid, refresh, services: allowed, grant: token(32), label: f.label.clone() };
    let only_mail = new.has("mail");
    let old = keep(app, f, new)?;
    Ok(match old {
        _ if part && only_mail => ("partial", "Drive는 허용하지 않아 메일만 연결했어요.".into()),
        _ if part => ("partial", "메일은 허용하지 않아 Drive만 연결했어요.".into()),
        Some(true) => ("done", "Google 계정을 다시 연결했어요.".into()),
        Some(false) => ("again", "이미 연결된 계정이라 새로 고쳤어요. 다른 계정을 추가하려면 Google 화면에서 '다른 계정 사용'을 고르세요.".into()),
        None => ("done", "Google 계정을 연결했어요.".into()),
    })
}

/// 계정을 적는다. 이미 있던 계정이면 자리와 별칭을 지킨다 → 있던 계정이면 그 연결이 풀려 있었나.
fn keep(app: &A, f: &Arc<Flow>, mut new: Account) -> Result<Option<bool>, Trouble> {
    let live = app.of::<Live>();
    let _one = live.book.lock();
    if f.over() {
        return Err(Trouble::of("expired", LATE));
    }
    let mut book = Book::load()?;
    let at = book.accounts.iter().position(|a| a.uid == new.uid);
    let was = match at {
        Some(at) => {
            if new.label.is_empty() {
                new.label = book.accounts[at].label.clone();
            }
            let grant = std::mem::replace(&mut book.accounts[at], new).grant;
            live.access.lock().remove(&grant);
            Some(live.stale.lock().remove(&grant))
        }
        None if book.accounts.len() >= book::MOST => {
            return Err(Trouble::new(format!("Google 계정은 {}개까지 연결할 수 있어요.", book::MOST)));
        }
        None => {
            book.accounts.push(new);
            None
        }
    };
    book.save()?;
    Ok(was)
}

/// 받은 접근 토큰. 이상한 글자가 든 것은 쓰지 않는다.
pub fn access_of(got: &Value) -> Result<&str, Trouble> {
    let t = st(&got["access_token"]);
    let fine = (8..=4096).contains(&t.len()) && t.bytes().all(|b| (0x21..=0x7e).contains(&b));
    if fine {
        Ok(t)
    } else {
        Err(Trouble::new("Google 인증 결과가 유효하지 않아요."))
    }
}

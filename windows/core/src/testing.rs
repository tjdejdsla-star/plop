//! 조각의 시험이 함께 쓰는 것: 저마다의 빈 저장소로 켠 plop.
use crate::http::{handle, Peer};
use crate::prelude::*;
use crate::store::memory_store;
use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderValue};
use parking_lot::Mutex;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;

pub struct Plop {
    pub app: A,
    _rt: tokio::runtime::Runtime,
}

impl Plop {
    pub fn new() -> Plop {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let app = App::with(rt.handle().clone(), memory_store());
        app.store.set("paused", true); // 줄에 선 일이 시작하지 않게. 시험에서는 진짜 AI 를 부르지 않는다
        Plop { app, _rt: rt }
    }

    pub fn store(&self) -> &Store {
        &self.app.store
    }

    /// 화면이 보내듯 부른다. 안 되면 번호만.
    pub fn call(&self, method: &str, path: &str, body: Value) -> Result<Value, u16> {
        self.call_with(method, path, body, &[]).map_err(|(code, _)| code)
    }

    /// 머리말을 붙여 부른다. 안 되면 (번호, 까닭).
    pub fn call_with(&self, method: &str, path: &str, body: Value, headers: &[(&'static str, &str)]) -> Result<Value, (u16, String)> {
        let raw = Bytes::from(if body.is_null() { String::new() } else { body.to_string() });
        let headers: HeaderMap = headers.iter().map(|(k, v)| (k.parse().unwrap(), HeaderValue::from_str(v).unwrap())).collect();
        match handle(&self.app, Rq::new(method, path, headers, raw, Peer::Phone("시험".into()))) {
            Reply::Json(v) => Ok(v),
            Reply::Code(code, v) => Err((code, v.to_string())),
            _ => panic!("JSON 이어야 한다"),
        }
    }
}

/// 사전은 Mac 에서 지을 때 Mac 의 말로 바뀐다. 소스에 적힌 글도 같은 말로 바꿔야 거기서 찾는다.
fn spoken_here(text: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        let mut out = vec![0; crate::spoken::mac::fill(text, &mut [])];
        crate::spoken::mac::fill(text, &mut out);
        return String::from_utf8(out).unwrap();
    }
    #[cfg(not(target_os = "macos"))]
    text.to_string()
}

/// 화면의 말이 영어일 때도 한글이 남는 글들. 새로 적은 글에 영어를 빠뜨렸는지 본다.
pub fn without_english<S: AsRef<str>>(texts: impl IntoIterator<Item = S>) -> Vec<String> {
    let headers = HeaderMap::from_iter([("x-plop-lang".parse().unwrap(), HeaderValue::from_static("en"))]);
    let english = |s: &str| crate::i18n::during(&headers, || crate::i18n::t(s));
    let korean = |s: &str| s.chars().any(|c| ('가'..='힣').contains(&c));
    texts.into_iter().map(|s| english(&spoken_here(s.as_ref()))).filter(|s| korean(s)).collect()
}

/// 상태를 만들며 띄운 스레드까지 plop 을 놓을 때까지 기다린다.
pub fn close(app: A) {
    let left = std::sync::Arc::downgrade(&app);
    drop(app);
    (0..300).find(|_| left.strong_count() == 0 || (std::thread::sleep(std::time::Duration::from_millis(50)), false).1);
}

/// 받은 부름들: (자리, 인증, 몸)
pub type Said = Arc<Mutex<Vec<(String, String, String)>>>;

/// 바깥 서비스를 흉내 내는 서버. 부른 것을 적고 answer(자리, 몸) 가 준 (번호, 답)을 돌려준다 → (주소, 받은 부름들)
pub fn web(answer: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> (String, Said) {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", door.local_addr().unwrap());
    let said: Said = Default::default();
    let kept = said.clone();
    std::thread::spawn(move || {
        for s in door.incoming().flatten() {
            let mut r = BufReader::new(s);
            let mut lines: Vec<String> = vec![];
            while !lines.last().is_some_and(|l| l.trim().is_empty()) {
                let mut l = String::new();
                if r.read_line(&mut l).unwrap_or(0) == 0 {
                    break;
                }
                lines.push(l);
            }
            let head = |k: &str| lines.iter().find_map(|l| l.to_lowercase().starts_with(k).then(|| l[k.len()..].trim().to_string())).unwrap_or_default();
            let mut body = vec![0; head("content-length:").parse().unwrap_or(0)];
            r.read_exact(&mut body).unwrap();
            let path = lines.first().and_then(|l| l.split(' ').nth(1)).unwrap_or("").to_string();
            let body = String::from_utf8_lossy(&body).into_owned();
            let (code, v) = answer(&path, &body);
            kept.lock().push((path, head("authorization:"), body));
            let v = v.to_string();
            let _ = write!(r.into_inner(), "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{v}", v.len());
        }
    });
    (base, said)
}

/// 글 속에 적힌 한국어 가운데 화면에 나가는 문장들(해요체로 끝나거나 띄어 쓴 것). 자리(`{}`, `{name}`)에는 3 을 넣는다.
pub fn korean_in(source: &str) -> Vec<String> {
    let text = regex::Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();
    let place = regex::Regex::new(r"\{[a-z_.]*\}").unwrap();
    let korean = |s: &str| s.chars().any(|c| ('가'..='힣').contains(&c));
    let said = |l: &str| text.captures_iter(l).map(|c| place.replace_all(&c[1], "3").into_owned()).collect::<Vec<_>>();
    let code = source.lines().map(|l| l.split("//").next().unwrap_or(l)).filter(|l| !["rx!(", "note(", "note!("].iter().any(|own| l.contains(own)));
    code.flat_map(said).filter(|s| korean(s) && s.contains(' ') && !s.starts_with(' ')).collect()
}

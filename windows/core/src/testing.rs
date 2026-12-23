//! 조각의 시험이 함께 쓰는 것: 저마다의 빈 저장소로 켠 plop.
use crate::http::{handle, Peer};
use crate::prelude::*;
use crate::store::memory_store;
use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderValue};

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

/// 화면의 말이 영어일 때도 한글이 남는 글들. 새로 적은 글에 영어를 빠뜨렸는지 본다.
pub fn without_english<S: AsRef<str>>(texts: impl IntoIterator<Item = S>) -> Vec<String> {
    let headers = HeaderMap::from_iter([("x-plop-lang".parse().unwrap(), HeaderValue::from_static("en"))]);
    let english = |s: &str| crate::i18n::during(&headers, || crate::i18n::t(s));
    let korean = |s: &str| s.chars().any(|c| ('가'..='힣').contains(&c));
    texts.into_iter().map(|s| english(s.as_ref())).filter(|s| korean(s)).collect()
}

/// 상태를 만들며 띄운 스레드까지 plop 을 놓을 때까지 기다린다.
pub fn close(app: A) {
    let left = std::sync::Arc::downgrade(&app);
    drop(app);
    (0..300).find(|_| left.strong_count() == 0 || (std::thread::sleep(std::time::Duration::from_millis(50)), false).1);
}

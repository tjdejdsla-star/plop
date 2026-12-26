//! 알림을 정해 둔 주소로 보낸다: ntfy, Slack·Discord 의 웹훅, 직접 만든 서버. 설정 파일에 적은 사람만 쓴다.
//! format: json(기본), text(글만), slack({"text"}), discord({"content"}).
use super::{Channel, News, Sent, Trouble};
use crate::prelude::*;
use crate::{keybox, outside};
use std::time::Duration;

pub fn send(c: &Channel, n: &News) -> Sent {
    let url = st(&c.conf["url"]);
    if !["https://", "http://"].iter().any(|s| url.starts_with(s)) {
        return Err(Trouble::new(0, "주소(url)가 http 로 시작하지 않아요"));
    }
    let words = n.words();
    let (ctype, body) = match st(&c.conf["format"]) {
        "text" => ("text/plain; charset=utf-8", words),
        "slack" => ("application/json", json!({"text": words}).to_string()),
        "discord" => ("application/json", json!({"content": head(&words, 1900)}).to_string()),
        _ => {
            let mut all = if n.extra.is_object() { n.extra.clone() } else { json!({}) };
            (all["kind"], all["title"], all["text"]) = (json!(n.kind), json!(n.title), json!(n.text));
            ("application/json", all.to_string())
        }
    };
    let mut ask = outside::agent(0, Duration::from_secs(20)).post(url).header("Content-Type", ctype);
    if let Some(key) = keybox::value(st(&c.conf["key"])) {
        ask = ask.header("Authorization", format!("Bearer {key}"));
    }
    for (k, v) in c.conf["headers"].as_object().into_iter().flatten() {
        ask = ask.header(k.as_str(), st(v));
    }
    let got = ask.send(body.as_bytes()).map_err(|e| Trouble::new(0, outside::why(&e)))?;
    match got.status().as_u16() {
        200..=299 => Ok(()),
        code => Err(Trouble::new(code, format!("받는 쪽이 거절했어요({code})"))),
    }
}

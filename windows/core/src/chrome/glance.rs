//! 지켜보는 페이지를 한 번 읽는다(signals/web). 사용자의 Chrome 뒤쪽에 새 탭을 열어 글만 읽고 바로 닫는다. 누르거나 적지 않는다.
use super::line::Line;
use super::{bar, Link};
use crate::prelude::*;
use std::time::Duration;

/// 확장이 이 탭들의 주인으로 적는 번호. 맡긴 일의 번호와 겹치지 않는다
const OWNER: i64 = -1;
const WAIT: Duration = Duration::from_secs(40);
/// 글을 나중에 채우는 페이지를 기다리는 틈
const FILL: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 2500 });
/// 한 번에 받는 글과 모두 받는 글(글자)
const PART: i64 = 10_000;
const MOST: i64 = 60_000;

pub struct Glance {
    /// 다 열린 뒤의 주소. 로그인이 풀렸으면 다른 곳이다
    pub url: String,
    pub title: String,
    pub text: String,
}

/// 열어 보지 않을 곳인가: 이 컴퓨터가 여는 화면과 plop.
pub fn shut(url: &str) -> bool {
    bar::barred(url, &bar::hosts())
}

/// 안 되면 확장이 적은 까닭. 이어져 있지 않으면 "away".
pub fn glance(app: &A, url: &str) -> Result<Glance, String> {
    let line = app.of::<Link>().line.lock().clone().ok_or("away")?;
    let hosts = bar::hosts();
    if bar::barred(url, &hosts) {
        return Err("own".into());
    }
    let ask = |mut what: Value| {
        (what["job"], what["bar"]) = (json!(OWNER), json!(hosts));
        line.ask(what, WAIT)
    };
    let tab = ask(json!({"do": "open"}))?["tab"].clone();
    let got = read(&ask, &tab, url);
    close(&line, &tab);
    got
}

fn read(ask: &dyn Fn(Value) -> Result<Value, String>, tab: &Value, url: &str) -> Result<Glance, String> {
    ask(json!({"do": "go", "tab": tab, "url": url}))?;
    std::thread::sleep(FILL);
    let mut out = Glance { url: String::new(), title: String::new(), text: String::new() };
    let mut from = 0;
    loop {
        let v = ask(json!({"do": "text", "tab": tab, "from": from, "most": PART}))?;
        out.text.push_str(st(&v["text"]));
        (out.url, out.title) = (st(&v["url"]).into(), st(&v["title"]).into());
        from += PART;
        if from >= int(&v["all"]).min(MOST) {
            return Ok(out);
        }
    }
}

/// 닫혔는지는 기다리지 않는다. 읽지 못했을 때도 탭을 남기지 않는다.
fn close(line: &Line, tab: &Value) {
    line.tell(&json!({"do": "close", "tab": tab, "job": OWNER}));
}

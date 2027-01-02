//! 키 시험: 그 곳에 해가 없는 읽기(모델 목록, 내 계정)를 한 번 물어 맞는 키인지 본다. 값은 답에도 기록에도 남기지 않는다.
use super::door::{base, header_for};
use super::shelf::{self, guess_auth};
use crate::outside;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

/// 곳마다 물어볼 자리. `{}` 에는 키가 들어간다.
const ASK: [(&str, &str); 10] = [
    ("api.anthropic.com", "/v1/models"),
    ("api.openai.com", "/v1/models"),
    ("generativelanguage.googleapis.com", "/v1beta/models"),
    ("api.github.com", "/user"),
    ("api.mistral.ai", "/v1/models"),
    ("api.groq.com", "/openai/v1/models"),
    ("openrouter.ai", "/api/v1/key"),
    ("api.deepseek.com", "/models"),
    ("api.x.ai", "/v1/models"),
    ("api.telegram.org", "/bot{}/getMe"),
];
/// 쓸 곳을 안 적은 키: 이름으로 짐작한다.
const BY_NAME: [(&str, &str); 11] = [
    ("gemini", "generativelanguage.googleapis.com"),
    ("google", "generativelanguage.googleapis.com"),
    ("claude", "api.anthropic.com"),
    ("anthropic", "api.anthropic.com"),
    ("openai", "api.openai.com"),
    ("gpt", "api.openai.com"),
    ("github", "api.github.com"),
    ("telegram", "api.telegram.org"),
    ("openrouter", "openrouter.ai"),
    ("mistral", "api.mistral.ai"),
    ("groq", "api.groq.com"),
];
const EVERY: f64 = 10.0;

#[derive(Default)]
struct Asked(Mutex<HashMap<String, f64>>);

fn path_of(host: &str) -> Option<&'static str> {
    ASK.iter().find(|(h, _)| *h == host).map(|(_, p)| *p)
}

/// 시험하고 결과를 그 키에 적는다.
pub fn test(app: &A, name: &str) -> Result<Value, Bad> {
    let Some(key) = shelf::one(&app.store, name) else { return bad(400, "그 이름의 키가 없어요.") };
    {
        let asked = app.of::<Asked>();
        let mut asked = asked.0.lock();
        if asked.get(name).is_some_and(|t| now() - t < EVERY) {
            return bad(400, "방금 테스트했어요. 10초 뒤에 다시 해 주세요.");
        }
        asked.insert(name.into(), now());
    }
    let low = name.to_lowercase();
    let guessed = || BY_NAME.iter().find(|(w, _)| low.contains(w)).map(|(_, h)| h.to_string());
    let host = key.hosts.iter().find(|h| path_of(h).is_some()).or(key.hosts.first()).cloned().or_else(guessed);
    let (ok, host, say, code) = match host {
        None => (None, String::new(), "사용할 주소가 없어 테스트할 수 없어요. 사용할 곳을 먼저 입력해 주세요.".into(), 0),
        Some(h) => {
            let auth = if key.hosts.is_empty() { guess_auth(std::slice::from_ref(&h)) } else { key.auth.as_str() };
            let (ok, say, code) = knock(name, auth, &h);
            (ok, h, say, code)
        }
    };
    let out = json!({"at": now(), "ok": ok, "host": host, "say": say, "code": code});
    shelf::edit(&app.store, name, |k| k.tested = Some(out.clone()));
    Ok(out)
}

/// (맞나, 할 말, 답의 번호)
fn knock(name: &str, auth: &str, host: &str) -> (Option<bool>, String, u16) {
    let Some(real) = shelf::value(name) else { return (Some(false), "키 보관소에서 키를 불러오지 못했어요.".into(), 0) };
    let path = path_of(host).unwrap_or("/").replace("{}", &url_part(&real).replace("%3A", ":"));
    let url = format!("{}{path}{}", base(host), if auth == "query-key" { format!("?key={}", url_part(&real)) } else { String::new() });
    let mut q = outside::agent(0, Duration::from_secs(15)).get(&url).header("accept", "application/json").header("host", host);
    if let Some((k, v)) = header_for(auth, &real).filter(|_| host != "api.telegram.org") {
        q = q.header(k, v);
    }
    if host == "api.anthropic.com" {
        q = q.header("anthropic-version", "2023-06-01");
    }
    match q.call() {
        Err(e) => (Some(false), format!("{host} 에 연결하지 못했어요({}).", outside::why(&e)), 0),
        Ok(r) => {
            let code = r.status().as_u16();
            let mut text = vec![];
            let _ = r.into_body().into_reader().take(4096).read_to_end(&mut text);
            let (ok, say) = read(host, code, &String::from_utf8_lossy(&text).to_lowercase());
            (ok, say, code)
        }
    }
}

/// 답의 번호와 글(소문자)을 쉬운 말로.
fn read(host: &str, code: u16, text: &str) -> (Option<bool>, String) {
    let known = path_of(host).is_some();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    match code {
        200..300 => (Some(true), format!("맞는 키예요. 방금 {host} 에서 확인했어요.")),
        401 | 403 if known => (Some(false), format!("{host} 에서 이 키를 받지 않았어요. 값이 틀렸거나 지워진 키예요.")),
        400 if has(&["invalid"]) && has(&["api key", "api_key"]) => (Some(false), format!("{host} 에서 이 키를 받지 않았어요. 값이 틀렸거나 지워진 키예요.")),
        401 | 403 => (Some(false), format!("{host} 에서 이 키를 받지 않았어요. 값이 틀렸거나, 이 곳은 다른 주소로 확인해야 할 수 있어요.")),
        402 | 429 => (Some(true), format!("키는 맞지만 {host} 에서 잔액이나 한도가 남지 않았다고 해요.")),
        _ if has(&["credit", "quota", "balance"]) => (Some(true), format!("키는 맞지만 {host} 에서 잔액이나 한도가 남지 않았다고 해요.")),
        _ if !known && code < 500 => (None, format!("{host} 에 연결됐어요. 이곳은 키를 확인할 주소를 몰라 연결만 확인했어요.")),
        _ => (Some(false), format!("{host} 에서 지금 답을 못 해요({code}). 잠시 뒤 다시 해 봐요.")),
    }
}

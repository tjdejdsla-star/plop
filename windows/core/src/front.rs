//! 제 도메인 앞에 Cloudflare Access 를 세워 두고 브라우저로 plop 을 여는 길(server/access_guard.py).
//!
//! 설정 access: `{"hosts": ["plop.example.com"], "team": "my-team", "owners": ["me@example.com"], "aud": []}`
//! Cloudflare 가 로그인한 사람에게 붙여 준 증표(JWT)를 plop 이 한 번 더 본다. 서명, 준 곳, 때, 이메일이 모두 맞아야 주인이다.
//! 앞의 문이 잘못 열리거나 누가 터널을 돌아와도 여기서 걸린다. team 이나 owners 가 비어 있으면 이 길은 닫혀 있다.
use crate::prelude::*;
use crate::{conf, outside};
use aws_lc_rs::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Duration;

/// 이 길로 온 주인의 이름표. 폰과 같은 만큼만 할 수 있다.
pub const WHO: &str = "web";
const STAMP: &str = "cf-access-jwt-assertion";
/// 모르는 열쇠를 다시 물을 때까지(초). 아무 증표나 보내 자꾸 묻게 하지 못한다.
const AGAIN: f64 = 30.0;

/// Cloudflare 가 알려 준 서명 열쇠. 이름마다 (n, e).
type Keys = HashMap<String, (Vec<u8>, Vec<u8>)>;

#[derive(Default)]
struct Ring {
    team: String,
    asked: f64,
    keys: Keys,
}

/// 주인이 제 도메인으로 보낸 요청인가. 이 길로 열어 둔 주소가 아니면 false.
pub fn owner(rq: &Rq, host: &str) -> Result<bool, Bad> {
    let all = conf::get();
    let c = &all["access"];
    if !has(&c["hosts"], host) {
        return Ok(false);
    }
    let team = st(&c["team"]);
    let stamp = rq.header(STAMP).filter(|_| !team.is_empty());
    let known = stamp.and_then(|s| read(s, |kid| key(team, kid))).is_some_and(|b| fits(&b, c, now()));
    if known {
        Ok(true)
    } else {
        bad(403, "로그인 확인이 안 됐어요. 다시 로그인해 주세요.")
    }
}

fn has(list: &Value, one: &str) -> bool {
    list.as_array().into_iter().flatten().any(|x| !one.is_empty() && st(x).trim().eq_ignore_ascii_case(one))
}

fn raw(part: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(part.trim_end_matches('=')).ok()
}

/// 서명이 맞는 증표에 적힌 것.
fn read(stamp: &str, key: impl Fn(&str) -> Option<(Vec<u8>, Vec<u8>)>) -> Option<Value> {
    let (said, sign) = stamp.rsplit_once('.')?;
    let (head, body) = said.split_once('.')?;
    let head: Value = serde_json::from_slice(&raw(head)?).ok()?;
    if head["alg"] != "RS256" {
        return None;
    }
    let (n, e) = key(st(&head["kid"]))?;
    RsaPublicKeyComponents { n, e }.verify(&RSA_PKCS1_2048_8192_SHA256, said.as_bytes(), &raw(sign)?).ok()?;
    serde_json::from_slice(&raw(body)?).ok()
}

/// 증표가 이 plop 의 주인에게, 지금 쓰라고 준 것인가.
fn fits(b: &Value, c: &Value, at: f64) -> bool {
    let for_us = |a: &Value| a.as_array().map_or_else(|| has(&c["aud"], st(a)), |all| all.iter().any(|x| has(&c["aud"], st(x))));
    st(&b["iss"]) == format!("https://{}.cloudflareaccess.com", st(&c["team"]))
        && num(&b["exp"]) > at - 30.0
        && num(&b["nbf"]).max(num(&b["iat"])) < at + 120.0
        && (c["aud"].as_array().is_none_or(Vec::is_empty) || for_us(&b["aud"]))
        && has(&c["owners"], st(&b["email"]).trim())
}

/// 이 이름의 서명 열쇠. 처음 보는 이름이면 Cloudflare 에 다시 묻는다(열쇠는 몇 주마다 바뀐다).
fn key(team: &str, kid: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    static RING: Mutex<Option<Ring>> = Mutex::new(None);
    let mut ring = RING.lock();
    let ring = ring.get_or_insert_with(Ring::default);
    if ring.team != team {
        *ring = Ring { team: team.into(), ..Ring::default() };
    }
    if !ring.keys.contains_key(kid) && now() - ring.asked > AGAIN {
        ring.asked = now();
        if let Some(keys) = ask(team) {
            ring.keys = keys;
        }
    }
    ring.keys.get(kid).cloned()
}

fn ask(team: &str) -> Option<Keys> {
    let name = team.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let url = format!("https://{team}.cloudflareaccess.com/cdn-cgi/access/certs");
    let mut got = name.then(|| outside::agent(0, Duration::from_secs(6)).get(&url).call())?.ok()?;
    let all: Value = got.body_mut().read_json().ok()?;
    let one = |k: &Value| Some((st(&k["kid"]).to_string(), (raw(st(&k["n"]))?, raw(st(&k["e"]))?)));
    let keys: Keys = all["keys"].as_array()?.iter().filter(|k| k["kty"] == "RSA").filter_map(one).collect();
    (!keys.is_empty()).then_some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::rsa::{KeyPair, KeySize};
    use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};

    fn sign(pair: &KeyPair, head: Value, body: &Value) -> String {
        let part = |v: &Value| URL_SAFE_NO_PAD.encode(v.to_string());
        let said = format!("{}.{}", part(&head), part(body));
        let mut sign = vec![0; pair.public_modulus_len()];
        pair.sign(&RSA_PKCS1_SHA256, &aws_lc_rs::rand::SystemRandom::new(), said.as_bytes(), &mut sign).unwrap();
        format!("{said}.{}", URL_SAFE_NO_PAD.encode(sign))
    }

    #[test]
    fn only_a_stamp_with_the_right_signature_is_read() {
        let (pair, other) = (KeyPair::generate(KeySize::Rsa2048).unwrap(), KeyPair::generate(KeySize::Rsa2048).unwrap());
        // 공개 열쇠의 적힌 꼴(DER): 머리 9바이트, n 256바이트, 사이 2바이트, e 3바이트
        let public = pair.public_key().as_ref();
        let (n, e) = (public[9..265].to_vec(), public[267..].to_vec());
        let key = |kid: &str| (kid == "a").then(|| (n.clone(), e.clone()));
        let body = json!({"email": "me@example.com"});
        let good = sign(&pair, json!({"alg": "RS256", "kid": "a"}), &body);
        assert_eq!(read(&good, key), Some(body.clone()));
        assert!(read(&sign(&pair, json!({"alg": "RS256", "kid": "b"}), &body), key).is_none(), "모르는 열쇠");
        assert!(read(&sign(&other, json!({"alg": "RS256", "kid": "a"}), &body), key).is_none(), "다른 열쇠로 한 서명");
        assert!(read(&sign(&pair, json!({"alg": "none", "kid": "a"}), &body), key).is_none());
        let swapped = URL_SAFE_NO_PAD.encode(json!({"email": "you@example.com"}).to_string());
        let parts: Vec<&str> = good.split('.').collect();
        assert!(read(&format!("{}.{swapped}.{}", parts[0], parts[2]), key).is_none(), "바꿔치기한 이메일");
        assert!(["", "a.b", "a.b.c", ".."].iter().all(|s| read(s, key).is_none()));
    }

    #[test]
    fn the_stamp_must_be_for_the_owner_and_for_now() {
        let c = json!({"team": "home", "owners": ["Me@example.com"], "aud": []});
        let good = json!({"iss": "https://home.cloudflareaccess.com", "email": "me@example.com", "iat": 1000, "exp": 2000, "aud": ["x"]});
        assert!(fits(&good, &c, 1500.0));
        assert!(!fits(&good, &c, 2100.0) && !fits(&good, &c, 800.0), "지난 것과 아직 이른 것");
        for (k, v) in [("iss", json!("https://away.cloudflareaccess.com")), ("email", json!("you@example.com")), ("email", Value::Null), ("exp", Value::Null)] {
            let mut b = good.clone();
            b[k] = v;
            assert!(!fits(&b, &c, 1500.0), "{k}");
        }
        let aud = |list: Value| fits(&good, &json!({"team": "home", "owners": ["me@example.com"], "aud": list}), 1500.0);
        assert!(aud(json!(["x"])) && !aud(json!(["y"])));
        assert!(!fits(&good, &json!({"team": "home", "aud": []}), 1500.0), "주인을 적지 않으면 아무도 아니다");
    }
}

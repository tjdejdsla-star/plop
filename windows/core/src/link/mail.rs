//! 짝지은 폰에 잠근 알림을 보낸다(server/link.py 의 notify). 중계와 Apple 은 안을 못 본다.
use super::{lan, noise, relay, Link};
use crate::prelude::*;
use std::net::ToSocketAddrs;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

pub const VERSION: &str = "1.0";
/// 잠그기 앞의 크기. 넘으면 Apple 이 받지 않아 글을 줄인다.
const MOST: usize = 2000;

/// 폰에 보낼 알림 하나.
#[derive(Clone, Default, Debug)]
pub struct Note {
    pub title: String,
    pub body: String,
    /// 소리도 글도 없이 앱만 깨운다
    pub silent: bool,
    /// passive, active, time-sensitive
    pub level: Option<&'static str>,
    pub thread: Option<String>,
    /// 같은 값이면 앞의 알림을 바꿔 쓴다
    pub collapse: Option<String>,
    pub badge: Option<i64>,
    /// 앱이 읽는 칸(어느 화면을 열지, 단추)
    pub data: Map<String, Value>,
    /// 이 폰들에만
    pub only: Option<Vec<String>>,
}

impl Note {
    /// 잠글 글. 너무 길면 본문을 반씩 줄인다.
    fn plain(&self) -> Vec<u8> {
        let mut body = head(&self.body, 900);
        loop {
            let mut m = json!({"title": head(&self.title, 120), "body": body});
            if !self.data.is_empty() {
                m["data"] = Value::Object(self.data.clone());
            }
            let raw = m.to_string().into_bytes();
            if raw.len() <= MOST || body.is_empty() {
                return raw;
            }
            body = head(&body, body.chars().count() / 2);
        }
    }

    fn letter(&self, push_id: &str, sealed: String) -> Value {
        let kind = if self.silent { "silent" } else { "alert" };
        let mut m = json!({"push_id": push_id, "c": sealed, "kind": kind, "level": self.level.unwrap_or("active")});
        let extra = [
            ("thread", self.thread.as_ref().map(|s| json!(s))),
            ("collapse", self.collapse.as_ref().map(|s| json!(s))),
            ("badge", self.badge.map(|n| json!(n))),
        ];
        for (k, v) in extra {
            if let Some(v) = v {
                m[k] = v;
            }
        }
        m
    }
}

/// 짝지은 폰마다 보내고, 보낸 수를 돌려준다. 바깥에 묻고 기다리므로 자물쇠를 쥐고 부르지 않는다.
pub fn send(link: &Link, note: &Note) -> usize {
    let to = conf::get()["link"]["push_url"].as_str().map(String::from).unwrap_or_else(relay::address);
    send_to(link, note, &to)
}

/// 폰이 따로 정한 곳이 없으면 to 로 보낸다.
pub(super) fn send_to(link: &Link, note: &Note, to: &str) -> usize {
    let plain = note.plain();
    let (mut sent, mut why) = (0, None);
    for (id, push) in link.listening() {
        if note.only.as_ref().is_some_and(|o| !o.contains(&id)) {
            continue;
        }
        let Some(Ok(sealed)) = noise::raw32(&push.key).map(|k| noise::seal_note(&k, &plain)) else { continue };
        // 이름이 그사이 집 안 주소로 바뀌었을 수 있어 보낼 때 다시 본다
        if push.url.as_ref().is_some_and(|u| !outside(u)) {
            continue;
        }
        let to = push.url.as_deref().unwrap_or(to);
        let got = post(link, &format!("{}/v1/push/send", to.trim_end_matches('/')), &note.letter(&push.id, sealed));
        if got["ok"] == true {
            sent += 1;
        } else if got["gone"] == true {
            link.set_push(&id, None);
            link.log.note(&format!("알림 번호가 만료돼 지움({id})"), "");
            why = Some("기기 번호가 지났어요");
        } else if !got.is_null() {
            why = Some("중계가 받지 않아요"); // 닿지 않은 것은 중계 줄이 따로 알린다
        }
    }
    if sent > 0 || why.is_some() {
        *link.unsent.lock() = why.filter(|_| sent == 0);
    }
    sent
}

/// 다른 데로 넘기는 답은 따라가지 않는다(집 안 주소로 끌고 가지 못하게).
/// 믿을 인증서는 중계 줄처럼 윈도우에 있는 것을 쓴다. 회사나 백신이 끼어드는 PC 에서도 둘이 똑같이 되게.
fn agent() -> ureq::Agent {
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    let c = ureq::Agent::config_builder().tls_config(tls).proxy(crate::proxy::way()).timeout_global(Some(Duration::from_secs(15))).max_redirects(0);
    c.http_status_as_error(false).user_agent(format!("plop-link/{VERSION}")).build().into()
}

fn post(link: &Link, url: &str, body: &Value) -> Value {
    let got = link.agent.get_or_init(agent).post(url).send_json(body).and_then(|mut r| r.body_mut().read_json::<Value>());
    got.unwrap_or_else(|e| {
        note!("폰 알림을 보내지 못했어요: {}", head(&e.to_string(), 120));
        Value::Null
    })
}

/// 폰이 알려 준 알림 주소를 써도 되나: https 이고 이름이 모두 바깥 주소로 풀릴 때만.
pub fn outside(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') {
        return false;
    }
    let named = if host.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) { host.to_string() } else { format!("{host}:443") };
    let ips: Vec<_> = named.to_socket_addrs().into_iter().flatten().collect();
    !ips.is_empty() && ips.iter().all(|a| lan::public(a.ip()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_notes_shrink_until_they_fit() {
        let n = Note { title: "제목".into(), body: "가".repeat(900), ..Note::default() };
        let raw = n.plain();
        assert!(raw.len() <= MOST);
        let v: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v["title"], "제목");
        assert_eq!(st(&v["body"]).chars().count(), 450);
        assert_eq!(v.get("data"), None);
    }

    #[test]
    fn a_letter_has_only_what_is_set() {
        let n = Note { collapse: Some("t:3".into()), badge: Some(2), ..Note::default() };
        assert_eq!(n.letter("id", "x".into()), json!({"push_id": "id", "c": "x", "kind": "alert", "level": "active", "collapse": "t:3", "badge": 2}));
        let quiet = Note { silent: true, level: Some("passive"), ..Note::default() };
        assert_eq!(quiet.letter("id", "x".into())["kind"], "silent");
    }

    #[test]
    fn push_addresses_inside_the_house_are_refused() {
        for u in ["http://8.8.8.8", "https://127.0.0.1", "https://192.168.0.1:8443/x", "https://[::1]/", "https://a@8.8.8.8", "https://"] {
            assert!(!outside(u), "{u}");
        }
        assert!(outside("https://8.8.8.8/v1") && outside("https://1.1.1.1:8443"));
    }
}

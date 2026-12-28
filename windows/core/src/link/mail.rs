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

    /// Apple이 일반 알림만 거절한 뒤 폰이 새 등록에서 요청한 경우. 내용과 단추는 기존처럼 모두 잠근다.
    fn waking(&self) -> Self {
        let mut copy = self.clone();
        copy.data.insert(
            "_phoneAlert".into(),
            json!({
                "id": token(16), "at": now(), "thread": self.thread, "level": self.level, "badge": self.badge
            }),
        );
        copy.silent = true;
        copy.collapse = None;
        copy.thread = None;
        copy.badge = None;
        copy.level = None;
        copy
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

/// 일반 알림만 명시적으로 거절된 경우에는 앱이 새로 등록하고 복구를 요청한 뒤에만 다시 보낸다.
/// 키나 기기가 바뀌었거나 예전 앱이면 그 알림을 넘기지 않는다.
fn registered_again(link: &Link, id: &str, key: &str) -> Option<super::Push> {
    for _ in 0..50 {
        if let Some(p) = link.device(id)?.push {
            return (p.key == key && p.direct.as_ref().is_some_and(|a| a.wake())).then_some(p);
        }
        if !link.lines.lock().iter().any(|l| l.device == id) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

fn deliver(link: &Link, note: &Note, push: &super::Push, to: &str) -> Option<Value> {
    // 복구 때는 폰이 무음 수신을 확인한 중계로 보낸다. 표시할 글은 여전히 폰에서만 풀린다.
    let recovery = push.direct.as_ref().is_some_and(|a| a.wake());
    let local = (!note.silent && recovery).then(|| note.waking());
    let note = local.as_ref().unwrap_or(note);
    let sealed = noise::seal_note(&noise::raw32(&push.key)?, &note.plain()).ok()?;
    if push.url.as_ref().is_some_and(|u| !outside(u)) {
        return None;
    }
    if !recovery {
        if let Some(got) = push.direct.as_ref().and_then(|address| address.send(note, &sealed)) {
            return Some(got);
        }
    }
    let to = push.url.as_deref().unwrap_or(to);
    Some(post(link, &format!("{}/v1/push/send", to.trim_end_matches('/')), &note.letter(&push.id, sealed)))
}

/// 폰이 따로 정한 곳이 없으면 to 로 보낸다.
pub(super) fn send_to(link: &Link, note: &Note, to: &str) -> usize {
    let (mut sent, mut why) = (0, None);
    for (id, mut push) in link.listening() {
        if note.only.as_ref().is_some_and(|o| !o.contains(&id)) {
            continue;
        }
        while let Some(got) = deliver(link, note, &push, to) {
            if got["ok"] == true {
                sent += 1;
            } else if got["gone"] == true {
                let alert = !note.silent && got["why"] == "Unregistered" && push.direct.as_ref().is_some_and(|a| !a.wake());
                if !link.lost_push(&id, &push, alert) {
                    break;
                }
                let cause = match st(&got["why"]) {
                    why @ ("BadDeviceToken" | "DeviceTokenNotForTopic" | "Unregistered") => why,
                    _ => "gone",
                };
                link.log.note(&format!("알림 번호가 만료돼 다시 등록을 요청했어요 ({cause})"), "");
                if let Some(new) = alert.then(|| registered_again(link, &id, &push.key)).flatten() {
                    push = new;
                    continue; // 새 등록은 반드시 wake이므로 두 번째 거절에는 반복하지 않는다.
                }
                why = Some("기기 번호가 지났어요");
            } else if !got.is_null() {
                why = Some("중계가 받지 않아요");
            }
            break;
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
    fn a_recovered_alert_preserves_the_question_inside_the_seal() {
        let mut n = Note {
            title: "내 차례예요".into(),
            thread: Some("thread-9".into()),
            badge: Some(2),
            collapse: Some("ask-5".into()),
            level: Some("time-sensitive"),
            ..Note::default()
        };
        n.data.insert("category2".into(), json!("HUB_ASK_TWO"));
        n.data.insert("askID".into(), json!(5));
        let m = n.waking();
        let v: Value = serde_json::from_slice(&m.plain()).unwrap();
        let d = &v["data"];
        assert_eq!(d["askID"], 5);
        assert_eq!(d["category2"], "HUB_ASK_TWO");
        assert_eq!(d["_phoneAlert"]["thread"], "thread-9");
        assert_eq!(d["_phoneAlert"]["badge"], 2);
        assert_eq!(d["_phoneAlert"]["level"], "time-sensitive");
        assert_eq!(m.letter("phone", "sealed".into()), json!({"push_id":"phone","c":"sealed","kind":"silent","level":"active"}));
        assert!(n.data.get("_phoneAlert").is_none() && !n.silent);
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

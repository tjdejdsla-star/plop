//! 개인용 본체의 기존 Apple 발송 설정을 쓴다. 설정이 없거나 짝지은 앱이 다르면 중계만 쓴다.
use super::live::{Apple, PASS};
use crate::link::mail::Note;
use crate::os::proc;
use crate::prelude::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Address {
    token: String,
    sandbox: bool,
    topic: String,
    #[serde(default)]
    wake: bool,
}

pub fn topic() -> Option<String> {
    let name = Apple::here()?.topic;
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))).then_some(name)
}

impl Address {
    pub fn wake(&self) -> bool {
        self.sandbox && self.wake
    }

    fn valid(&self) -> bool {
        (64..=200).contains(&self.token.len()) && self.token.len() % 2 == 0 && self.token.bytes().all(|c| c.is_ascii_hexdigit())
    }

    pub fn read(v: &Value) -> Option<Self> {
        let a: Self = serde_json::from_value(v.clone()).ok()?;
        (a.valid() && a.topic == topic()?).then_some(a)
    }

    /// 표와 기기 번호가 명령 인자나 기록에 드러나지 않게 curl 설정을 표준 입력으로 준다.
    /// Apple이 받았는지 불분명할 때 중계로 또 보내지 않는다.
    pub fn send(&self, note: &Note, sealed: &str) -> Option<Value> {
        let apple = Apple::here()?;
        if !self.valid() || self.topic != apple.topic || self.topic != topic()? {
            return None;
        }
        let pass = ticket(&apple)?;
        let host = if self.sandbox { "api.sandbox.push.apple.com" } else { "api.push.apple.com" };
        let kind = if note.silent { "background" } else { "alert" };
        let priority = if note.silent || note.level == Some("passive") { 5 } else { 10 };
        let mut config = format!(
            "url = \"https://{host}/3/device/{}\"\nheader = \"authorization: bearer {pass}\"\nheader = \"apns-topic: {}\"\nheader = \"apns-push-type: {kind}\"\nheader = \"apns-priority: {priority}\"\n",
            self.token, self.topic
        );
        if let Some(id) = note.collapse.as_deref().filter(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-:".contains(&b))) {
            config.push_str(&format!("header = \"apns-collapse-id: {id}\"\n"));
        }
        let mut curl = Command::new("curl");
        curl.args(["-q", "-sS", "--http2", "--max-time", "15", "--config", "-", "-w", "\n%{http_code}", "--data-binary", &body(note, sealed).to_string()]);
        let out = proc::output(&mut curl, Some(config.as_bytes()), Duration::from_secs(22));
        let output = out.as_ref().map_or("", |o| o.out.as_str());
        let (said, code) = output.rsplit_once('\n').unwrap_or(("", ""));
        let why = parse(said);
        response(code.trim(), st(&why["reason"]))
    }
}

fn ticket(apple: &Apple) -> Option<String> {
    static KEPT: Mutex<Option<(String, f64, String)>> = Mutex::new(None);
    let (at, mut kept) = (now(), KEPT.lock());
    if let Some((kid, made, pass)) = kept.as_ref() {
        if kid == &apple.kid && at - made < PASS {
            return Some(pass.clone());
        }
    }
    let pass = apple.pass(at)?;
    *kept = Some((apple.kid.clone(), at, pass.clone()));
    Some(pass)
}

fn body(note: &Note, sealed: &str) -> Value {
    let mut aps = if note.silent {
        json!({"content-available": 1})
    } else {
        json!({"alert": {"title-loc-key": "PLOP_PUSH_TITLE", "loc-key": "PLOP_PUSH_BODY"}, "mutable-content": 1,
            "sound": "default", "interruption-level": note.level.unwrap_or("active")})
    };
    if !note.silent {
        if let Some(t) = &note.thread {
            aps["thread-id"] = json!(t);
        }
        if let Some(n) = note.badge {
            aps["badge"] = json!(n);
        }
    }
    json!({"aps": aps, "e": sealed})
}

fn response(code: &str, reason: &str) -> Option<Value> {
    match (code, reason) {
        ("200", _) => Some(json!({"ok": true})),
        // 발송 설정 문제로 Apple이 확실히 거절한 경우만 중계로 넘긴다.
        ("403", _) | ("400", "DeviceTokenNotForTopic" | "BadTopic" | "TopicDisallowed") => None,
        ("410", _) | ("400", "BadDeviceToken") => Some(json!({"ok": false, "gone": true, "why": reason})),
        _ => Some(json!({"ok": false})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_hex_and_notifications_remain_sealed() {
        let mut a = Address { token: "ab".repeat(32), sandbox: true, topic: "app.local".into(), wake: false };
        assert!(a.valid());
        a.token.push_str("\n\\");
        assert!(!a.valid());
        let mut note = Note { title: "밖에 안 보일 내용".into(), badge: Some(1), ..Note::default() };
        let b = body(&note, "sealed");
        assert_eq!(b["aps"]["badge"], 1);
        assert_eq!(b["aps"]["mutable-content"], 1);
        assert!(!b.to_string().contains(&note.title));
        note.silent = true;
        assert_eq!(body(&note, "sealed"), json!({"aps": {"content-available": 1}, "e": "sealed"}));
    }

    #[test]
    fn waking_requires_an_opted_in_development_phone() {
        let mut a: Address = serde_json::from_value(json!({"token": "ab".repeat(32), "sandbox": true, "topic": "app.local"})).unwrap();
        assert!(!a.wake());
        a.wake = true;
        assert!(a.wake());
        a.sandbox = false;
        assert!(!a.wake());
    }

    #[test]
    fn ambiguous_delivery_is_not_repeated() {
        assert!(response("403", "InvalidProviderToken").is_none());
        assert_eq!(response("200", "").unwrap()["ok"], true);
        assert_eq!(response("410", "Unregistered").unwrap()["gone"], true);
        assert_eq!(response("", "").unwrap()["ok"], false);
        assert_eq!(response("502", "").unwrap()["ok"], false);
    }
}

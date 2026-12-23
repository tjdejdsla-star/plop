//! 다른 컴퓨터의 plop 에 붙기(server/peers.py 의 Tunnel). 이 컴퓨터가 폰의 자리에 서서 같은 약속(link/docs/PROTOCOL.md)으로 이야기한다.
//! 같은 Wi-Fi 를 먼저 두드리고, 안 되면 중계로 간다. 요청은 차례로 하나씩.
use super::frames::{self, Said, CHUNK};
use super::noise::{Caller, Lock, Raw};
use super::{home, lan, relay, wire};
use crate::prelude::*;
use futures_util::{SinkExt, StreamExt};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async_with_config, MaybeTlsStream, WebSocketStream};

const NEAR_LIMIT: Duration = Duration::from_secs(3);
const FAR_LIMIT: Duration = Duration::from_secs(12);
const ANSWER_LIMIT: Duration = Duration::from_secs(30);
/// 이보다 큰 답은 받지 않는다. 묻는 것은 모두 짧은 JSON 이다
const MOST: usize = 8 << 20;

/// 붙을 컴퓨터 한 대.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub key: Raw,
    pub room: String,
    pub relay: String,
    pub lan: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Miss {
    /// 닿지 않는다
    Away,
    /// 닿았지만 받지 않았다: unknown-device, pair-expired …
    Refused(String),
}

impl Place {
    /// 두드릴 문들. 같은 Wi-Fi 라며 인터넷의 주소를 주면 두드리지 않는다.
    fn doors(&self) -> Vec<(&'static str, String, Duration)> {
        let near = |h: &String| h.parse::<SocketAddr>().is_ok_and(|a| !lan::public(a.ip()));
        let mut out: Vec<_> = self.lan.iter().filter(|h| near(h)).map(|h| ("lan", format!("ws://{h}/v1/direct"), NEAR_LIMIT)).collect();
        if relay::on() && self.relay.starts_with("https://") {
            out.push(("relay", format!("{}/v1/client/{}", self.relay.replacen("https", "wss", 1), self.room), FAR_LIMIT));
        }
        out
    }
}

/// 잠긴 길 하나.
pub struct Far {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    tx: Lock,
    rx: Lock,
    pub via: &'static str,
    /// 같은 Wi-Fi 로 닿았으면 그 주소.
    pub near: Option<String>,
    /// 받는 쪽이 악수에서 한 말: 이름, 판, 지금의 주소들
    pub hello: Value,
    last: u32,
}

/// 붙는다. word 는 처음 짝지을 때만(QR 의 t).
pub async fn call(me: Raw, to: &Place, word: Option<&str>) -> Result<Far, Miss> {
    for (via, url, limit) in to.doors() {
        let Ok(Ok((ws, _))) = timeout(limit, connect_async_with_config(&url, Some(wire::config()), true)).await else { continue };
        match timeout(FAR_LIMIT, meet(ws, via, me, to, word)).await {
            Ok(Err(Miss::Away)) | Err(_) => {} // 그 주소를 지금은 다른 것이 쓸 수 있다. 다음 문으로
            Ok(done) => {
                let near = url.strip_prefix("ws://").and_then(|u| u.split('/').next()).map(String::from);
                return done.map(|far| Far { near, ..far });
            }
        }
    }
    Err(Miss::Away)
}

async fn meet(mut ws: WebSocketStream<MaybeTlsStream<TcpStream>>, via: &'static str, me: Raw, to: &Place, word: Option<&str>) -> Result<Far, Miss> {
    let mut say = json!({"v": 1, "name": home::pc_name(), "kind": crate::peers::os(), "app": crate::app::VERSION});
    if let Some(word) = word {
        say["pair"] = json!(word);
    }
    let mut caller = Caller::new(me, to.key);
    let first = caller.hello(say.to_string().as_bytes()).map_err(|_| Miss::Away)?;
    ws.send(Message::Binary(first.into())).await.map_err(|_| Miss::Away)?;
    let (said, tx, rx) = caller.join(&hear(&mut ws).await?).map_err(|_| Miss::Away)?;
    let hello: Value = serde_json::from_slice(&said).unwrap_or_default();
    if hello["ok"] != true {
        return Err(Miss::Refused(head(st(&hello["why"]), 60)));
    }
    Ok(Far { ws, tx, rx, via, near: None, hello, last: 0 })
}

async fn hear(ws: &mut WebSocketStream<MaybeTlsStream<TcpStream>>) -> Result<Vec<u8>, Miss> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Binary(raw))) => return Ok(raw.into()),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err(Miss::Away),
            Some(Ok(_)) => {}
        }
    }
}

impl Far {
    async fn say(&mut self, plain: &[u8]) -> Result<(), Miss> {
        let sealed = self.tx.seal(plain).map_err(|_| Miss::Away)?;
        self.ws.send(Message::Binary(sealed.into())).await.map_err(|_| Miss::Away)
    }

    /// 주소 하나를 부른다 → (번호, JSON 답).
    pub async fn ask(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<(i64, Value), Miss> {
        timeout(ANSWER_LIMIT, self.ask_now(method, path, body)).await.unwrap_or(Err(Miss::Away))
    }

    async fn ask_now(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<(i64, Value), Miss> {
        self.last += 1;
        let id = self.last;
        let raw = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        self.say(&frames::json(&json!({"t": "req", "id": id, "m": method, "p": path, "h": {"content-type": "application/json"}, "len": raw.len()}))).await?;
        for part in raw.chunks(CHUNK) {
            self.say(&frames::piece(id, part)).await?;
        }
        let (mut code, mut got) = (0, vec![]);
        loop {
            let sealed = hear(&mut self.ws).await?;
            let plain = self.rx.open(&sealed).map_err(|_| Miss::Away)?;
            match frames::read(&plain).ok_or(Miss::Away)? {
                Said::Piece(n, b) if n == id && got.len() + b.len() <= MOST => got.extend(b),
                Said::Piece(n, _) if n == id => return Err(Miss::Away),
                Said::Json(m) if m.get("id").and_then(Value::as_u64) == Some(id.into()) => match m.get("t").map(st) {
                    Some("head") => code = m.get("s").map(int).unwrap_or(0),
                    Some("end") => return Ok((code, serde_json::from_slice(&got).unwrap_or_default())),
                    Some("err") => return Err(Miss::Away),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    pub async fn bye(mut self) {
        let _ = timeout(Duration::from_secs(1), self.ws.close(None)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_near_addresses_and_a_safe_relay_are_knocked_on() {
        let lan = ["192.168.0.4:47821", "8.8.8.8:80", "evil.example:80", "[::1]:9"].map(String::from).to_vec();
        let p = Place { key: [1; 32], room: "abc".into(), relay: "http://relay.example".into(), lan };
        let near = p.doors();
        assert_eq!(near.iter().map(|d| d.1.as_str()).collect::<Vec<_>>(), ["ws://192.168.0.4:47821/v1/direct", "ws://[::1]:9/v1/direct"]);
        let far = Place { relay: "https://relay.example".into(), lan: vec![], ..p }.doors();
        assert_eq!((far.len(), far[0].1.as_str()), (1, "wss://relay.example/v1/client/abc"));
    }
}

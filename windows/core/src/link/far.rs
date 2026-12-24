//! 다른 컴퓨터의 plop 에 붙기(server/peers.py 의 Tunnel). 이 컴퓨터가 폰의 자리에 서서 같은 약속(link/docs/PROTOCOL.md)으로 이야기한다.
//! 같은 Wi-Fi 를 먼저 두드리고, 안 되면 중계로 간다. 붙은 뒤의 이야기는 pipe 가 맡는다.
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

/// 붙을 컴퓨터 한 대.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub key: Raw,
    pub room: String,
    pub relay: String,
    pub lan: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Miss {
    /// 닿지 않는다
    Away,
    /// 닿았지만 받지 않았다: unknown-device, pair-expired …
    Refused(String),
    /// 이 컴퓨터가 거는 열쇠나 그쪽의 열쇠를 읽지 못했다
    Keyless,
}

impl Place {
    /// 두드릴 문들. 같은 Wi-Fi 라며 인터넷의 주소를 주면 두드리지 않는다.
    fn doors(&self) -> Vec<(&'static str, String, Duration)> {
        let near = |h: &String| h.parse::<SocketAddr>().is_ok_and(|a| !lan::public(a.ip()));
        let mut out: Vec<_> = self.lan.iter().filter(|h| near(h)).map(|h| ("lan", format!("ws://{h}/v1/direct"), NEAR_LIMIT)).collect();
        if let Some(relay) = safe(&self.relay).filter(|_| relay::on()) {
            out.push(("relay", format!("{relay}/v1/client/{}", self.room), FAR_LIMIT));
        }
        out
    }
}

/// 중계의 웹소켓 주소. 잠그지 않은 것(http)은 이 컴퓨터 안에서 도는 중계일 때만 받는다.
fn safe(relay: &str) -> Option<String> {
    let inside = |h: &&str| h.parse::<SocketAddr>().is_ok_and(|a| a.ip().is_loopback());
    relay.strip_prefix("https://").map(|h| format!("wss://{h}")).or_else(|| relay.strip_prefix("http://").filter(inside).map(|h| format!("ws://{h}")))
}

pub(super) type Line = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// 막 붙은 잠긴 길. pipe 가 이어받아 이야기한다.
pub(super) struct Far {
    pub ws: Line,
    pub tx: Lock,
    pub rx: Lock,
    pub via: &'static str,
    /// 같은 Wi-Fi 로 닿았으면 그 주소.
    pub near: Option<String>,
    /// 받는 쪽이 악수에서 한 말: 이름, 판, 지금의 주소들
    pub hello: Value,
}

/// 건다. word 는 처음 짝지을 때만(QR 의 t).
pub(super) async fn call(me: Raw, to: &Place, word: Option<&str>) -> Result<Far, Miss> {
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

async fn meet(mut ws: Line, via: &'static str, me: Raw, to: &Place, word: Option<&str>) -> Result<Far, Miss> {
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
    Ok(Far { ws, tx, rx, via, near: None, hello })
}

async fn hear(ws: &mut Line) -> Result<Vec<u8>, Miss> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Binary(raw))) => return Ok(raw.into()),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err(Miss::Away),
            Some(Ok(_)) => {}
        }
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
        assert_eq!(safe("http://127.0.0.1:9").as_deref(), Some("ws://127.0.0.1:9"));
        assert!(safe("http://127.0.0.1.example:9").is_none() && safe("http://192.168.0.4:9").is_none());
    }
}

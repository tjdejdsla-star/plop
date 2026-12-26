//! 같은 Wi-Fi 에서 바로 잇는 문(server/link.py 의 _start_lan, _LanHandler). 중계를 거치지 않아 빠르다.
//! 방화벽이 막거나 포트가 차 있어도 중계로 이어지므로, 여기서 안 되는 것은 기록만 남긴다.
use super::bonjour::{self, Sign};
use super::session::{self, Out};
use super::wire::{self, PING, QUEUE};
use super::{Link, HELLO_SECONDS};
use crate::prelude::*;
use futures_util::{Stream, StreamExt};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{accept_async_with_config, WebSocketStream};

pub const PORT: u16 = 47821;
const INBOX: usize = 16;

/// 문의 형편.
#[derive(Default)]
pub struct Door {
    pub port: Option<u16>,
    pub error: Option<String>,
    sign: Option<Sign>,
    task: Option<tokio::task::AbortHandle>,
    hints: Vec<String>,
    looked: f64,
}

impl Door {
    pub fn signed(&self) -> bool {
        self.sign.is_some()
    }

    /// 폰이 먼저 두드려 볼 주소. 자리를 옮기면 바뀌므로 가끔 다시 본다.
    pub fn hints(&mut self) -> Vec<String> {
        let Some(port) = self.port else { return vec![] };
        if now() - self.looked > 60.0 {
            self.looked = now();
            // 문을 한 주소에만 열기로 했으면 다른 주소로는 닿지 않는다
            let only = bound().filter(|ip| !ip.is_unspecified());
            self.hints = only.map_or_else(addresses, |ip| vec![ip]).iter().map(|ip| format!("{ip}:{port}")).collect();
        }
        self.hints.clone()
    }

    /// 이을 폰이 있으면 열고 없으면 닫는다.
    pub fn settle(&mut self, app: &A, link: &Arc<Link>) {
        if !link.lan_needed() {
            if let Some(t) = self.task.take() {
                t.abort();
            }
            *self = Door::default();
        } else if self.task.is_none() {
            match bind() {
                Ok(l) => self.open(app, link, l),
                Err(e) => {
                    note!("같은 Wi-Fi 문을 열지 못했어요: {e}");
                    self.error = Some("port-busy".into());
                }
            }
        }
    }

    fn open(&mut self, app: &A, link: &Arc<Link>, l: std::net::TcpListener) {
        let _in = app.rt.enter();
        let (Ok(at), Ok(l)) = (l.local_addr(), TcpListener::from_std(l)) else { return };
        self.port = Some(at.port());
        self.error = None;
        self.sign = bonjour::hang(at.port(), &link.home().room);
        self.task = Some(app.rt.spawn(stand(app.clone(), link.clone(), l)).abort_handle());
    }
}

/// 문을 열 주소를 정해 두었으면 그것.
fn bound() -> Option<Ipv4Addr> {
    conf::get()["link"]["lan_bind"].as_str().and_then(|s| s.parse().ok())
}

/// 늘 쓰는 포트가 차 있으면 빈 자리로. 폰은 QR 과 이름표로 포트를 안다.
fn bind() -> std::io::Result<std::net::TcpListener> {
    let link = &conf::get()["link"];
    let set = link["lan_port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
    // 앞선 판과 나란히 깔린 앱은 다른 문을 쓴다(apple/Mac/core.plist)
    let given = || std::env::var("PLOP_LAN_PORT").ok().and_then(|p| p.parse().ok());
    let port = set.or_else(given).unwrap_or(PORT);
    let ip = bound().unwrap_or(Ipv4Addr::UNSPECIFIED);
    let l = std::net::TcpListener::bind((ip, port)).or_else(|_| std::net::TcpListener::bind((ip, 0)))?;
    l.set_nonblocking(true)?;
    Ok(l)
}

// ---------------------------------------------------------------- 주소
fn tailscale(ip: Ipv4Addr) -> bool {
    ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])
}

/// 폰에 알려 줄 이 PC 의 주소: 인터넷으로 나갈 때 쓰는 것과 Tailscale. 보내지 않고 길만 물어본다.
fn addresses() -> Vec<Ipv4Addr> {
    let through = |to: &str| {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect(to).ok()?;
        match s.local_addr().ok()?.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        }
    };
    let mut out: Vec<Ipv4Addr> = through("192.0.2.1:9").into_iter().filter(|ip| ip.is_private() || tailscale(*ip)).collect();
    out.extend(through("100.100.100.100:9").filter(|ip| tailscale(*ip) && !out.contains(ip)));
    out
}

/// 인터넷 어디서나 닿는 주소인가. 이 문은 같은 Wi-Fi 와 Tailscale 만 받는다.
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            let kept = v.is_private() || v.is_loopback() || v.is_link_local() || v.is_documentation() || v.is_multicast() || tailscale(v);
            !(kept || a == 0 || a >= 240 || (a, b, c) == (192, 0, 0) || a == 198 && (b == 18 || b == 19))
        }
        IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(v4) => public(IpAddr::V4(v4)),
            None => v.segments()[0] & 0xe000 == 0x2000 && v.segments()[..2] != [0x2001, 0xdb8],
        },
    }
}

// ---------------------------------------------------------------- 아직 누구인지 모르는 접속
const MOST: usize = 48;
const MOST_FROM_ONE: usize = 8;

/// 꽉 차면 새 접속을 막지 않고 가장 오래 버틴 것을 끊는다. 짝지은 폰은 곧바로 열쇠를 대므로 밀리지 않는다.
#[derive(Default)]
pub struct Waiting(Mutex<VecDeque<(IpAddr, Arc<Notify>)>>);

/// 기다리는 자리 하나. 누구인지 알면 비운다.
pub struct Seat {
    of: Arc<Waiting>,
    cut: Arc<Notify>,
}

impl Waiting {
    fn enter(self: &Arc<Self>, ip: IpAddr) -> Seat {
        let cut = Arc::new(Notify::new());
        let mut q = self.0.lock();
        let first_here = q.iter().position(|(i, _)| *i == ip);
        let full_here = q.iter().filter(|(i, _)| *i == ip).count() >= MOST_FROM_ONE;
        let old = if full_here { first_here } else { (q.len() >= MOST).then_some(0) };
        if let Some((_, old)) = old.and_then(|i| q.remove(i)) {
            old.notify_one();
        }
        q.push_back((ip, cut.clone()));
        Seat { of: self.clone(), cut }
    }
}

impl Seat {
    /// 새 접속에 밀려날 때까지 기다린다.
    pub async fn pushed_out(&self) {
        self.cut.notified().await
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.of.0.lock().retain(|(_, c)| !Arc::ptr_eq(c, &self.cut));
    }
}

// ---------------------------------------------------------------- 손님 받기
pub(super) async fn stand(app: A, link: Arc<Link>, door: TcpListener) {
    let waiting = Arc::new(Waiting::default());
    loop {
        match door.accept().await {
            Ok((stream, from)) if !public(from.ip()) => {
                tokio::spawn(guest(app.clone(), link.clone(), stream, from.ip(), waiting.enter(from.ip())));
            }
            Ok(_) => {}
            Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

async fn guest(app: A, link: Arc<Link>, stream: TcpStream, ip: IpAddr, seat: Seat) {
    let met = tokio::select! {
        _ = seat.pushed_out() => return,
        met = tokio::time::timeout(Duration::from_secs(HELLO_SECONDS), greet(stream)) => met,
    };
    let Ok(Some(ws)) = met else { return };
    let via = if matches!(ip, IpAddr::V4(v) if tailscale(v)) { "tailscale" } else { "lan" };
    let (sink, stream) = ws.split();
    let (out, queue) = mpsc::channel(QUEUE);
    let (to, inbox) = mpsc::channel(INBOX);
    let talk = session::run(app, link, Out { cid: None, tx: out.clone() }, via, inbox, Some(seat));
    let line = async {
        let mut hear = std::pin::pin!(hear(stream, to, out));
        tokio::select! {
            _ = &mut hear => return,
            _ = wire::write(sink, queue) => {}
        }
        // 닫는 말이 폰에 닿도록 폰이 끊기를 잠깐 기다린다
        let _ = tokio::time::timeout(Duration::from_secs(1), hear).await;
    };
    tokio::join!(talk, line);
}

/// 폰이 부르는 주소면 웹소켓으로 바꾸고, 아니면 여기가 아니라고 답한다.
async fn greet(mut stream: TcpStream) -> Option<WebSocketStream<TcpStream>> {
    const ASK: &[u8] = b"GET /v1/direct";
    let mut first = [0; ASK.len() + 1];
    loop {
        let n = stream.peek(&mut first).await.ok()?;
        if n == 0 {
            return None;
        }
        if n == first.len() && first.starts_with(ASK) && matches!(first[ASK.len()], b' ' | b'?') {
            break;
        }
        if n == first.len() || !ASK.starts_with(&first[..n]) {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 10\r\nConnection: close\r\n\r\nplop link\n").await;
            return None;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let _ = stream.set_nodelay(true);
    accept_async_with_config(stream, Some(wire::config())).await.ok()
}

/// 폰이 보낸 틀을 넘긴다. 폰이 끊거나 오래 답이 없으면 끝난다.
async fn hear(mut stream: impl Stream<Item = Result<Message, Error>> + Unpin, to: mpsc::Sender<Vec<u8>>, out: mpsc::Sender<Message>) {
    let mut quiet = Duration::ZERO;
    while quiet < wire::DEAD {
        match tokio::time::timeout(PING, stream.next()).await {
            Err(_) => {
                quiet += PING;
                let _ = out.try_send(Message::Ping(Default::default()));
            }
            Ok(Some(Ok(Message::Close(_))) | Some(Err(_)) | None) => return,
            Ok(Some(Ok(m))) => {
                quiet = Duration::ZERO;
                if let Message::Binary(raw) = m {
                    // 이야기가 끝난 뒤에 온 것은 버린다
                    let _ = to.send(raw.into()).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_near_addresses_may_knock() {
        let far = |s: &str| public(s.parse().unwrap());
        assert!(far("8.8.8.8") && far("2606:4700::1111") && far("::ffff:1.1.1.1"));
        for near in ["127.0.0.1", "192.168.0.7", "10.1.2.3", "100.101.1.2", "169.254.1.1", "::1", "fe80::1", "fd00::1", "::ffff:10.0.0.1", "0.0.0.0"] {
            assert!(!far(near), "{near}");
        }
    }

    #[tokio::test]
    async fn the_oldest_stranger_makes_room_for_a_new_one() {
        let w = Arc::new(Waiting::default());
        let ip = |n: u8| IpAddr::from([10, 0, 0, n]);
        let mut seats: Vec<Seat> = (0..MOST_FROM_ONE).map(|_| w.enter(ip(1))).collect();
        let other = w.enter(ip(2));
        seats.push(w.enter(ip(1)));
        tokio::time::timeout(Duration::from_secs(1), seats[0].pushed_out()).await.expect("맨 앞 것이 밀려난다");
        assert_eq!(w.0.lock().len(), MOST_FROM_ONE + 1);
        drop(other);
        drop(seats);
        assert!(w.0.lock().is_empty());
    }
}

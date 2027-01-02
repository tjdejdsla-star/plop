//! 중계로 나가는 줄 하나(server/link.py 의 _relay_loop). 집 밖의 폰은 이 줄로 들어온다.
//! 짝지은 폰도 살아 있는 짝 표도 없으면 열지 않는다. 끊기면 스스로 다시 붙는다.
use super::frames::{self, CLOSE, DATA, OPEN};
use super::session::{self, Out};
use super::wire::{self, nap, Clock, DEAD, PING, QUEUE, TICK};
use super::{noise, Link};
use crate::prelude::*;
use futures_util::{Stream, StreamExt};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{connect_async_with_config, MaybeTlsStream, WebSocketStream};

const HOME: &str = "https://relay.sungdong.app";
const FIRST_WAIT: u64 = 2;
const LONGEST_WAIT: u64 = 60;
/// 이만큼도 못 가고 끊긴 줄은 붙지 못한 것과 같이 센다. 받자마자 끊는 중계를 쉬지 않고 두드리지 않게.
const STEADY: Duration = Duration::from_secs(5);
/// 같은 열쇠로 다른 곳이 붙었을 때 쉬는 시간. 서로 밀어내지 않게 길게 둔다.
const STEP_BACK: u64 = 120;
const DIAL_LIMIT: Duration = Duration::from_secs(20);
/// 폰 하나의 말을 쌓아 두는 틀의 수.
const INBOX: usize = 16;
pub const SAY: &str =
    pc!("외부에서도 폰이 이 PC 에 연결되도록 중계 서버를 거쳐요. 중계 서버는 암호화된 데이터만 전달하고 내용은 볼 수 없어요. 끄면 같은 Wi-Fi 에서만 연결돼요.");

/// 화면에 보일 줄의 형편.
#[derive(Default)]
pub struct Health {
    pub online: bool,
    pub error: Option<String>,
    /// 언제부터 붙지 못했나
    since: Option<f64>,
}

impl Health {
    pub fn now(&mut self, online: bool, error: Option<String>) {
        let since = error.as_ref().and(self.since.or(Some(now())));
        *self = Health { online, error, since };
    }

    /// 이만큼 이어서 붙지 못했으면 그 까닭.
    pub fn down_for(&self, secs: f64) -> Option<&str> {
        self.error.as_deref().filter(|_| self.since.is_some_and(|at| now() - at >= secs))
    }
}

fn chosen() -> Option<String> {
    let set = conf::get()["link"]["relay"].as_str().map(String::from);
    set.or_else(|| std::env::var("PLOP_LINK_RELAY").ok()).map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty())
}

/// 중계 주소. 폰은 이것으로 어디에 붙을지 안다.
pub fn address() -> String {
    chosen().unwrap_or_else(|| HOME.into())
}

/// 설정에서 켜 두었나.
pub fn on() -> bool {
    let link = &conf::get()["link"];
    link["relay"] != false && link["relay_on"] != false
}

/// 실제로 붙어도 되나. 개발하는 리눅스와 Mac 의 시험에서는 주소를 따로 적었을 때만 붙는다(시험이 진짜 중계에 닿지 않게).
pub fn may_dial() -> bool {
    on() && (cfg!(windows) || cfg!(all(target_os = "macos", not(test))) || chosen().is_some())
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// 줄이 끝난 까닭.
enum End {
    Gone,
    /// 같은 열쇠로 다른 곳이 붙었다
    Replaced,
    Slept,
    /// 이을 까닭이 없어졌다(중계 끄기, 마지막 폰 끊기, 끄는 중)
    Unwanted,
}

/// plop 이 켜져 있는 동안 도는 일 하나.
pub async fn keep(app: A, link: Arc<Link>) {
    let mut turn = link.turn.subscribe();
    let mut wait = FIRST_WAIT;
    while !app.closing() {
        if !link.relay_needed() {
            wait = FIRST_WAIT;
            if turn.changed().await.is_err() {
                return;
            }
            continue;
        }
        let (end, steady) = match dial(&link).await {
            Ok(ws) => {
                let since = Instant::now();
                link.relay_is(true, None);
                let end = serve(&app, &link, ws, &mut turn).await;
                link.relay_is(false, None);
                (end, since.elapsed() > STEADY)
            }
            Err(why) => {
                link.relay_is(false, Some(why));
                (End::Gone, false)
            }
        };
        if steady {
            wait = FIRST_WAIT;
        }
        let rest = match end {
            End::Unwanted | End::Slept => continue,
            End::Gone if steady => 1,
            End::Gone => {
                let now = wait;
                wait = (wait * 2).min(LONGEST_WAIT);
                now
            }
            End::Replaced => {
                link.relay_is(false, Some("replaced".into()));
                link.log.note(pc!("다른 곳에서 같은 PC 키로 중계 서버에 연결해 잠시 대기함"), "");
                STEP_BACK
            }
        };
        if nap(&mut turn, rest).await {
            wait = FIRST_WAIT;
        }
    }
}

async fn dial(link: &Link) -> Result<Ws, String> {
    let home = link.home();
    let url = format!("{}/v1/host/{}", address().replacen("http", "ws", 1), home.room);
    let unreachable = |e: String| format!("relay-unreachable: {}", head(&e, 120));
    let mut rq = url.into_client_request().map_err(|e| unreachable(e.to_string()))?;
    let marks =
        [("authorization", format!("Bearer {}", noise::b64(&home.token))), ("x-plop-version", crate::app::VERSION.into()), ("user-agent", "plop-link".into())];
    for (k, v) in marks {
        rq.headers_mut().insert(k, v.parse().map_err(|_| unreachable("머리글".into()))?);
    }
    match tokio::time::timeout(DIAL_LIMIT, connect_async_with_config(rq, Some(wire::config()), true)).await {
        Ok(Ok((ws, _))) => Ok(ws),
        Ok(Err(Error::Http(r))) => Err(format!("relay-refused-{}: {}", r.status().as_u16(), r.status())),
        Ok(Err(e)) => Err(unreachable(e.to_string())),
        Err(_) => Err(unreachable("답이 늦어요".into())),
    }
}

async fn serve(app: &A, link: &Arc<Link>, ws: Ws, turn: &mut watch::Receiver<u64>) -> End {
    let (sink, stream) = ws.split();
    let (out, queue) = mpsc::channel(QUEUE);
    let mut host = Host { app: app.clone(), link: link.clone(), out: out.clone(), phones: HashMap::new() };
    let mut write = std::pin::pin!(wire::write(sink, queue));
    let end = tokio::select! {
        end = host.hear(stream, turn) => end,
        _ = &mut write => End::Gone,
    };
    if let End::Unwanted = end {
        let bye = async {
            let _ = out.send(Message::Close(None)).await;
            write.await
        };
        let _ = tokio::time::timeout(Duration::from_secs(1), bye).await;
    }
    end
}

/// 중계 한 줄 위의 폰들. 연결 번호마다 받는 곳이 있다.
struct Host {
    app: A,
    link: Arc<Link>,
    out: mpsc::Sender<Message>,
    phones: HashMap<u32, mpsc::Sender<Vec<u8>>>,
}

impl Host {
    async fn hear(&mut self, mut stream: impl Stream<Item = Result<Message, Error>> + Unpin, turn: &mut watch::Receiver<u64>) -> End {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let (mut clock, mut heard, mut asked) = (Clock::new(), Instant::now(), Instant::now());
        loop {
            tokio::select! {
                got = stream.next() => {
                    heard = Instant::now();
                    match got {
                        Some(Ok(Message::Binary(raw))) => self.take(&raw).await,
                        Some(Ok(Message::Close(c))) if c.as_ref().is_some_and(|c| u16::from(c.code) == 4001) => return End::Replaced,
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return End::Gone,
                        Some(Ok(_)) => {} // "pong"
                    }
                }
                _ = tick.tick() => {
                    if clock.slept() {
                        return End::Slept;
                    }
                    if heard.elapsed() > DEAD {
                        return End::Gone;
                    }
                    if heard.elapsed() > PING && asked.elapsed() > PING {
                        asked = Instant::now();
                        let _ = self.out.try_send(Message::text("ping"));
                    }
                }
                _ = turn.changed() => if !self.link.relay_needed() || self.app.closing() {
                    return End::Unwanted;
                },
            }
        }
    }

    async fn take(&mut self, raw: &[u8]) {
        let Some((kind, cid, body)) = frames::read_outer(raw) else { return };
        match kind {
            OPEN => {
                self.phones.retain(|_, p| !p.is_closed());
                let (tx, inbox) = mpsc::channel(INBOX);
                self.phones.insert(cid, tx);
                let out = Out { cid: Some(cid), tx: self.out.clone() };
                tokio::spawn(session::run(self.app.clone(), self.link.clone(), out, "relay", inbox, None));
            }
            DATA => {
                if let Some(p) = self.phones.get(&cid) {
                    if p.send(body.to_vec()).await.is_err() {
                        self.phones.remove(&cid);
                    }
                }
            }
            CLOSE => {
                self.phones.remove(&cid);
            }
            _ => {}
        }
    }
}

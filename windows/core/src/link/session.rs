//! 폰 하나와의 잠긴 대화(server/link.py 의 Session). 악수로 누구인지 확인하고, 폰이 한 말을 알아듣는다.
use super::devices::{Device, Push};
use super::frames::{self, Said};
use super::lan::Seat;
use super::noise::{self, Lock};
use super::request::{self, Ask};
use super::{Link, HELLO_SECONDS};
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::tungstenite::protocol::frame::{coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::Message;

/// 폰 하나가 한꺼번에 열어 두는 요청 수.
const MAX_ASKS: usize = 32;

/// 나가는 길. 중계는 줄 하나에 폰 여럿을 싣고(연결 번호), 같은 Wi-Fi 는 폰마다 줄이 따로다.
#[derive(Clone)]
pub struct Out {
    pub cid: Option<u32>,
    pub tx: mpsc::Sender<Message>,
}

impl Out {
    async fn send(&self, sealed: Vec<u8>) -> bool {
        let raw = match self.cid {
            Some(cid) => frames::outer(frames::DATA, cid, &sealed),
            None => sealed,
        };
        self.tx.send(Message::Binary(raw.into())).await.is_ok()
    }

    async fn close(&self, why: &str) {
        let last = match self.cid {
            Some(cid) => Message::Binary(frames::outer(frames::CLOSE, cid, b"").into()),
            None => Message::Close(Some(CloseFrame { code: CloseCode::from(4000), reason: why.into() })),
        };
        let _ = self.tx.send(last).await;
    }
}

/// 이어진 폰 하나.
pub struct Line {
    pub device: String,
    pub via: &'static str,
    out: Out,
    /// 잠근 차례와 보낸 차례가 같아야 풀리므로, 잠그고 줄에 세울 때까지 쥐고 있는다
    lock: tokio::sync::Mutex<Lock>,
    leave: Notify,
    why: Mutex<&'static str>,
}

impl Line {
    async fn send(&self, plain: Vec<u8>) -> bool {
        let mut lock = self.lock.lock().await;
        match lock.seal(&plain) {
            Ok(sealed) => self.out.send(sealed).await,
            Err(_) => false,
        }
    }

    pub async fn say(&self, v: Value) -> bool {
        self.send(frames::json(&v)).await
    }

    pub async fn piece(&self, id: u32, body: &[u8]) -> bool {
        self.send(frames::piece(id, body)).await
    }

    /// 이 PC 쪽에서 끊는다.
    pub fn end(&self, why: &'static str) {
        *self.why.lock() = why;
        self.leave.notify_one();
    }
}

/// 첫 말을 듣고 정한 것.
enum Met {
    In(Box<(noise::Joined, Device)>),
    Refused(Vec<u8>, &'static str),
}

/// 폰의 첫 말을 풀어 들일지 정하고 답을 만든다.
fn meet(app: &A, link: &Arc<Link>, via: &'static str, first: &[u8]) -> Result<Met, noise::Broken> {
    let home = link.home();
    let hello = noise::read(&home.key, first)?;
    let said = serde_json::from_slice::<Value>(&hello.said).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    match link.admit(app, &hello.phone, &said, via) {
        Ok(d) => {
            let say = json!({"v": 1, "ok": true, "device": d.id, "mac": super::home::pc_name(), "ver": crate::app::VERSION, "via": via,
                "lan": link.hints(), "push": d.push.is_some(), "relay": super::relay::address(), "apns_topic": crate::push::direct::topic(), "apns_wake": true});
            Ok(Met::In(Box::new((hello.answer(say.to_string().as_bytes())?, d))))
        }
        Err(why) => Ok(Met::Refused(hello.answer(json!({"v": 1, "ok": false, "why": why}).to_string().as_bytes())?.msg, why)),
    }
}

async fn pushed_out(seat: &Option<Seat>) {
    match seat {
        Some(s) => s.pushed_out().await,
        None => std::future::pending().await,
    }
}

/// 폰 하나가 붙어서 떨어질 때까지. seat 는 누구인지 알 때까지만 쥐고 있는 자리다.
pub async fn run(app: A, link: Arc<Link>, out: Out, via: &'static str, mut inbox: mpsc::Receiver<Vec<u8>>, seat: Option<Seat>) {
    let first = tokio::select! {
        _ = pushed_out(&seat) => return out.close("slow").await,
        first = tokio::time::timeout(Duration::from_secs(HELLO_SECONDS), inbox.recv()) => first,
    };
    let first = match first {
        Ok(Some(first)) => first,
        Ok(None) => return,
        Err(_) => return out.close("slow").await,
    };
    let (a, l) = (app.clone(), link.clone());
    let (joined, device) = match tokio::task::spawn_blocking(move || meet(&a, &l, via, &first)).await {
        Ok(Ok(Met::In(met))) => *met,
        Ok(Ok(Met::Refused(msg, why))) => {
            out.send(msg).await;
            return out.close(why).await;
        }
        Ok(Err(e)) => {
            note!("폰 연결을 받지 않음({via}): {}", e.0);
            return out.close("crypto").await;
        }
        Err(_) => return out.close("error").await,
    };
    drop(seat);
    let line =
        Arc::new(Line { device: device.id, via, out: out.clone(), lock: tokio::sync::Mutex::new(joined.tx), leave: Notify::new(), why: Mutex::new("gone") });
    link.joined(&line); // 폰이 답을 받자마자 끊는 단추를 눌러도 이 줄을 찾을 수 있게 답보다 먼저
    let mut talk = Talk { app: app.clone(), link: link.clone(), line: line.clone(), waiting: HashMap::new(), running: Arc::default() };
    if out.send(joined.msg).await {
        talk.run(joined.rx, inbox).await;
    }
    talk.running.lock().values().for_each(|stop| stop.notify_one());
    let why = *line.why.lock();
    if why == "forgotten" {
        line.say(json!({"t": "bye", "why": why})).await;
    }
    out.close(why).await;
    let _ = tokio::task::spawn_blocking(move || link.left(&app, &line)).await;
}

type Running = Arc<Mutex<HashMap<u32, Arc<Notify>>>>;

struct Talk {
    app: A,
    link: Arc<Link>,
    line: Arc<Line>,
    /// 몸을 아직 다 받지 못한 요청
    waiting: HashMap<u32, Ask>,
    /// 답하고 있는 요청과 그만두라고 알릴 자리
    running: Running,
}

impl Talk {
    async fn run(&mut self, mut rx: Lock, mut inbox: mpsc::Receiver<Vec<u8>>) {
        loop {
            let raw = tokio::select! {
                _ = self.line.leave.notified() => return,
                got = inbox.recv() => match got { Some(raw) => raw, None => return },
            };
            let said = rx.open(&raw).ok().and_then(|plain| frames::read(&plain));
            let on = match said {
                Some(Said::Json(m)) => self.told(m).await,
                Some(Said::Piece(id, body)) => {
                    self.more(id, body);
                    true
                }
                Some(Said::Other) => true,
                None => {
                    note!("폰이 보낸 것이 풀리지 않아 끊음({})", self.line.via);
                    *self.line.why.lock() = "crypto";
                    false
                }
            };
            if !on {
                return;
            }
        }
    }

    /// 폰이 한 말 하나. 끊을 때면 false.
    async fn told(&mut self, m: Map<String, Value>) -> bool {
        match m.get("t").and_then(Value::as_str) {
            Some("req") => self.asked(m),
            Some("cancel") => {
                let id = m.get("id").map(int).unwrap_or(0) as u32;
                self.waiting.remove(&id);
                if let Some(stop) = self.running.lock().remove(&id) {
                    stop.notify_one();
                }
            }
            Some("ping") => self.reply(json!({"t": "pong", "at": now() as i64})),
            Some("push") => self.listen(Push::read(&m), false, m.get("seq").and_then(Value::as_u64)).await,
            Some("push_off") => self.listen(None, true, None).await,
            Some("bye") => {
                *self.line.why.lock() = "bye";
                return false;
            }
            _ => {}
        }
        true
    }

    /// 답이 나갈 줄이 막혀 있어도 폰의 말은 계속 듣는다.
    fn reply(&self, v: Value) {
        let line = self.line.clone();
        tokio::spawn(async move { line.say(v).await });
    }

    /// 알림 받을 자리. 꼴이 틀린 것은 버리고 앞의 것을 그대로 둔다. 켰다 껐다 하면 마지막 말이 남게 차례로 적는다.
    async fn listen(&self, push: Option<Push>, off: bool, seq: Option<u64>) {
        let ok = if off || push.is_some() {
            let (link, id) = (self.link.clone(), self.line.device.clone());
            tokio::task::spawn_blocking(move || link.set_push(&id, push)).await.unwrap_or(false)
        } else {
            false
        };
        self.reply(json!({"t": "push_ok", "ok": ok, "seq": seq}));
    }

    fn asked(&mut self, m: Map<String, Value>) {
        let id = m.get("id").cloned().unwrap_or(Value::Null);
        if self.waiting.len() + self.running.lock().len() >= MAX_ASKS {
            return self.reply(json!({"t": "err", "id": id, "msg": "busy"}));
        }
        let ask = Ask::read(&m);
        if ask.too_big() {
            return self.reply(json!({"t": "err", "id": id, "msg": "too big"}));
        }
        if ask.whole() {
            self.start(ask);
        } else {
            self.waiting.insert(ask.id, ask);
        }
    }

    fn more(&mut self, id: u32, body: Vec<u8>) {
        // 다 받은 뒤 늦게 온 조각은 버린다
        let Some(mut ask) = self.waiting.remove(&id) else { return };
        ask.add(&body);
        if ask.whole() {
            self.start(ask);
        } else {
            self.waiting.insert(id, ask);
        }
    }

    fn start(&self, ask: Ask) {
        let (app, line, running) = (self.app.clone(), self.line.clone(), self.running.clone());
        let (id, stop) = (ask.id, Arc::new(Notify::new()));
        running.lock().insert(id, stop.clone());
        tokio::spawn(async move {
            request::run(app, &line, ask, &stop).await;
            let mut on = running.lock();
            if on.get(&id).is_some_and(|s| Arc::ptr_eq(s, &stop)) {
                on.remove(&id);
            }
        });
    }
}

//! 확장과 이어진 줄 하나.
//!
//! 확장이 먼저 인사하고 plop 이 답한다(link/noise 의 IK, 확장이 폰의 자리). 그 뒤로는 모든 말이 잠긴 채 차례대로만 풀린다.
//! plop {n, do, job, …} → 확장 {n, ok, …}. 확장이 먼저 거는 말은 {hand, …} 하나다(hand).
use super::{folder, hand::Tray, home, paired, welcome, Link, Way};
use crate::http::Socket;
use crate::link::noise::{self, Lock};
use crate::prelude::*;
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use x25519_dalek::StaticSecret;

const HELLO: Duration = Duration::from_secs(10);
/// Chrome 은 30초 동안 말이 없는 확장을 재운다
const BEAT: Duration = Duration::from_secs(20);

/// 스토어의 확장이 알아야 하는 말의 판. 주고받는 말을 바꾸면 worker.js 의 것과 함께 올린다
const TALK: i64 = 1;

pub struct Line {
    to: UnboundedSender<String>,
    waits: Mutex<HashMap<i64, mpsc::Sender<Value>>>,
    count: AtomicI64,
}

impl Line {
    pub fn new(to: UnboundedSender<String>) -> Line {
        Line { to, waits: Mutex::default(), count: AtomicI64::new(0) }
    }

    /// 시키고 답을 기다린다. 안 되면 확장이 적은 까닭, 답이 없으면 "late", 끊겼으면 "away".
    pub fn ask(&self, mut what: Value, wait: Duration) -> Result<Value, String> {
        let n = self.count.fetch_add(1, Ordering::Relaxed) + 1;
        what["n"] = json!(n);
        let (say, hear) = mpsc::channel();
        self.waits.lock().insert(n, say);
        let sent = self.to.send(what.to_string()).is_ok();
        let got = if sent { hear.recv_timeout(wait) } else { Err(mpsc::RecvTimeoutError::Disconnected) };
        self.waits.lock().remove(&n);
        match got {
            Ok(v) if v["ok"] == true => Ok(v),
            Ok(v) => Err(st(&v["no"]).into()),
            Err(mpsc::RecvTimeoutError::Timeout) => Err("late".into()),
            Err(_) => Err("away".into()),
        }
    }

    pub fn tell(&self, what: &Value) {
        let _ = self.to.send(what.to_string());
    }

    /// 줄을 끊는다.
    pub fn end(&self) {
        let _ = self.to.send(String::new());
    }

    pub fn heard(&self, v: Value) {
        if let Some(to) = self.waits.lock().get(&int(&v["n"])) {
            let _ = to.send(v);
        }
    }
}

pub async fn next(ws: &mut Socket) -> Option<Vec<u8>> {
    loop {
        match ws.next().await? {
            Ok(Message::Binary(b)) => return Some(b.to_vec()),
            Ok(Message::Ping(_) | Message::Pong(_)) => {}
            _ => return None,
        }
    }
}

/// 잠긴 말 둘: 보내는 쪽과 받는 쪽.
struct Locks {
    tx: Lock,
    rx: Lock,
}

impl Locks {
    async fn send(&mut self, ws: &mut Socket, said: &str) -> Option<()> {
        let sealed = self.tx.seal(said.as_bytes()).ok()?;
        ws.send(Message::binary(sealed)).await.ok()
    }

    /// 차례가 어긋나거나 고친 말이면 끊는다.
    fn open(&mut self, sealed: &[u8]) -> Option<Value> {
        self.rx.open(sealed).ok().map(|b| parse(&String::from_utf8_lossy(&b)))
    }
}

/// 서로 확인한다. 이어도 되면 잠금과 확장이 처음 한 말.
async fn greet(app: &A, ws: &mut Socket, job: bool, way: Way) -> Option<(Locks, Value)> {
    let link = app.of::<Link>();
    let first = next(ws).await?;
    // 스토어의 확장은 방금 Chrome 의 소개로 받은 plop 의 새 열쇠로 온다. 이어지기 전에는 그 열쇠를 적어 두지 않는다
    let fresh = link.gate.lock().home.filter(|_| way == Way::Store).and_then(|h| noise::read(&StaticSecret::from(h), &first).ok());
    let new = fresh.is_some();
    let hello = fresh.or_else(|| noise::read(&home()?, &first).ok())?;
    let who = hello.phone;
    let known = !new && paired().is_some_and(|(k, from)| from == way && noise::same(&k, &who));
    // 해제한 스토어의 확장이 옛 열쇠로 오면 끊어, 새로 소개받게 한다
    let guest = new || way == Way::Folder;
    if !known && !guest {
        *link.stale.lock() = now();
    }
    // 맡긴 일은 확장인 척 새로 이을 수 없다
    if !known && (job || !guest || !link.gate.lock().waiting()) {
        return None;
    }
    let said = parse(&String::from_utf8_lossy(&hello.said));
    let joined = hello.answer(b"").ok()?;
    ws.send(Message::binary(joined.msg)).await.ok()?;
    let mut locks = Locks { tx: joined.tx, rx: joined.rx };
    // 남의 인사를 받아 적어 되풀이한 것은 여기서 잠긴 말을 하지 못한다
    let ready = locks.open(&next(ws).await?)?["ready"] == true;
    (ready && (known || welcome(&link, &who, way))).then_some((locks, said))
}

pub async fn talk(app: A, mut ws: Socket, job: bool, way: Way) {
    let fine = way == Way::Store || folder::whole();
    let greeted = if fine { timeout(HELLO, greet(&app, &mut ws, job, way)).await.ok().flatten() } else { None };
    let Some((mut locks, said)) = greeted else {
        let _ = ws.close(None).await;
        return;
    };
    let link = app.of::<Link>();
    let current = match way {
        Way::Folder => said["mark"] == folder::mark().as_str(),
        Way::Store => int(&said["talk"]) >= TALK,
    };
    if !current {
        // 옛 판이다. 폴더의 확장은 다시 이어 오기 전에 제 폴더가 새것인지 스스로 보고, 스토어의 것은 Chrome 이 바꾼다
        let _ = ws.close(None).await;
        return;
    }
    let (to, mut out) = unbounded_channel::<String>();
    let line = Arc::new(Line::new(to));
    *link.line.lock() = Some(line.clone());
    app.store.set(super::SEEN, now());
    app.bus.dirty();
    let mut beat = tokio::time::interval(BEAT);
    let mut quiet = 0;
    let mut tray = Tray::new(job);
    loop {
        let fine = tokio::select! {
            Some(said) = out.recv() => !said.is_empty() && locks.send(&mut ws, &said).await.is_some(),
            got = next(&mut ws) => match got.and_then(|b| locks.open(&b)) {
                Some(v) => {
                    quiet = 0;
                    match v["hand"].as_i64() {
                        Some(n) => tray.put(&app, &line, n, &v),
                        None => line.heard(v),
                    }
                    true
                }
                None => false,
            },
            _ = beat.tick() => {
                // 끊은 줄(설정에서 끔)이거나, 컴퓨터가 잠들어 사라진 상대
                let mine = link.line.lock().as_ref().is_some_and(|l| Arc::ptr_eq(l, &line));
                quiet += 1;
                mine && quiet <= 3 && locks.send(&mut ws, r#"{"ping":true}"#).await.is_some()
            }
        };
        if !fine {
            break;
        }
    }
    {
        let mut now = link.line.lock();
        if now.as_ref().is_some_and(|l| Arc::ptr_eq(l, &line)) {
            *now = None;
        }
    }
    line.waits.lock().clear();
    app.bus.dirty();
    let _ = ws.close(None).await;
}

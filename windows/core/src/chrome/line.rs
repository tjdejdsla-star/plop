//! 확장과 이어진 줄 하나.
//!
//! 확장 {how: link|pair, nonce, version} → plop {nonce, proof} → 확장 {proof} → plop {ok, key?}
//! 그 뒤로는 plop {n, do, job, …} → 확장 {n, ok, …}. 서로 보이는 증명은 열쇠로 만든 HMAC 이라 열쇠 자체는 처음 이을 때 말고는 오가지 않는다.
use super::{folder, new_key, renew, Link, KEY};
use crate::http::Socket;
use crate::os;
use crate::prelude::*;
use futures_util::{SinkExt, StreamExt};
use hmac::{Hmac, KeyInit, Mac};
use parking_lot::Mutex;
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

const HELLO: Duration = Duration::from_secs(10);
/// Chrome 은 30초 동안 말이 없는 확장을 재운다
const BEAT: Duration = Duration::from_secs(20);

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

    pub fn heard(&self, v: Value) {
        if let Some(to) = self.waits.lock().get(&int(&v["n"])) {
            let _ = to.send(v);
        }
    }
}

pub fn proof(key: &str, who: &str, how: &str, theirs: &str, ours: &str) -> String {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key.as_bytes()).expect("HMAC 열쇠 길이는 자유롭다");
    m.update([who, how, theirs, ours].join("|").as_bytes());
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

async fn next(ws: &mut Socket) -> Option<Value> {
    loop {
        match ws.next().await? {
            Ok(Message::Text(t)) => return Some(parse(&t)),
            Ok(Message::Ping(_) | Message::Pong(_)) => {}
            _ => return None,
        }
    }
}

/// 서로 확인한다. 이어도 되면 확장의 판 번호.
async fn greet(app: &A, ws: &mut Socket, job: bool) -> Option<String> {
    let link = app.of::<Link>();
    let hi = next(ws).await?;
    let pair = hi["how"] == "pair";
    let key = if pair {
        // 한 번 물어본 글은 맞든 틀리든 버린다: 받아 간 증명으로 글을 맞혀 볼 틈을 남기지 않는다
        link.code.lock().take().filter(|c| !job && c.1 > now())?.0.split_once('-')?.1.to_string()
    } else {
        String::from_utf8(os::secret_get(KEY)?).ok()?
    };
    let (how, theirs, ours) = (if pair { "pair" } else { "link" }, st(&hi["nonce"]), token(32));
    if theirs.len() < 16 {
        return None;
    }
    let say = json!({"nonce": ours, "proof": proof(&key, "plop", how, theirs, &ours)});
    ws.send(Message::text(say.to_string())).await.ok()?;
    let back = next(ws).await?;
    if !same(st(&back["proof"]), &proof(&key, "chrome", how, theirs, &ours)) {
        return None;
    }
    let done = if pair { json!({"ok": true, "key": new_key(&link).ok()?}) } else { json!({"ok": true}) };
    ws.send(Message::text(done.to_string())).await.ok()?;
    (!pair).then(|| st(&hi["version"]).to_string())
}

pub async fn talk(app: A, mut ws: Socket, job: bool) {
    let Ok(Some(version)) = timeout(HELLO, greet(&app, &mut ws, job)).await else {
        let _ = ws.close(None).await;
        return;
    };
    let link = app.of::<Link>();
    if (version != folder::version() || !folder::whole()) && renew(&link) {
        let _ = ws.send(Message::text(json!({"reload": true}).to_string())).await;
        return;
    }
    let (to, mut out) = unbounded_channel::<String>();
    let line = Arc::new(Line::new(to));
    *link.line.lock() = Some(line.clone());
    app.store.set(super::SEEN, now());
    app.bus.dirty();
    let mut beat = tokio::time::interval(BEAT);
    let mut quiet = 0;
    loop {
        tokio::select! {
            Some(said) = out.recv() => {
                if ws.send(Message::text(said)).await.is_err() {
                    break;
                }
            }
            got = next(&mut ws) => match got {
                Some(v) => {
                    quiet = 0;
                    line.heard(v);
                }
                None => break,
            },
            _ = beat.tick() => {
                // 끊은 줄(설정에서 끔)이거나, 컴퓨터가 잠들어 사라진 상대
                let mine = link.line.lock().as_ref().is_some_and(|l| Arc::ptr_eq(l, &line));
                quiet += 1;
                if !mine || quiet > 3 || ws.send(Message::text(r#"{"ping":true}"#)).await.is_err() {
                    break;
                }
            }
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

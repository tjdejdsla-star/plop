//! 다른 컴퓨터와 이은 길 하나에 여러 요청을 함께 싣는다(link/web/src/client.js 의 Link 와 같은 일).
//! 답은 오는 대로 흘려 준다. 끝나지 않는 소식(/events)도 큰 파일도 서로 기다리지 않는다.
use super::far::{self, Line, Miss, Place};
use super::frames::{self, Said, CHUNK};
use super::noise::{Lock, Raw};
use super::wire::{Clock, DEAD, PING, QUEUE, TICK};
use crate::prelude::*;
use axum::body::Bytes;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Semaphore};
use tokio::time::{timeout, Instant};
use tokio_tungstenite::tungstenite::Message;

/// 받는 쪽이 멈춰 있는 동안 쌓아 두는 크기. 넘으면 그 요청만 그만둔다: 하나를 기다리느라 길 전체가 서지 않게
const HEAP: usize = 32 << 20;
/// 보낸 틀이 이 안에 나가지 않으면 끊긴 것이다
const SEND_LIMIT: Duration = Duration::from_secs(30);

/// 짧은 물음(json)의 답을 기다리는 때와 받는 크기
const ANSWER_LIMIT: Duration = Duration::from_secs(30);
const MOST: usize = 8 << 20;

enum Bit {
    Head(u16, Map<String, Value>),
    Body(Bytes),
    End,
}

/// 답을 기다리는 요청 하나.
#[derive(Clone)]
struct Waiter {
    to: mpsc::UnboundedSender<Bit>,
    heap: Arc<AtomicUsize>,
}

type Waiting = Mutex<HashMap<u32, Waiter>>;

pub struct Pipe {
    pub(crate) destination: [u8; 32],
    out: mpsc::Sender<Vec<u8>>,
    waiting: Arc<Waiting>,
    last: AtomicU32,
    /// 닫히면 길이 끊긴 것이다
    open: Arc<Semaphore>,
    pub via: &'static str,
    /// 같은 Wi-Fi 로 닿았으면 그 주소
    pub near: Option<String>,
    /// 받는 쪽이 악수에서 한 말: 이름, 판, 지금의 주소들
    pub hello: Value,
}

/// 답. 머리글이 온 때에 돌아오고, 몸은 next 로 이어 받는다.
pub struct Answer {
    pub code: u16,
    pub headers: Map<String, Value>,
    pub body: Body,
}

/// 답의 몸. 다 받기 전에 놓으면 저쪽에 그만두라고 한다.
pub struct Body {
    pipe: Arc<Pipe>,
    id: u32,
    from: mpsc::UnboundedReceiver<Bit>,
    heap: Arc<AtomicUsize>,
    done: bool,
}

impl Pipe {
    /// 붙는다. word 는 처음 짝지을 때만(QR 의 t). 이것을 쥔 데가 없어지면 길도 닫힌다.
    pub async fn open(me: Raw, to: &Place, word: Option<&str>) -> Result<Arc<Pipe>, Miss> {
        let far = far::call(me, to, word).await?;
        let (sink, stream) = far.ws.split();
        let (out, queue) = mpsc::channel(QUEUE);
        let (waiting, open) = (Arc::<Waiting>::default(), Arc::new(Semaphore::new(0)));
        let pipe = Pipe {
            destination: to.key,
            out,
            waiting: waiting.clone(),
            last: AtomicU32::new(0),
            open: open.clone(),
            via: far.via,
            near: far.near,
            hello: far.hello,
        };
        tokio::spawn(async move {
            tokio::select! {
                _ = write(sink, far.tx, queue) => {}
                _ = read(stream, far.rx, &waiting) => {}
            }
            open.close();
            waiting.lock().clear(); // 기다리던 쪽은 줄이 닫힌 것으로 안다
        });
        Ok(Arc::new(pipe))
    }

    pub fn alive(&self) -> bool {
        !self.open.is_closed()
    }

    /// 끊길 때까지 기다린다.
    pub async fn gone(&self) {
        let _ = self.open.acquire().await;
    }

    /// 지금 답을 받고 있는 요청의 수.
    pub fn busy(&self) -> usize {
        self.waiting.lock().len()
    }

    async fn say(&self, plain: Vec<u8>) -> Result<(), Miss> {
        self.out.send(plain).await.map_err(|_| Miss::Away)
    }

    pub async fn ask(self: &Arc<Self>, method: &str, path: &str, headers: Map<String, Value>, raw: Bytes) -> Result<Answer, Miss> {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let (to, from) = mpsc::unbounded_channel();
        let heap = Arc::<AtomicUsize>::default();
        self.waiting.lock().insert(id, Waiter { to, heap: heap.clone() });
        let mut body = Body { pipe: self.clone(), id, from, heap, done: false };
        if !self.alive() {
            return Err(Miss::Away); // 끊기며 비운 뒤에 줄을 섰으면 아무도 깨워 주지 않는다
        }
        self.say(frames::json(&json!({"t": "req", "id": id, "m": method, "p": path, "h": headers, "len": raw.len()}))).await?;
        for part in raw.chunks(CHUNK) {
            self.say(frames::piece(id, part)).await?;
        }
        match body.from.recv().await {
            Some(Bit::Head(code, headers)) => Ok(Answer { code, headers, body }),
            _ => Err(Miss::Away),
        }
    }

    /// 짧은 물음 하나 → (번호, JSON 답).
    pub async fn json(self: &Arc<Self>, method: &str, path: &str, body: Option<&Value>) -> Result<(u16, Value), Miss> {
        let raw = body.map(|b| Bytes::from(b.to_string())).unwrap_or_default();
        let headers = Map::from_iter([("content-type".to_string(), json!("application/json"))]);
        let whole = async {
            let mut a = self.ask(method, path, headers, raw).await?;
            let mut got = vec![];
            while let Some(b) = a.body.next().await {
                got.extend(b?);
                if got.len() > MOST {
                    return Err(Miss::Away);
                }
            }
            Ok((a.code, serde_json::from_slice(&got).unwrap_or_default()))
        };
        timeout(ANSWER_LIMIT, whole).await.unwrap_or(Err(Miss::Away))
    }
}

impl Body {
    /// 다음 조각. 다 왔으면 None.
    pub async fn next(&mut self) -> Option<Result<Bytes, Miss>> {
        if self.done {
            return None;
        }
        match self.from.recv().await {
            Some(Bit::Body(b)) => {
                self.heap.fetch_sub(b.len(), Ordering::Relaxed);
                Some(Ok(b))
            }
            Some(Bit::End) => {
                self.done = true;
                None
            }
            Some(Bit::Head(..)) | None => {
                self.done = true;
                Some(Err(Miss::Away))
            }
        }
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        if self.pipe.waiting.lock().remove(&self.id).is_none() {
            return; // 다 받았거나 끊겼다
        }
        let (out, stop) = (self.pipe.out.clone(), frames::json(&json!({"t": "cancel", "id": self.id})));
        if let Err(mpsc::error::TrySendError::Full(stop)) = out.try_send(stop) {
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                rt.spawn(async move { out.send(stop).await });
            }
        }
    }
}

/// 나갈 것을 차례로 잠가 보낸다. 조용할 때도 말을 걸어 중계가 줄을 끊지 않게 하고, 자고 일어났으면 끊긴 줄로 본다.
async fn write(mut sink: SplitSink<Line, Message>, mut lock: Lock, mut queue: mpsc::Receiver<Vec<u8>>) {
    let (mut clock, mut said) = (Clock::new(), Instant::now());
    loop {
        let plain = match timeout(TICK, queue.recv()).await {
            Ok(Some(plain)) => plain,
            Ok(None) => break,
            Err(_) if clock.slept() => return,
            Err(_) if said.elapsed() < PING => continue,
            Err(_) => frames::json(&json!({"t": "ping"})),
        };
        clock.slept(); // 바쁘게 보내는 동안은 시계를 보지 못했다. 그 사이를 잔 것으로 세지 않는다
        said = Instant::now();
        let Ok(sealed) = lock.seal(&plain) else { return };
        if !matches!(timeout(SEND_LIMIT, sink.send(Message::Binary(sealed.into()))).await, Ok(Ok(()))) {
            return;
        }
    }
    let _ = timeout(Duration::from_secs(1), sink.close()).await;
}

async fn read(mut stream: SplitStream<Line>, mut lock: Lock, waiting: &Waiting) {
    while let Ok(Some(Ok(m))) = timeout(DEAD, stream.next()).await {
        let raw = match m {
            Message::Binary(raw) => raw,
            Message::Close(_) => return,
            _ => continue,
        };
        match lock.open(&raw).ok().and_then(|plain| frames::read(&plain)) {
            Some(Said::Piece(id, b)) => piece(waiting, id, b.into()),
            Some(Said::Json(m)) if m.get("t").is_some_and(|t| t == "bye") => return,
            Some(Said::Json(m)) => told(waiting, &m),
            Some(Said::Other) => {}
            None => return,
        }
    }
}

fn piece(waiting: &Waiting, id: u32, b: Bytes) {
    let mut all = waiting.lock();
    let Some(w) = all.get(&id) else { return };
    if w.heap.fetch_add(b.len(), Ordering::Relaxed) + b.len() > HEAP {
        all.remove(&id);
        return;
    }
    let _ = w.to.send(Bit::Body(b));
}

fn told(waiting: &Waiting, m: &Map<String, Value>) {
    let id = m.get("id").map(int).unwrap_or(0) as u32;
    let mut all = waiting.lock();
    match m.get("t").map(st) {
        Some("head") => {
            if let Some(w) = all.get(&id) {
                let headers = m.get("h").and_then(Value::as_object).cloned().unwrap_or_default();
                let _ = w.to.send(Bit::Head(m.get("s").map(int).and_then(|s| u16::try_from(s).ok()).unwrap_or(502), headers));
            }
        }
        Some("end") => {
            if let Some(w) = all.remove(&id) {
                let _ = w.to.send(Bit::End);
            }
        }
        Some("err") => {
            all.remove(&id);
        }
        _ => {}
    }
}

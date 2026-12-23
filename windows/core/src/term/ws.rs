//! 화면과 바로 주고받는 길(웹소켓). 나온 글은 오는 대로 보내고, 친 글쇠와 바뀐 크기를 받는다.
//!   보내는 것  {type:"data", data, next}   {type:"exit", exit}
//!   받는 것    {type:"input", data}  {type:"resize", cols, rows}  {type:"close"}  또는 친 글 그대로
use super::routes::size;
use super::tty::Term;
use crate::http::Socket;
use crate::util::*;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::task::spawn_blocking;
use tokio::time::{sleep_until, timeout, Instant};
use tokio_tungstenite::tungstenite::Message;

/// 이만큼은 모아서 보낸다. 화면이 한 번 그리는 시간이라 더 자주 보내도 보이지 않는다.
const FRAME: Duration = Duration::from_millis(16);
/// 조용할 때 이어져 있는지 보는 사이.
const QUIET: Duration = Duration::from_secs(20);

pub async fn talk(t: Arc<Term>, socket: Socket, since: i64) {
    let (mut to, mut from) = socket.split();
    tokio::select! {
        _ = hear(&t, &mut from) => {}
        _ = say(&t, &mut to, since) => {}
    }
    let _ = to.close().await;
}

/// 화면이 보낸 것을 차례대로 옮긴다. 껍데기가 읽지 않으면 쓰기가 멈추므로 따로 마련한 스레드에서 쓴다.
async fn hear(t: &Arc<Term>, from: &mut SplitStream<Socket>) {
    while let Some(Ok(m)) = from.next().await {
        let text = match m {
            Message::Text(s) => s.to_string(),
            Message::Binary(b) => String::from_utf8_lossy(&b).into_owned(),
            Message::Close(_) => return,
            _ => continue,
        };
        let v = if text.starts_with('{') { parse(&text) } else { Value::Null };
        let t = t.clone();
        let done = match st(&v["type"]) {
            "close" => return,
            "input" => spawn_blocking(move || drop(t.write(st(&v["data"])))),
            "resize" => spawn_blocking(move || {
                if let Ok((cols, rows)) = size(&v) {
                    t.resize(cols, rows);
                }
            }),
            _ if v.is_null() => spawn_blocking(move || drop(t.write(&text))),
            _ => continue,
        };
        let _ = done.await;
    }
}

async fn say(t: &Arc<Term>, to: &mut SplitSink<Socket, Message>, since: i64) {
    let mut at = since;
    let mut next_frame = Instant::now();
    loop {
        let news = t.news.notified();
        tokio::pin!(news);
        news.as_mut().enable(); // 읽는 사이에 온 것을 놓치지 않게 먼저 귀를 열어 둔다
        let from = t.clone();
        let Ok(v) = spawn_blocking(move || from.read(at)).await else { return };
        let message = match (st(&v["data"]), v["alive"] == true) {
            ("", true) => match timeout(QUIET, news).await {
                Ok(()) => {
                    sleep_until(next_frame).await;
                    continue;
                }
                Err(_) => Message::Ping(Default::default()),
            },
            ("", false) => {
                let _ = to.send(Message::text(json!({"type": "exit", "exit": v["exit"]}).to_string())).await;
                return;
            }
            (data, _) => {
                at = int(&v["next"]);
                Message::text(json!({"type": "data", "data": data, "next": at}).to_string())
            }
        };
        if to.send(message).await.is_err() {
            return;
        }
        next_frame = Instant::now() + FRAME;
    }
}

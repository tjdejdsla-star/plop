//! 웹소켓 한 줄을 다루는 작은 것들. 중계와 같은 Wi-Fi 가 함께 쓴다.
use futures_util::{Sink, SinkExt};
use std::time::{Duration, SystemTime};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

/// 이만큼 조용하면 살아 있는지 묻는다.
pub const PING: Duration = Duration::from_secs(25);
/// 묻고도 이만큼 답이 없으면 끊긴 것이다.
pub const DEAD: Duration = Duration::from_secs(70);
/// 잠들었다 깬 것을 알아차리려고 시계를 보는 사이.
pub const TICK: Duration = Duration::from_secs(5);
/// 나갈 줄에 세워 두는 틀의 수. 큰 파일을 보내도 메모리에는 이만큼만 쌓인다(하나가 60KB).
pub const QUEUE: usize = 16;
const SEND_LIMIT: Duration = Duration::from_secs(60);

/// 틀 하나는 70KB 를 넘지 않는다. 모르는 곳에서 붙은 줄이 메모리를 채우지 못하게 넉넉히만 받는다.
pub fn config() -> WebSocketConfig {
    WebSocketConfig::default().read_buffer_size(16 << 10).write_buffer_size(0).max_message_size(Some(1 << 20)).max_frame_size(Some(1 << 20))
}

/// 줄에 선 것을 차례대로 내보낸다. 닫는 말을 보냈거나, 줄이 비고 닫혔거나, 나가지 않으면 끝난다.
pub async fn write(mut sink: impl Sink<Message> + Unpin, mut queue: mpsc::Receiver<Message>) {
    while let Some(m) = queue.recv().await {
        let last = matches!(m, Message::Close(_));
        if !matches!(tokio::time::timeout(SEND_LIMIT, sink.send(m)).await, Ok(Ok(()))) || last {
            return;
        }
    }
}

/// PC 가 잠들었다 깼는지 벽시계로 안다. 자는 동안 줄은 끊겨도 알려 주지 않는다.
pub struct Clock(SystemTime);

impl Clock {
    pub fn new() -> Clock {
        Clock(SystemTime::now())
    }

    pub fn slept(&mut self) -> bool {
        let was = std::mem::replace(&mut self.0, SystemTime::now());
        self.0.duration_since(was).is_ok_and(|d| d > TICK * 4)
    }
}

/// 잠깐 쉰다. 그사이 바뀐 것이 있거나 PC 가 자고 일어났으면 바로 깨고 true.
pub async fn nap(turn: &mut watch::Receiver<u64>, secs: u64) -> bool {
    let until = tokio::time::Instant::now() + Duration::from_secs(secs);
    let mut clock = Clock::new();
    while let Some(left) = until.checked_duration_since(tokio::time::Instant::now()).filter(|d| !d.is_zero()) {
        tokio::select! {
            _ = turn.changed() => return true,
            _ = tokio::time::sleep(left.min(TICK)) => if clock.slept() { return true },
        }
    }
    false
}

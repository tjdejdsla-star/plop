//! 열린 화면(/events)마다 하나씩 두는 보낼 것의 줄.
//!
//! - 전체 상태는 줄에 가장 새것 하나만 둔다. 느린 화면에 지난 상태가 쌓여 뒤처지지 않는다.
//! - 지난번에 보낸 것과 같으면 보내지 않는다.
//! - 조각을 고른 화면(/events?part=1)에는 달라진 칸만 part 로 보낸다: {"set": {칸: 값}, "gone": [없어진 칸]}
use parking_lot::{Mutex, RwLock};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// 한 번 만든 전체 상태. 칸마다 글로 바꿔 두고 열린 화면들이 함께 쓴다.
pub struct State {
    turn: u64,
    parts: Vec<(String, String)>,
}

impl State {
    pub fn new(turn: u64, obj: Map<String, Value>) -> Arc<State> {
        Arc::new(State { turn, parts: obj.into_iter().map(|(k, v)| (k, v.to_string())).collect() })
    }

    pub fn full(&self) -> String {
        join(self.parts.iter())
    }

    fn part(&self, k: &str) -> Option<&String> {
        self.parts.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }

    /// 앞서 보낸 것 뒤로 달라진 칸만. 같으면 None.
    fn since(&self, old: &State) -> Option<String> {
        let set: Vec<_> = self.parts.iter().filter(|(k, v)| old.part(k) != Some(v)).collect();
        let gone: Vec<&String> = old.parts.iter().map(|(k, _)| k).filter(|k| self.part(k).is_none()).collect();
        if set.is_empty() && gone.is_empty() {
            return None;
        }
        Some(format!("{{\"set\":{},\"gone\":{}}}", join(set.into_iter()), serde_json::to_string(&gone).unwrap()))
    }
}

fn join<'a>(parts: impl Iterator<Item = &'a (String, String)>) -> String {
    let mut s = String::from("{");
    for (i, (k, v)) in parts.enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&serde_json::to_string(k).unwrap());
        s.push(':');
        s.push_str(v);
    }
    s.push('}');
    s
}

enum Item {
    State(Arc<State>),
    Event(String, Arc<str>),
}

/// 화면 하나의 줄.
pub struct Feed {
    part: bool,
    items: Mutex<VecDeque<Item>>,
    sent: Mutex<Option<Arc<State>>>,
    ring: Notify,
}

const MANY: usize = 200;
const ROUTE: &str = "route";
/// 다시 알리는 것은 이만큼까지
const FEW: usize = 20;
const LATELY: Duration = Duration::from_secs(60);

impl Feed {
    fn put(&self, item: Item) {
        {
            let mut q = self.items.lock();
            match &item {
                Item::State(_) => q.retain(|x| !matches!(x, Item::State(_))),
                Item::Event(..) if q.len() >= MANY => return,
                _ => {}
            }
            q.push_back(item);
        }
        self.ring.notify_one();
    }

    /// 다음에 보낼 (이름, 글). 보낼 것이 생길 때까지 기다린다.
    pub async fn next(&self) -> (String, String) {
        loop {
            let item = self.items.lock().pop_front();
            match item {
                Some(Item::Event(name, data)) => return (name, data.to_string()),
                Some(Item::State(s)) => {
                    if let Some(out) = self.state(s) {
                        return out;
                    }
                }
                None => self.ring.notified().await,
            }
        }
    }

    /// 전체 상태를 이 화면에 보낼 모양으로. 보낼 것이 없으면 None.
    pub fn state(&self, new: Arc<State>) -> Option<(String, String)> {
        let mut sent = self.sent.lock();
        let out = match sent.as_ref() {
            None => ("state".into(), new.full()),
            Some(old) if new.turn < old.turn => return None,
            Some(old) => {
                let part = new.since(old)?;
                if self.part {
                    ("part".into(), part)
                } else {
                    ("state".into(), new.full())
                }
            }
        };
        *sent = Some(new);
        Some(out)
    }
}

/// 열린 화면 모두에 나눠 주는 곳.
#[derive(Default)]
pub struct Bus {
    feeds: RwLock<Vec<Arc<Feed>>>,
    /// 방금 알린 말의 갈 곳(route). 저장하지 않는 소식이라 끊겨 있던 화면은 이것으로 받는다
    routed: Mutex<VecDeque<(Instant, Arc<str>)>>,
    /// 상태가 바뀌었다(broadcaster 가 기다린다)
    pub dirt: Notify,
}

impl Bus {
    /// 화면이 열렸다. 돌려준 것을 놓으면(Drop) 줄도 없어진다.
    pub fn join(self: &Arc<Self>, part: bool) -> Seat {
        let feed = Arc::new(Feed { part, items: Mutex::default(), sent: Mutex::default(), ring: Notify::new() });
        self.feeds.write().push(feed.clone());
        Seat { bus: self.clone(), feed }
    }

    pub fn watching(&self) -> usize {
        self.feeds.read().len()
    }

    pub fn dirty(&self) {
        self.dirt.notify_one();
    }

    pub fn push(&self, event: &str, data: String) {
        let data: Arc<str> = data.into();
        if event == ROUTE {
            let mut near = self.routed.lock();
            near.push_back((Instant::now(), data.clone()));
            if near.len() > FEW {
                near.pop_front();
            }
        }
        for f in self.feeds.read().iter() {
            f.put(Item::Event(event.into(), data.clone()));
        }
    }

    /// 막 이어진 화면에 조금 전의 갈 곳을 다시 알린다. 폰은 다른 앱을 보는 동안 끊긴다. 이미 받은 화면은 넘긴다.
    pub fn recall(&self, seat: &Seat) {
        for (_, data) in self.routed.lock().iter().filter(|(at, _)| at.elapsed() < LATELY) {
            seat.feed.put(Item::Event(ROUTE.into(), data.clone()));
        }
    }

    pub fn state(&self, s: Arc<State>) {
        for f in self.feeds.read().iter() {
            f.put(Item::State(s.clone()));
        }
    }
}

pub struct Seat {
    bus: Arc<Bus>,
    pub feed: Arc<Feed>,
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.bus.feeds.write().retain(|f| !Arc::ptr_eq(f, &self.feed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state(turn: u64, v: Value) -> Arc<State> {
        State::new(turn, v.as_object().unwrap().clone())
    }

    #[tokio::test]
    async fn only_what_changed_is_sent() {
        let bus = Arc::new(Bus::default());
        let seat = bus.join(true);
        bus.state(state(1, json!({"a": 1, "b": 2})));
        assert_eq!(seat.feed.next().await, ("state".into(), r#"{"a":1,"b":2}"#.into()));
        bus.state(state(2, json!({"a": 1, "b": 2})));
        bus.state(state(3, json!({"a": 1, "c": 3})));
        bus.push("talk", "{}".into());
        assert_eq!(seat.feed.next().await, ("part".into(), r#"{"set":{"c":3},"gone":["b"]}"#.into()));
        assert_eq!(seat.feed.next().await.0, "talk");
        drop(seat);
        assert_eq!(bus.watching(), 0);
    }

    #[tokio::test]
    async fn a_screen_that_comes_back_hears_where_its_words_went() {
        let bus = Arc::new(Bus::default());
        (0..30).for_each(|i| bus.push("route", i.to_string()));
        bus.push("doing", "{}".into());
        let seat = bus.join(false);
        bus.state(state(1, json!({"a": 1})));
        bus.recall(&seat);
        assert_eq!(seat.feed.next().await.0, "state", "상태가 먼저 온다");
        for i in 10..30 {
            assert_eq!(seat.feed.next().await, ("route".into(), i.to_string()));
        }
        assert!(seat.feed.items.lock().is_empty());
    }
}

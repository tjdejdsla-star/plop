//! 줄에 선 일이 왜 아직 시작하지 않는지. 줄을 한 바퀴 돌 때마다 고쳐 적고(queue), 일과 스레드의 화면이 함께 읽는다.
use crate::store::Store;
use serde_json::{Map, Value};
use std::collections::HashMap;

const KEY: &str = "queue_waits";
pub const SAME_THREAD: &str = "같은 스레드 앞 일이 끝나면 시작";

/// 까닭을 통째로 바꾼다. 달라졌으면 true.
pub fn put(s: &Store, new: HashMap<i64, String>) -> bool {
    let new: Map<String, Value> = new.into_iter().map(|(id, why)| (id.to_string(), why.into())).collect();
    let changed = s.get(KEY).as_object().cloned().unwrap_or_default() != new;
    if changed {
        s.set(KEY, new);
    }
    changed
}

/// {일: 까닭}
pub fn all(s: &Store) -> Value {
    s.get(KEY)
}

pub fn of(s: &Store, jid: i64) -> Option<String> {
    all(s)[jid.to_string()].as_str().map(String::from)
}

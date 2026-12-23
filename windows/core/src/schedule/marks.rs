//! 어느 일이 예약에서 왔나(server/schedule.py _mark_jobs). 카드 머리의 "3번 예약 · 매일 오전 7시"에 쓴다.
use super::row;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::BTreeMap;

const KEY: &str = "sched:jobs";
const KEEP: usize = 500;

/// 일 번호 → 예약 번호. 카드를 그릴 때마다 저장소를 읽지 않게 들고 있는다.
#[derive(Default)]
struct Jobs(Mutex<Option<BTreeMap<i64, i64>>>);

fn with<T>(app: &A, f: impl FnOnce(&mut BTreeMap<i64, i64>) -> T) -> T {
    let jobs = app.of::<Jobs>();
    let mut map = jobs.0.lock();
    let read = || app.store.get(KEY).as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_i64()?))).collect();
    f(map.get_or_insert_with(read))
}

pub fn put(app: &A, jobs: &[i64], id: i64) {
    if jobs.is_empty() {
        return;
    }
    let all = with(app, |m| {
        m.extend(jobs.iter().map(|j| (*j, id)));
        while m.len() > KEEP {
            m.pop_first();
        }
        m.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<Map<_, _>>()
    });
    app.store.set(KEY, Value::Object(all));
}

/// 이 일을 시킨 예약의 번호.
pub fn of_job(app: &A, job: i64) -> Option<i64> {
    with(app, |m| m.get(&job).copied())
}

/// 최근에 예약이 시킨 일들과 그 예약.
pub fn recent(app: &A, n: usize) -> Vec<(i64, i64)> {
    with(app, |m| m.iter().rev().take(n).map(|(j, id)| (*j, *id)).collect())
}

/// 일 카드에 어느 예약인지 적는다.
pub fn dress(app: &A, cards: &mut Value) {
    for card in cards.as_array_mut().into_iter().flatten() {
        let id = [&card["id"], &card["parent"]].iter().filter_map(|v| v.as_i64()).find_map(|j| of_job(app, j));
        if let Some(b) = id.and_then(|id| row::one(&app.store, id)) {
            card["sched"] = json!({"id": b.id, "say": format!("{}번 예약 · {}", b.id, b.say(now()))});
        }
    }
}

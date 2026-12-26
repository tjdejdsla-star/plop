//! 붙인 컴퓨터로 가는 길. 보고 오기, 맡기기, 화면 열기가 컴퓨터마다 하나를 함께 쓰고, 쥔 데가 없어지면 닫힌다.
use super::book;
use crate::link::far::Miss;
use crate::link::pipe::Pipe;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// 방금 닿지 않았으면 이만큼은 다시 걸지 않는다. 화면은 한꺼번에 여럿을 부르는데, 저마다 기다리게 하지 않는다
const REST: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Road {
    pipe: Weak<Pipe>,
    missed: Option<(Instant, Miss)>,
}

type Lane = Arc<tokio::sync::Mutex<Road>>;

#[derive(Default)]
struct Roads(Mutex<HashMap<String, Lane>>);

/// 그 컴퓨터와 이은 길. 이어져 있으면 그것을, 아니면 새로 붙는다. 여럿이 함께 불러도 거는 것은 하나다.
pub async fn to(app: &A, name: &str) -> Result<Arc<Pipe>, Miss> {
    let lane = app.of::<Roads>().0.lock().entry(name.into()).or_default().clone();
    let mut road = lane.lock().await;
    if let Some(pipe) = road.pipe.upgrade().filter(|p| p.alive()) {
        return Ok(pipe);
    }
    if let Some((_, why)) = road.missed.as_ref().filter(|(at, _)| at.elapsed() < REST) {
        return Err(why.clone());
    }
    let s = &app.store;
    let (Some(place), Ok(mine)) = (book::all(s).get(name).and_then(book::place), book::mine(s)) else { return Err(Miss::Keyless) };
    match Pipe::open(mine, &place, None).await {
        Ok(pipe) => {
            if let Some(new) = book::now_at(&pipe, &place) {
                book::moved(s, name, &new);
            }
            *road = Road { pipe: Arc::downgrade(&pipe), missed: None };
            Ok(pipe)
        }
        Err(why) => {
            road.missed = Some((Instant::now(), why.clone()));
            Err(why)
        }
    }
}

/// 떼었거나 새로 붙인 컴퓨터. 앞의 길과 앞에서 닿지 않은 까닭을 잊는다.
pub fn forget(app: &A, name: &str) {
    app.of::<Roads>().0.lock().remove(name);
}

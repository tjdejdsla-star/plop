//! 지금 도는 일의 책상: 멈추는 손잡이, 마지막 소식, 기다리는 까닭, 줄을 깨우는 종(server/worker.py 의 active·wait_reasons·wake).
//! 켜져 있는 동안만 쓰는 것만 둔다. 다시 켜도 남아야 하는 것은 저장소의 kv 에 적는다(rest.rs).
use super::ram;
use crate::app::A;
use crate::engines::Stop;
use crate::util::*;
use parking_lot::{Condvar, Mutex};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// 도는 일을 밖에서 멈춘 까닭. 끝난 자리에서 이 일을 어떻게 할지 정한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    /// 그만둔다
    Cancel,
    /// 뒤에 온 말이 이 일을 바꿨다. 바뀐 요청으로 다시 줄에 세운다
    Amend,
    /// 맡을 AI·모델·노력을 바꿨다. 바꾼 것으로 이어서 한다
    Switch,
    /// plop 을 끄는 중이다. 저장소는 그대로 두어 다시 켤 때 잇는다
    Closing,
}

/// 도는 일 하나의 자리.
#[derive(Clone, Default)]
pub struct Seat {
    pub stop: Stop,
    pub halt: Option<Halt>,
    pub engine: String,
    pub quick: bool,
    pub thread: Option<i64>,
    /// 코드를 고치는 프로젝트 폴더. 같은 폴더는 한 번에 하나만 고친다
    pub code: Option<PathBuf>,
    /// 마지막 소식이 온 때
    pub heard: f64,
    /// 지금 도는 도구의 호출 번호
    pub tools: HashSet<String>,
    /// 소식 없이 기다려 주는 시간(초). 도구가 도는 동안과 아닌 동안
    pub patience: (f64, f64),
    /// 소식이 없어 끊었으면 기다린 분
    pub silent: Option<i64>,
    /// 잠시 멈춤이 저절로 풀리는 때
    pub paused: Option<f64>,
}

#[derive(Default)]
pub struct Desk {
    seats: Mutex<HashMap<i64, Seat>>,
    waits: Mutex<HashMap<i64, String>>,
    bell: Mutex<bool>,
    rang: Condvar,
    pub ram: Mutex<ram::Gate>,
    /// 미션의 다음 걸음은 한 번에 하나만 정한다(두 미션이 함께 끝날 때)
    pub step: Mutex<()>,
}

pub fn desk(app: &A) -> Arc<Desk> {
    app.of::<Desk>()
}

/// 그 프로그램을 띄운 일. 모르면 None.
pub fn owner(app: &A, pid: u32) -> Option<i64> {
    desk(app).seats().into_iter().find(|(_, s)| s.stop.holds(pid)).map(|(jid, _)| jid)
}

impl Desk {
    /// 자리에 앉힌다. 이미 앉아 있으면 false.
    pub fn sit(&self, jid: i64, seat: Seat) -> bool {
        let mut seats = self.seats.lock();
        if seats.contains_key(&jid) {
            return false;
        }
        seats.insert(jid, seat);
        true
    }

    pub fn leave(&self, jid: i64) -> Option<Seat> {
        self.ram.lock().ended(jid);
        self.seats.lock().remove(&jid)
    }

    /// 자리 하나를 들여다보거나 고친다. 앉아 있지 않으면 None.
    pub fn at<T>(&self, jid: i64, f: impl FnOnce(&mut Seat) -> T) -> Option<T> {
        self.seats.lock().get_mut(&jid).map(f)
    }

    /// 지금 앉은 일 모두(그 순간의 모습).
    pub fn seats(&self) -> HashMap<i64, Seat> {
        self.seats.lock().clone()
    }

    pub fn ids(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.seats.lock().keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// AI 를 새로 부를 때마다 새 손잡이를 준다. 그사이 멈추라고 했으면 이미 눌린 손잡이다.
    pub fn begin(&self, jid: i64, engine: &str, patience: (f64, f64)) -> Stop {
        let stop = Stop::default();
        let halted = self.at(jid, |s| {
            s.stop = stop.clone();
            s.engine = engine.into();
            s.patience = patience;
            s.heard = now();
            s.tools.clear();
            s.silent = None;
            s.halt.is_some()
        });
        if halted != Some(false) {
            stop.now();
        }
        stop
    }

    /// 도는 일을 멈춘다. 그만두기는 다른 까닭보다 앞선다. 돌고 있지 않으면 false.
    pub fn halt(&self, jid: i64, why: Halt) -> bool {
        let stop = self.at(jid, |s| {
            if s.halt.is_none() || why == Halt::Cancel {
                s.halt = Some(why);
            }
            s.paused = None;
            s.stop.clone()
        });
        match stop {
            Some(s) => {
                s.now(); // 자물쇠 밖에서: 프로그램이 끝나는 데 시간이 걸릴 수 있다
                true
            }
            None => false,
        }
    }

    pub fn halted(&self, jid: i64) -> Option<Halt> {
        self.at(jid, |s| s.halt).flatten()
    }

    // ---- 기다리는 까닭
    pub fn wait_of(&self, jid: i64) -> Option<String> {
        self.waits.lock().get(&jid).cloned()
    }

    /// 까닭을 통째로 바꾼다. 달라졌으면 true.
    pub fn set_waits(&self, new: HashMap<i64, String>) -> bool {
        let mut w = self.waits.lock();
        let changed = *w != new;
        *w = new;
        changed
    }

    // ---- 종
    /// 줄 돌리기를 바로 깨운다.
    pub fn ring(&self) {
        *self.bell.lock() = true;
        self.rang.notify_one();
    }

    /// 종이 울리거나 시간이 지날 때까지 쉰다.
    pub fn nap(&self, limit: Duration) {
        let mut rung = self.bell.lock();
        if !*rung {
            self.rang.wait_for(&mut rung, limit);
        }
        *rung = false;
    }
}

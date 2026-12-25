//! 지금 도는 일의 책상: 멈추는 손잡이, 마지막 소식, 기다리는 까닭, 줄을 깨우는 종(server/worker.py 의 active·wait_reasons·wake).
//! 켜져 있는 동안만 쓰는 것만 둔다. 다시 켜도 남아야 하는 것은 저장소의 kv 에 적는다(rest.rs).
use super::{disk, ram};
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
    /// 멈춰 둔다. 이어서 하기를 누르면 하던 데서 잇는다
    Hold,
    /// plop 을 끄는 중이다. 저장소는 그대로 두어 다시 켤 때 잇는다
    Closing,
}

/// 도는 일 하나의 자리.
#[derive(Clone, Default)]
pub struct Seat {
    pub halt: Option<Halt>,
    pub engine: String,
    pub quick: bool,
    pub thread: Option<i64>,
    /// 코드를 고치는 프로젝트 폴더. 같은 폴더는 한 번에 하나만 고친다
    pub code: Option<PathBuf>,
    /// 지금 부르고 있는 AI. 결과를 여럿이 함께 확인할 때는 둘 이상이다
    pub lives: Vec<Arc<Live>>,
}

/// AI 를 한 번 부르는 동안: 멈추는 손잡이와 마지막 소식.
pub struct Live {
    pub stop: Stop,
    /// 결과를 확인하는 AI 다
    checks: bool,
    /// 소식 없이 기다려 주는 시간(초). 도구가 도는 동안과 아닌 동안
    patience: (f64, f64),
    news: Mutex<News>,
}

struct News {
    heard: f64,
    /// 지금 도는 도구의 호출 번호
    tools: HashSet<String>,
    silent: Option<i64>,
}

impl Live {
    /// 소식이 왔다.
    pub fn heard(&self) {
        self.news.lock().heard = now();
    }

    pub fn tool(&self, id: String) {
        self.news.lock().tools.insert(id);
    }

    pub fn tool_end(&self, id: &str) {
        self.news.lock().tools.remove(id);
    }

    /// 소식이 없어 끊었으면 기다린 분.
    pub fn silent(&self) -> Option<i64> {
        self.news.lock().silent
    }

    /// 기다려 줄 만큼 기다렸는데 소식이 없으면 기다린 분.
    pub fn lost(&self) -> Option<i64> {
        let n = self.news.lock();
        let wait = if n.tools.is_empty() { self.patience.1 } else { self.patience.0 };
        (n.silent.is_none() && wait > 0.0 && now() - n.heard >= wait).then(|| ((wait / 60.0) as i64).max(1))
    }

    /// 소식이 끊긴 것을 끊는다.
    pub fn cut(&self, min: i64) {
        self.news.lock().silent = Some(min);
        self.stop.now();
    }
}

/// 부르는 동안 쥐고 있는 것. 놓으면 자리에서 빠진다.
pub struct Held {
    desk: Arc<Desk>,
    jid: i64,
    live: Arc<Live>,
}

impl std::ops::Deref for Held {
    type Target = Live;
    fn deref(&self) -> &Live {
        &self.live
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.desk.at(self.jid, |s| s.lives.retain(|l| !Arc::ptr_eq(l, &self.live)));
    }
}

#[derive(Default)]
pub struct Desk {
    seats: Mutex<HashMap<i64, Seat>>,
    bell: Mutex<bool>,
    rang: Condvar,
    pub ram: Mutex<ram::Gate>,
    pub disk: Mutex<disk::Gate>,
    /// 미션의 다음 걸음은 한 번에 하나만 정한다(두 미션이 함께 끝날 때)
    pub step: Mutex<()>,
}

pub fn desk(app: &A) -> Arc<Desk> {
    app.of::<Desk>()
}

/// 그 프로그램을 띄운 일. 모르면 None.
pub fn owner(app: &A, pid: u32) -> Option<i64> {
    desk(app).seats().into_iter().find(|(_, s)| s.lives.iter().any(|l| l.stop.holds(pid))).map(|(jid, _)| jid)
}

/// 이 일의 결과를 다른 AI 가 확인하는 중인가.
pub fn checking(app: &A, jid: i64) -> bool {
    desk(app).at(jid, |s| !s.lives.is_empty() && s.lives.iter().all(|l| l.checks)) == Some(true)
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
    pub fn begin(self: &Arc<Self>, jid: i64, engine: &str, patience: (f64, f64)) -> Held {
        self.seat_ai(jid, engine, patience, false)
    }

    /// 결과를 확인할 AI 를 부른다.
    pub fn check(self: &Arc<Self>, jid: i64, engine: &str, patience: (f64, f64)) -> Held {
        self.seat_ai(jid, engine, patience, true)
    }

    fn seat_ai(self: &Arc<Self>, jid: i64, engine: &str, patience: (f64, f64), checks: bool) -> Held {
        let news = News { heard: now(), tools: HashSet::new(), silent: None };
        let live = Arc::new(Live { stop: Stop::default(), checks, patience, news: Mutex::new(news) });
        let halted = self.at(jid, |s| {
            s.engine = engine.into();
            s.lives.push(live.clone());
            s.halt.is_some()
        });
        if halted != Some(false) {
            live.stop.now();
        }
        Held { desk: self.clone(), jid, live }
    }

    /// 도는 일을 멈춘다. 그만두기는 다른 까닭보다 앞서고, 멈추는 사이에 바뀐 말이 오면 그 말대로 잇는다. 돌고 있지 않으면 false.
    pub fn halt(&self, jid: i64, why: Halt) -> bool {
        self.at(jid, |s| {
            if s.halt.is_none() || why == Halt::Cancel || (why, s.halt) == (Halt::Amend, Some(Halt::Hold)) {
                s.halt = Some(why);
            }
        });
        self.cut(jid)
    }

    /// 부르고 있는 AI 만 끊는다. 일은 그 자리에서 다음 걸음을 정한다. 돌고 있지 않으면 false.
    pub fn cut(&self, jid: i64) -> bool {
        let lives = self.at(jid, |s| s.lives.clone());
        // 자물쇠 밖에서: 프로그램이 끝나는 데 시간이 걸릴 수 있다
        lives.iter().flatten().for_each(|l| l.stop.now());
        lives.is_some()
    }

    pub fn halted(&self, jid: i64) -> Option<Halt> {
        self.at(jid, |s| s.halt).flatten()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_being_checked_while_only_its_checkers_run() {
        let app = &crate::engines::own_app();
        let seat = Seat { halt: None, engine: String::new(), quick: false, thread: None, code: None, lives: vec![] };
        assert!(desk(app).sit(1, seat) && !checking(app, 1) && !checking(app, 2));
        let one = desk(app).check(1, "gemini", (1.0, 1.0));
        assert!(checking(app, 1));
        let maker = desk(app).begin(1, "claude", (1.0, 1.0));
        assert!(!checking(app, 1), "만드는 AI 의 카드는 제대로 기다린다");
        drop((one, maker));
        assert!(!checking(app, 1));
    }
}

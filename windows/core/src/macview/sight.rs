//! 열려 있는 화면 하나하나. 화면이 오는 줄을 쥐고, 폰의 말은 차례를 맞춰 넣고 화면의 말은 오는 대로 넘긴다.
use super::line::Line;
use crate::link;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::io::{ErrorKind, Read};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// 한꺼번에 볼 수 있는 수
const MOST: usize = 3;
/// 기기마다 1분에 여는 수. 암호를 마구 넣어 보지 못하게(틀릴 때마다 새로 이어야 한다)
const OPENS_PER_MINUTE: usize = 12;
/// 화면이 그대로일 때 이만큼마다 살아 있다고 알린다
const BEAT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });
/// 열어 놓고 이 안에 받으러 오지 않으면 닫는다
const PATIENCE: Duration = Duration::from_secs(30);
/// 차례를 기다리며 쌓아 둘 조각 수
const AHEAD: u64 = 256;
/// 화면 쪽이 로그인 앞에 하는 말은 이보다 짧다. 넘었으면 암호가 맞아 그림이 오고 있는 것이다
const GREETING: usize = 2048;
/// 컴퓨터에서 끊으면 그 폰은 이만큼 다시 열지 못한다. 폰이 저절로 다시 잇는 것보다 길어야 끊은 것이 끊은 것이다
const SHUT_OUT: Duration = Duration::from_secs(10);

pub enum Refusal {
    Often,
    Full,
    Off,
    Stopped,
}

#[derive(Default)]
struct Turn {
    next: u64,
    ahead: BTreeMap<u64, Vec<u8>>,
}

pub struct Sight {
    pub sid: String,
    pub device: String,
    pub name: String,
    line: Box<dyn Line>,
    turn: Mutex<Turn>,
    opened: Instant,
    since: f64,
    /// 폰이 받아 가고 있나. 이때부터가 보고 있는 것이다
    taken: AtomicBool,
    came: AtomicUsize,
}

impl Sight {
    /// 암호를 대고 들어와 그림을 받고 있나.
    pub fn is_in(&self) -> bool {
        self.came.load(Ordering::Relaxed) > GREETING
    }

    /// 폰의 말 한 조각. 차례가 맞지 않으면 false, 줄이 끊겼으면 오류.
    pub fn put(&self, n: u64, data: Vec<u8>) -> std::io::Result<bool> {
        let mut turn = self.turn.lock();
        if n < turn.next || n - turn.next > AHEAD {
            return Ok(false);
        }
        turn.ahead.insert(n, data);
        loop {
            let at = turn.next;
            let Some(data) = turn.ahead.remove(&at) else { break };
            self.line.put(&data)?;
            turn.next += 1;
        }
        Ok(true)
    }
}

#[derive(Default)]
pub struct Sights {
    open: Mutex<Vec<Arc<Sight>>>,
    tries: Mutex<HashMap<String, Vec<Instant>>>,
    stopped: Mutex<HashMap<String, Instant>>,
    told: OnceLock<Told>,
}

/// 보고 있는 폰의 이름들을 받는 이.
pub type Told = Box<dyn Fn(Vec<String>) + Send + Sync>;

impl Sights {
    pub fn open(&self, device: &str, name: &str, line: impl FnOnce() -> Option<Box<dyn Line>>) -> Result<String, Refusal> {
        if self.stopped.lock().get(device).is_some_and(|t| t.elapsed() < SHUT_OUT) {
            return Err(Refusal::Stopped);
        }
        {
            let mut tries = self.tries.lock();
            tries.retain(|_, all| {
                all.retain(|t| t.elapsed() < Duration::from_secs(60));
                !all.is_empty()
            });
            let mine = tries.entry(device.into()).or_default();
            if mine.len() >= OPENS_PER_MINUTE {
                return Err(Refusal::Often);
            }
            mine.push(Instant::now());
        }
        if self.open.lock().len() >= MOST {
            return Err(Refusal::Full);
        }
        let line = line().ok_or(Refusal::Off)?;
        let sid = token(24);
        let sight = Sight {
            sid: sid.clone(),
            device: device.into(),
            name: name.into(),
            line,
            turn: Mutex::default(),
            opened: Instant::now(),
            since: now(),
            taken: AtomicBool::new(false),
            came: AtomicUsize::new(0),
        };
        let mut all = self.open.lock();
        if all.len() >= MOST {
            return Err(Refusal::Full); // 잇는 사이에 다른 폰이 자리를 채웠다
        }
        all.push(Arc::new(sight));
        Ok(sid)
    }

    pub fn find(&self, sid: &str) -> Option<Arc<Sight>> {
        self.open.lock().iter().find(|s| !sid.is_empty() && s.sid == sid).cloned()
    }

    /// 지금 보고 있는 폰. 컴퓨터의 표시가 이것을 읽는다.
    pub fn watching(&self) -> Vec<Value> {
        let all = self.open.lock();
        all.iter().filter(|s| s.taken.load(Ordering::Relaxed)).map(|s| json!({"id": s.device, "name": s.name, "since": s.since as i64})).collect()
    }

    pub fn follow(&self, told: Told) {
        let _ = self.told.set(told); // 표시는 하나뿐이다
    }

    /// 보고 있는 폰이 달라졌다.
    pub fn changed(&self, app: &A) {
        app.store.bus.dirty();
        if let Some(told) = self.told.get() {
            told(self.watching().iter().map(|w| st(&w["name"]).to_string()).collect());
        }
    }

    pub fn drop_one(&self, app: &A, sid: &str) {
        self.drop_all(app, |s| s.sid == sid);
    }

    /// 컴퓨터 앞의 사람이 끊었다.
    pub fn stop(&self, app: &A) {
        let now = Instant::now();
        self.stopped.lock().extend(self.open.lock().iter().map(|s| (s.device.clone(), now)));
        self.drop_all(app, |_| true);
    }

    pub fn drop_all(&self, app: &A, which: impl Fn(&Sight) -> bool) {
        let gone: Vec<_> = self.open.lock().extract_if(.., |s| which(s)).collect();
        gone.iter().for_each(|s| s.line.shut());
        if !gone.is_empty() {
            self.changed(app);
        }
    }

    /// 받으러 오지 않은 것과, 폰이 말없이 사라졌거나 짝을 끊은 것을 거둔다.
    pub fn sweep(&self, app: &A) {
        let link = link::of(app);
        let here = |id: &str| cfg!(feature = "practice") || link.as_ref().is_some_and(|l| l.is_here(id));
        self.drop_all(app, |s| !s.taken.load(Ordering::Relaxed) && s.opened.elapsed() > PATIENCE || !here(&s.device));
    }
}

/// 화면의 말을 폰으로 넘기는 꼭지: [길이 4바이트][내용]… 길이 0 은 살아 있다는 표시. 놓으면 화면도 닫힌다.
pub struct Tap {
    app: A,
    sight: Arc<Sight>,
}

impl Tap {
    /// 받는 이는 하나뿐이다. 이미 있으면 None.
    pub fn new(app: &A, sight: Arc<Sight>) -> Option<Tap> {
        (!sight.taken.swap(true, Ordering::Relaxed)).then(|| Tap { app: app.clone(), sight })
    }
}

impl Read for Tap {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let (len, body) = buf.split_at_mut(4);
        let n = match self.sight.line.take(body, BEAT) {
            Ok(0) => return Ok(0),
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => 0,
            Err(_) => return Ok(0), // 화면 쪽이 끊었다. 폰에는 끝난 것과 같다
        };
        self.sight.came.fetch_add(n, Ordering::Relaxed);
        len.copy_from_slice(&(n as u32).to_be_bytes());
        Ok(n + 4)
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.app.of::<Sights>().drop_one(&self.app, &self.sight.sid);
    }
}

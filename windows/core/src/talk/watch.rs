//! 늘어나는 답을 지켜보며 화면에 보낸다. 오래 조용하면 인터넷이 끊겼는지 보고, 다음 AI 가 있으면 넘긴다.
use super::doing::Doing;
use super::heard::{self, Seen};
use super::{marks, route_line, Turn};
use crate::engines::{Event, Stop, E};
use crate::prelude::*;
use crate::usage;
use parking_lot::Mutex;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// 화면에 이보다 자주 보내지 않는다(초).
const PUSH: f64 = 0.2;
/// 이만큼(초) 한 글자도 없으면 인터넷이 끊겼는지 본다.
const LOOK: f64 = if cfg!(test) { 0.3 } else { 10.0 };

/// 답 하나를 받는 자리.
pub(super) struct Watch<'a> {
    app: &'a A,
    t: &'a Turn,
    pub stop: Stop,
    pub wait: FirstWait,
    pub text: String,
    pub sid: Option<String>,
    last: f64,
    /// 글자든 도구든 무언가 왔다
    pub seen: bool,
    /// 말풍선에 글이 보였다
    pub opened: bool,
    /// 표시 줄로 시작했다: 일로 넘기는 중
    pub handing: bool,
    pub tools: heard::Tools,
    /// 지금 하는 일을 알린다
    doing: Option<Doing>,
}

impl<'a> Watch<'a> {
    pub fn new(app: &'a A, t: &'a Turn, ai: &E, more: bool, doing: Doing) -> Watch<'a> {
        let stop = Stop::default();
        let wait = FirstWait::new(&stop, ai.clone(), more);
        Watch {
            app,
            t,
            stop,
            wait,
            text: String::new(),
            sid: None,
            last: 0.0,
            seen: false,
            opened: false,
            handing: false,
            tools: Default::default(),
            doing: Some(doing),
        }
    }

    /// 답이 다 왔다. 이 뒤로는 하는 일을 알리지 않는다.
    pub fn end(&mut self) {
        self.doing = None;
    }

    pub fn on(&mut self, ev: Event, engine: &str) {
        self.tools.on(&ev, &self.app.of::<Seen>());
        self.doing.iter_mut().for_each(|d| d.on(&ev));
        match ev {
            Event::Session(id) => self.sid = Some(id),
            Event::Limit(v) => usage::heard(self.app, engine, &v),
            Event::Tool { .. } => self.came(),
            Event::Delta(d) => {
                self.came();
                self.text.push_str(&d);
                self.show();
            }
            Event::Gap if !self.text.is_empty() && !self.text.ends_with('\n') => self.text.push_str("\n\n"),
            _ => {}
        }
    }

    fn came(&mut self) {
        self.seen = true;
        self.wait.came();
    }

    /// 넘김 줄과, 넘기고 나서 받아 말하는 한 문장까지는 말풍선을 열지 않는다. 일로만 가는 말이면 물방울이 바로 일로 간다.
    fn show(&mut self) {
        if !self.handing && marks::starts_with_mark(&self.text) {
            self.handing = true;
            self.doing.iter_mut().for_each(|d| d.hand(&self.text));
        }
        let shown = marks::hide(&self.text);
        if shown.is_empty() || marks::maybe_mark(&shown) || (self.handing && marks::acking(&shown)) {
            return;
        }
        if now() - self.last > PUSH {
            self.last = now();
            if !std::mem::replace(&mut self.opened, true) {
                self.doing.iter_mut().for_each(Doing::write);
            }
            route_line::put(self.app, self.t.reply, &shown, false, false, None);
        }
    }
}

/// 첫 글자를 오래 기다리지 않는다. 잠시 조용하면 인터넷이 끊겼는지 보고, 다음 AI 가 있는데 한 글자도 안 오면 멈추고 넘긴다.
pub(super) struct FirstWait {
    tx: Option<Sender<()>>,
    end: Arc<Mutex<Option<Quiet>>>,
}

/// 첫 글자가 오기 전에 멈춘 까닭.
#[derive(Clone, Copy, PartialEq)]
enum Quiet {
    /// 인터넷이 끊겨 더 기다려도 소용없다
    Cut,
    Late,
}

impl FirstWait {
    fn new(stop: &Stop, ai: E, more: bool) -> FirstWait {
        let sec = match num(&conf::get()["talk_first_wait"]) {
            n if n > 0.0 => n,
            _ => 40.0,
        };
        let (tx, rx) = channel::<()>();
        let end = Arc::new(Mutex::new(None));
        let (stop, put) = (stop.clone(), end.clone());
        App::thread("첫 글자", move || {
            // 글자가 오거나 답이 끝나면 보내는 쪽이 사라져 여기도 끝난다
            let quiet = |sec: f64| rx.recv_timeout(Duration::from_secs_f64(sec)) == Err(RecvTimeoutError::Timeout);
            let why = match () {
                _ if !quiet(LOOK) => return,
                _ if ai.cut_off() => Quiet::Cut,
                _ if more && quiet((sec - LOOK).max(0.0)) => Quiet::Late,
                _ => return,
            };
            if quiet(0.0) {
                *put.lock() = Some(why);
                stop.now();
            }
        });
        FirstWait { tx: Some(tx), end }
    }

    fn came(&mut self) {
        self.tx = None;
    }

    pub fn late(&self) -> bool {
        *self.end.lock() == Some(Quiet::Late)
    }

    pub fn cut(&self) -> bool {
        *self.end.lock() == Some(Quiet::Cut)
    }
}

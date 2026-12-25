//! 완주하는 일을 붙잡고 있는 동안(server/finish.py 의 Run): 기록이 고른 할 일을 하나씩 하고, 끝나거나 자리를 비워야 할 때까지 돈다.
use super::book::{self, Shared};
use super::table::{Do, Next};
use super::{rules, who, words};
use crate::app::{App, A};
use crate::engines::E;
use crate::prelude::*;
use crate::store::{user_turn, NewAsk};
use crate::work::choose::Choice;
use crate::work::desk::{desk, Halt};
use crate::work::followup::{is_auto, new_words, only_goes_on, REDO};
use crate::work::hold::{self, Hold, Why};
use crate::work::turn::{self, Before, Call, Ready, Took};
use crate::work::{early, trial};
use parking_lot::Mutex;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::Duration;

/// 이만큼(초) 하고 있으면 한 번 알린다
const LONG: f64 = 3.0 * 3600.0;
/// 만들기 전에 빠진 기준을 이만큼까지 기다린다
const FIRST: f64 = 20.0;

/// 자리를 비우며 다음에 할 것.
pub enum Way {
    /// 보통 일과 같은 길로: 잘 끝났거나, 이 AI 로는 안 되어 다음 AI 를 고른다
    Took(Box<Took>),
    /// 다른 AI 에게
    Other(Before),
    /// 같은 AI 의 새 대화로
    Same(Box<Choice>),
    /// 줄에 세웠거나 밖에서 멈췄다
    Out,
}

/// 결과를 맡은 대화 하나와 그 기록.
pub(super) struct Run<'a> {
    pub app: &'a A,
    pub j: &'a Row,
    pub jid: i64,
    pub c: &'a Choice,
    pub call: &'a Call<'a>,
    pub b: Shared,
    /// 이 AI 가 안 될 때 넘길 AI 가 있나
    pub more: bool,
    /// 아직 이 대화에 주지 않은 일의 글
    pub entry: Option<String>,
    pub sid: Option<String>,
    /// 이 대화의 이름
    pub who: String,
    /// 이번에 새로 하신 말씀 [차례, 글]
    new: Option<Value>,
    finder: Option<Mutex<Receiver<Value>>>,
    pub found: Value,
    /// 되풀이하다 끊긴 명령
    pub circle: Option<String>,
    /// 로그인이 풀린, 확인하던 AI
    pub sick: Option<E>,
}

/// 이 일을 이 AI 로 이어 한다.
pub fn drive(app: &A, j: &Row, c: &Choice, before: Option<&Before>, more: bool) -> Way {
    let Ready { call, prompt, session, .. } = turn::ready(app, j, c, before, more, true);
    let b = book::book(app, j.i("id"));
    let (who, new, entry) = {
        let b = b.lock();
        let same = session.is_some() && b.maker.split(':').next() == Some(&c.pick.engine);
        // 대화마다 다른 이름
        let who = if same { b.maker.clone() } else { format!("{}:{}/{}", c.pick.engine, c.pick.model, b.n + 1) };
        let said = new_words(j);
        let new = said.as_ref().map(|w| json!([user_turn(j), w])).filter(|w| *w != b.heard);
        // 이미 들은 말이나 "이어서 해 줘"를 새 말로 읽지 않게
        let old = only_goes_on(j) && said.is_none() || session.is_some() && new.is_none() && said.is_some();
        let entry = if old { prompt.replacen(&format!("[이어서 시키는 말]\n{}", j.s("followup")), "", 1).trim().to_string() } else { prompt };
        (who, new, entry)
    };
    let run = Run {
        app,
        j,
        jid: j.i("id"),
        c,
        call: &call,
        b,
        more,
        entry: Some(entry),
        sid: session,
        who,
        new,
        finder: None,
        found: Value::Null,
        circle: None,
        sick: None,
    };
    run.drive()
}

impl Run<'_> {
    fn drive(mut self) -> Way {
        let mut out = self.enter();
        while out.is_none() && !self.halted() {
            let next = self.b.lock().t.next(&[]);
            out = match next {
                Next::Over(end) => self.over(&end),
                Next::Wait(_) => Some(self.park(None)),
                Next::Again(job) => {
                    self.add(json!({"t": "start"}));
                    let arg = self.b.lock().arg.clone();
                    self.step(job, &arg, true)
                }
                Next::Do(job, arg) => self.step(job, &arg, false),
                Next::AskSent(_) => break, // 보내기는 끝맺은 뒤 보통 일의 길에서 한다
            };
            self.tell_long();
        }
        out.unwrap_or_else(|| self.leave())
    }

    /// 할 일 하나. 자리를 비워야 하면 다음에 할 것을, 더 할 것이 있으면 None 을 돌려준다.
    fn step(&mut self, job: Do, arg: &Value, again: bool) -> Option<Way> {
        match job {
            Do::Make => self.make(again),
            Do::Plan => self.plan(again),
            Do::Look => self.look(arg, again),
            Do::Fix => self.fix(arg, again),
            Do::Polish => self.polish(arg, again),
            Do::Merge => self.merge(again),
            Do::Back => {
                self.restore(int(arg));
                self.add(json!({"t": "back", "ver": arg}));
                None
            }
            Do::Finish | Do::Left | Do::Stuck => self.close(job, again),
            Do::Run | Do::Send => Some(Way::Out),
        }
    }

    // ---- 들고 나기
    fn enter(&mut self) -> Option<Way> {
        self.first();
        self.pick_up();
        if self.b.lock().t.hold.is_some() {
            return Some(self.park(None));
        }
        let (end, full, ver) = {
            let b = self.b.lock();
            (b.t.end.clone(), b.t.full, b.t.ver)
        };
        let text = self.j.s("followup").trim_start();
        if let Some(end) = end.as_deref().filter(|_| is_auto(text)) {
            return self.clash(end);
        }
        if let Some(said) = self.new.take() {
            let k = self.b.lock().new_key(0);
            let mut e = json!({"t": "say", "add": [[k, "eye"]], "text": {}, "heard": said, "undone": true, "cut": true});
            e["text"][k] = json!(head(st(&said[1]), 6000));
            self.add(e);
        } else if end.is_some() && text.starts_with(REDO) {
            self.add(json!({"t": "say", "add": [["0", "eye"]], "undone": true}));
        // 다른 모델·노력으로 다시: 같은 말씀을 처음부터 더 낫게
        } else if end.is_some() {
            return None;
        }
        if !full {
            self.find();
            if ver == 0 && self.hear(FIRST) {
                let mut e = self.found.clone(); // 만들기 전에 알면 만드는 AI 에게도 함께 준다
                e["t"] = json!("more");
                self.add(e);
            }
        }
        None
    }

    /// 처음이면 기준부터 적는다. 이미 나온 결과가 있는 일이면 만들기를 건너뛰고 확인부터 한다.
    fn first(&self) {
        if !self.b.lock().t.crits.is_empty() {
            return;
        }
        let texts: Vec<String> = std::iter::once(String::new()).chain(trial::wanted(&self.app.store, self.j)).collect();
        let crits: Vec<Value> = (0..texts.len()).map(|n| json!([n.to_string(), "eye"])).collect();
        let text: serde_json::Map<String, Value> = texts.into_iter().enumerate().map(|(n, t)| (n.to_string(), json!(t))).collect();
        self.add(json!({"t": "plan", "crits": crits, "text": text}));
        let said = self.j.s("result_text");
        if self.j.b("report") && !said.is_empty() {
            let who = if self.sid.is_some() { self.who.clone() } else { format!("{}:{}/0", self.j.os("engine").unwrap_or("claude"), self.j.s("model")) };
            self.add(json!({"t": "have", "ver": 1, "who": who, "snap": super::snap::take(self.app, self.jid, ""), "said": said}));
        }
    }

    /// 멈췄던 데서 잇는다. 여기까지 왔다는 것은 까닭이 풀렸거나 사용자가 눌렀다는 뜻이다.
    fn pick_up(&self) {
        let (hold, step, cut) = {
            let b = self.b.lock();
            (b.t.hold.as_ref().map(|h| h.why.clone()), self.at_now(&b), ["begin", "start"].contains(&b.last.as_str()))
        };
        if let Some(why) = hold {
            let by_you = rules::ONLY_YOU.contains(&why.as_str());
            self.add(if by_you { json!({"t": "go", "by": "user"}) } else { json!({"t": "go", "why": why}) });
        } else if let Some((gen, id)) = step.filter(|_| cut) {
            self.add(json!({"t": "fault", "gen": gen, "id": id, "kind": "crash"}));
            // 하던 중에 plop 까지 함께 꺼졌다
        }
    }

    /// 원본에 합치려다 막혔다: 풀고 나서 다시 확인한다.
    fn clash(&mut self, end: &str) -> Option<Way> {
        if ["stuck", "enough"].contains(&end) {
            let took = self.ask(&words::say("merge", &[]), false);
            return took.out.ok().then(|| self.result());
        }
        self.add(json!({"t": "open"}));
        self.begin(Do::Merge, json!({}));
        self.merge(false)
    }

    /// 빠진 기준과 끝낼 때를 다른 AI 에게 옆에서 묻는다.
    pub fn find(&mut self) {
        let (tx, rx) = channel();
        let (app, b, j, maker) = (self.app.clone(), self.b.clone(), self.j.clone(), self.c.engine.kind().to_string());
        App::thread(&format!("기준 {}", self.jid), move || drop(tx.send(who::find_more(&app, &b, &j, &maker))));
        self.finder = Some(Mutex::new(rx));
    }

    /// 찾은 기준이 올 때까지 이만큼(초) 기다린다. 왔으면 true.
    pub fn hear(&mut self, sec: f64) -> bool {
        let until = now() + sec;
        while let Some(rx) = &self.finder {
            let got = rx.lock().recv_timeout(Duration::from_millis(200));
            match got {
                Ok(found) => (self.found, self.finder) = (found, None),
                Err(RecvTimeoutError::Disconnected) => {
                    self.found = json!({"add": [], "text": {}, "until": null, "says": self.b.lock().t.says});
                    self.finder = None;
                }
                Err(RecvTimeoutError::Timeout) if now() >= until || self.halted() => return false,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        !self.found.is_null()
    }

    fn tell_long(&self) {
        let (ok, all) = {
            let b = self.b.lock();
            if b.long || b.t.end.is_some() || now() - b.since <= LONG {
                return;
            }
            b.tally()
        };
        self.add(json!({"t": "long"}));
        self.app.store.note(self.jid, &format!("세 시간 넘게 하고 있어요. 기준 {all}개 가운데 {ok}개가 통과했어요. 지금 결과로 마칠 수도 있어요."));
    }

    pub fn halted(&self) -> bool {
        self.app.closing() || desk(self.app).halted(self.jid).is_some()
    }

    /// 바깥에서 끊었다. 하던 단계는 그대로 두고, 저절로 이을지 사용자가 이을지를 적는다.
    fn leave(&self) -> Way {
        let mine = self.app.closing() || matches!(desk(self.app).halted(self.jid), Some(Halt::Amend | Halt::Switch | Halt::Closing));
        self.add(json!({"t": "hold", "why": if mine { "restart" } else { "user" }}));
        Way::Out
    }

    /// 줄에 세운 채 쉰다. 까닭이 풀리면 일꾼이 다시 꺼낸다(hold::held). why: 표에는 한도로 적었지만 알릴 까닭이 다를 때.
    pub fn park(&self, why: Option<Why>) -> Way {
        let (name, until, wait) = {
            let b = self.b.lock();
            match (&b.t.hold, &b.t.step) {
                (Some(h), _) => (h.why.clone(), h.until, h.wait),
                (_, step) => ("net".into(), None, step.as_ref().and_then(|s| s.again)),
            }
        };
        let why = why.or(Why::of(&name)).unwrap_or(Why::Broken);
        let e = self.sick.as_ref().unwrap_or(&self.c.engine);
        let h = Hold::by(why, e.as_ref(), until.or(wait.map(|sec| now() + sec as f64)));
        let (s, line) = (&self.app.store, h.say(true));
        hold::put(self.app, self.jid, &h);
        let ask = |title: String, what: String| {
            s.add_ask(NewAsk {
                kind: pc!("PC에서 직접").into(),
                title,
                what,
                from: self.j.s("title").into(),
                job: Some(self.jid),
                blocking: false,
                timeout: None,
                ..Default::default()
            });
        };
        match why {
            Why::Login => ask(format!("{} 에서 {} 로그인이 필요해요", pc!("PC"), e.label()), crate::engines::login_text(self.app, e.as_ref())),
            Why::Disk => ask(pc!("PC 의 저장 공간을 비워 주세요").into(), line.clone()),
            _ if why.yours() => {
                let id = self.jid;
                s.notify("failed", self.j.s("title"), &line, json!({"id": id, "level": 3, "open": format!("job:{id}"), "nid": format!("failed-{id}")}));
            }
            _ => {}
        }
        s.note_quiet(self.jid, &line);
        Way::Out
    }

    // ---- 기록
    pub fn add(&self, e: Value) {
        book::add(self.app, &self.b, &e);
    }

    fn at_now(&self, b: &book::Book) -> Option<(i64, i64)> {
        b.t.step.as_ref().map(|s| (b.t.gen, s.id))
    }

    /// 지금 하는 단계. 그사이 버려졌으면 None.
    pub fn at(&self) -> Option<(i64, i64)> {
        self.at_now(&self.b.lock())
    }

    /// 그사이 멈췄거나, 말씀이 바뀌었거나, 지금 결과로 마치기로 했다: 방금 받은 답은 쓰지 않는다.
    pub fn gone(&self, at: Option<(i64, i64)>) -> bool {
        self.halted() || at.is_none() || self.at() != at
    }

    /// 하던 단계의 결과를 적는다.
    pub fn done(&self, at: Option<(i64, i64)>, t: &str, mut e: Value) {
        let Some((gen, id)) = at else { return };
        (e["t"], e["gen"], e["id"]) = (json!(t), json!(gen), json!(id));
        self.add(e);
    }

    pub fn begin(&self, job: Do, mut e: Value) {
        (e["t"], e["do"]) = (json!("begin"), json!(job.name()));
        if job.works() {
            e["who"] = json!(self.who);
        }
        self.add(e);
        self.show(job);
    }

    /// 결과가 나온 것을 먼저 보인다.
    pub fn early(&self, text: &str) {
        early::put(&self.app.store, self.jid, text);
    }
}

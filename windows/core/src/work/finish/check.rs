//! 완주의 확인: 만들지 않은 AI 들이 새 대화에서, 만든 AI 의 설명 없이 결과만 보고 기준마다 직접 해 본다(server/finish.py 의 do_look).
use super::book::{Book, Odd};
use super::look::{self, Asked, Eye};
use super::run::{Run, Way};
use super::table::{Claim, Do};
use super::trouble::trouble;
use super::{snap, who, words};
use crate::prelude::*;
use crate::route::{self, words::ga};
use crate::work::choose::Choice;
use crate::work::desk::desk;
use crate::work::ram::Level;
use crate::work::{early, review, trial};
use crate::{conf, os};
use parking_lot::Mutex;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

/// 램이 모자랄 때는 한 번에 한 일만 확인한다
#[derive(Default)]
struct Turn(Mutex<()>);

/// 확인 한 번: 함께 보는 AI 들이 나눠 쓰는 것.
struct Round {
    at: Option<(i64, i64)>,
    asked: Asked,
    /// 첫째 AI 에게 줄 글. 둘째부터는 깨뜨려 보는 눈을 덧붙인다
    block: String,
    said: String,
    n: i64,
    order: Mutex<VecDeque<Choice>>,
    eyes: Mutex<Vec<Eye>>,
    /// 못 본 까닭과 그 AI
    bad: Mutex<Vec<(&'static str, Choice)>>,
}

impl Run<'_> {
    pub fn look(&mut self, arg: &Value, again: bool) -> Option<Way> {
        let keys: Vec<String> = arg.as_array().into_iter().flatten().map(|k| st(k).to_string()).collect();
        let (odd, n, saw, pushed) = {
            let b = self.b.lock();
            let odd: BTreeMap<String, Odd> = b.odd.iter().filter(|(k, _)| keys.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
            let saw: Vec<String> = b.looks.iter().filter(|l| l.ver == b.t.ver).flat_map(|l| l.who.clone()).collect();
            (odd.clone(), eyes_for(&b, &keys, odd.len()), saw, b.pushed)
        };
        let maker = self.c.engine.kind();
        let order = who::eyes(self.app, self.j, maker, &saw, pushed).order;
        if !again {
            self.begin(Do::Look, json!({"arg": keys, "ai": n}));
        }
        early::mark(&self.app.store, self.jid, early::CHECK);
        let round = self.round(&keys, &odd, order);
        self.sit_all(&round, n);
        if self.gone(round.at) {
            return None;
        }
        let eyes = round.eyes.into_inner();
        if eyes.is_empty() {
            return self.blind(round.at, round.bad.into_inner(), pushed);
        }
        let mut e = look::weigh(&eyes, &round.asked, &odd, &self.b.lock().words);
        let better: Vec<&String> = eyes.iter().flat_map(|e| &e.better).take(3).collect();
        e["notes"] = json!(better.len());
        e["better"] = json!(better);
        e["who"] = json!(eyes.iter().map(|e| &e.who).collect::<Vec<_>>());
        e["saw"] = eyes.iter().map(|e| json!({"label": e.label, "ran": e.ran[e.ran.len().saturating_sub(12)..]})).collect();
        self.tell(&keys, &eyes, &e);
        self.done(round.at, "done", e);
        None
    }

    /// 볼 AI 들에게 줄 글을 짠다.
    fn round(&self, keys: &[String], odd: &BTreeMap<String, Odd>, order: VecDeque<Choice>) -> Round {
        let at = self.at();
        let b = self.b.lock();
        let made = b.now().cloned().unwrap_or_default();
        let was: Vec<String> = keys.iter().filter(|k| b.why.get(*k).is_some_and(|w| w.r == "fail")).cloned().collect();
        let mut block = vec![words::say("look", &[("crits", &words::crits(&b, Some(keys), false)), ("where", &place_of(&made.snap))])];
        if !was.is_empty() {
            block.push(words::say("recheck", &[("bad", &words::crits(&b, Some(&was), true))]));
        }
        if b.t.passed.as_ref().is_some_and(|p| p.ver != b.t.ver) {
            block.push(words::say("after", &[("notes", &b.better.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"))]));
        }
        if !odd.is_empty() {
            let rows: Vec<String> = odd.iter().map(|(k, o)| format!("{}. {}", b.no(k), o.how)).collect();
            block.push(words::say("tie", &[("odd", &rows.join("\n"))]));
        }
        Round {
            at,
            asked: Asked::new(&b, keys),
            block: block.join("\n\n"),
            said: made.said,
            n: b.n,
            order: order.into(),
            eyes: Mutex::default(),
            bad: Mutex::default(),
        }
    }

    /// 여럿이 함께 본다. 램이 모자라면 다른 일의 확인이 끝나기를 기다려 한 명씩 본다.
    fn sit_all(&self, r: &Round, n: i64) {
        let (turn, d) = (self.app.of::<Turn>(), desk(self.app));
        let tight = || d.ram.lock().look(&conf::get(), now(), os::memory) != Level::Ok;
        let mut mine = None;
        while tight() && mine.is_none() {
            mine = turn.0.try_lock_for(Duration::from_secs(2));
            if self.gone(r.at) {
                return;
            }
        }
        std::thread::scope(|s| {
            for i in 0..n {
                d.ram.lock().looks(self.jid, now()); // 막 부른 AI 가 곧 잡을 램을 미리 센다
                let one = s.spawn(move || self.sit(r, i));
                while !one.is_finished() && tight() {
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        });
        d.ram.lock().looked(self.jid);
        let _ = std::fs::remove_dir_all(trial::place(self.jid));
        self.unask();
    }

    /// 한 명이 새 폴더에서 직접 해 본다. 끝까지 못 가면 다음 AI 가 대신 본다.
    fn sit(&self, r: &Round, i: i64) {
        while !self.gone(r.at) {
            let Some(c) = r.order.lock().pop_front() else { return };
            let out_of = r.bad.lock().iter().any(|(why, b)| *why == "login" && b.pick.engine == c.pick.engine);
            let Some((model, effort)) = route::eased(self.app, &c.engine, &c.pick.model).filter(|_| !out_of) else { continue };
            let at = trial::place(self.jid).join(i.to_string());
            let _ = write_file(&at.join("결과.md"), r.said.as_bytes());
            let breaker = if i > 0 { format!("\n\n{}", words::say("breaker", &[])) } else { String::new() };
            let text = self.about(&format!("{}{breaker}", r.block)).replace("{box}", &at.to_string_lossy());
            let ask = trial::Ask { by: &c, model: &model, effort: &effort, at: &at, text, times: 2.0 };
            let (out, ran) = trial::sit(self.app, self.j, ask);
            if out.ok() {
                let mut eye = look::read(&out.text, &r.asked, ran);
                eye.pics = look::photos(&at, &r.asked).into_iter().filter_map(|(k, p)| Some((k, snap::shot(self.jid, r.n, i, &p)?))).collect();
                eye.who = format!("{}:{model}/{}.{i}", c.pick.engine, r.n);
                eye.label = trial::name(&Choice { pick: route::Pick { model, ..c.pick.clone() }, engine: c.engine.clone() });
                r.eyes.lock().push(eye);
            } else {
                r.bad.lock().push((trouble(&out, false), c));
            }
            let _ = std::fs::remove_dir_all(&at);
            if out.ok() {
                return;
            }
        }
    }

    /// 무엇을 부탁받은 일인지. 만든 AI 가 한 말은 보이지 않는다.
    fn about(&self, block: &str) -> String {
        let place = format!("\n\n[일한 폴더] {}", self.call.cwd.display());
        review::asked(self.app, self.j, "", &format!("{place}\n\n{block}"))
    }

    /// 아무도 못 봤다. 확인을 건너뛰지 않고, 볼 수 있을 때까지 기다린다.
    fn blind(&mut self, at: Option<(i64, i64)>, bad: Vec<(&'static str, Choice)>, pushed: bool) -> Option<Way> {
        let left = who::eyes(self.app, self.j, self.c.engine.kind(), &[], pushed);
        let kind = if left.order.is_empty() { "limit" } else { bad.iter().map(|b| b.0).find(|k| *k != "limit").unwrap_or("crash") };
        self.sick = bad.into_iter().find(|b| b.0 == "login" && kind == "login").map(|b| b.1.engine);
        self.done(at, "fault", json!({"kind": kind, "until": left.wake}));
        let (hold, again) = {
            let b = self.b.lock();
            (b.t.hold.as_ref().map(|h| h.why.clone()), b.t.step.as_ref().and_then(|s| s.again))
        };
        let why = if hold.as_deref() == Some("limit") { Some(left.why) } else { None };
        (hold.is_some() || again.is_some_and(|sec| sec > 0)).then(|| self.park(why))
    }

    fn tell(&self, keys: &[String], eyes: &[Eye], e: &Value) {
        let count = |of: &str| e["got"].as_object().into_iter().flatten().filter(|(_, r)| *r == of).count();
        let ok = keys.iter().filter(|k| e["got"][k.as_str()] == "pass").count();
        let mut names: Vec<&str> = vec![];
        eyes.iter().for_each(|e| names.extend((!names.contains(&e.label.as_str())).then_some(e.label.as_str())));
        let more = |n: usize, say: &str| if n > 0 { format!(", {n}개는 {say}") } else { String::new() };
        let odd = e["odd"].as_object().map_or(0, serde_json::Map::len);
        let said = format!(
            "{} 기준 {}개를 직접 해 봤어요: {ok}개 통과{}{}.",
            ga(&names.join(" · ")),
            keys.len(),
            more(count("fail"), "고쳐요"),
            more(odd, "판정이 갈려 한 번 더 봐요")
        );
        self.app.store.note_quiet(self.jid, &said);
    }
}

/// 함께 볼 AI 의 수. 고친 곳만 다시 볼 때와 갈린 것을 가를 때는 한 명이다.
fn eyes_for(b: &Book, keys: &[String], odd: usize) -> i64 {
    let t = &b.t;
    let need = t.crits.values().filter(|c| c.claim != Some(Claim::Human)).count();
    let part = keys.len() < need && keys.iter().any(|k| t.crits.get(k).is_some_and(|c| c.claim.is_none()));
    if part || odd == keys.len() {
        return 1;
    }
    let short = |k: &String| t.crits.get(k).map_or(0, |c| t.eyes(k).saturating_sub(if c.ver == Some(t.ver) { c.by.len() } else { 0 }));
    keys.iter().map(short).max().unwrap_or(1).max(1) as i64
}

/// 결과가 있는 곳: 고친 자리와 만든 파일. 글로만 답한 일이면 그 글.
fn place_of(made: &snap::Snap) -> String {
    let files = made.files.keys().take(40).cloned();
    let rows: Vec<PathBuf> = made.sites.values().map(|s| s.dir.clone()).chain(files).collect();
    if rows.is_empty() {
        return "- {box}/결과.md (이 일의 결과는 이 글이다. 글이 무엇을 했다고 하면 정말 그런지 직접 열어 본다)".into();
    }
    rows.iter().map(|p| format!("- {}", p.display())).collect::<Vec<_>>().join("\n")
}

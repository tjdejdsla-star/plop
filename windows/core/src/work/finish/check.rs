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
    breaker: String,
    said: String,
    n: i64,
    order: Mutex<VecDeque<Choice>>,
    eyes: Mutex<BTreeMap<i64, Eye>>,
    /// 같은 질문과 같은 판에 한해서만 먼저 끝난 확인을 쓴다.
    ver: i64,
    signature: String,
    /// 못 본 까닭과 그 AI
    bad: Mutex<Vec<(&'static str, Choice)>>,
}

impl Run<'_> {
    pub fn look(&mut self, arg: &Value, again: bool) -> Option<Way> {
        let mut keys: Vec<String> = arg.as_array().into_iter().flatten().map(|k| st(k).to_string()).collect();
        let (odd, n, saw, pushed, phase) = {
            let b = self.b.lock();
            let narrow = !again && focus(&b, &mut keys);
            let odd: BTreeMap<String, Odd> = b.odd.iter().filter(|(k, _)| keys.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
            let saw: Vec<String> = b.looks.iter().filter(|l| l.ver == b.t.ver).flat_map(|l| l.who.clone()).collect();
            let phase = if !odd.is_empty() {
                "split"
            } else if narrow || keys.iter().all(|k| b.why.get(k).is_some_and(|w| w.r == "fail")) {
                "retry"
            } else if b.t.rounds > 0 {
                "regression"
            } else {
                ""
            };
            let n = eyes_for(&b, &keys, odd.len());
            (odd, n, saw, b.pushed, phase)
        };
        let maker = self.c.engine.kind();
        let order = who::eyes(self.app, self.j, maker, &saw, pushed).order;
        if !again {
            self.begin(Do::Look, json!({"arg": keys, "ai": n, "phase": phase}));
        }
        early::mark(&self.app.store, self.jid, early::CHECK);
        let round = self.round(&keys, &odd, order);
        if again {
            self.restore_witnesses(&round, n);
            if self.gone(round.at) {
                return None;
            }
        }
        self.sit_all(&round, n);
        if self.gone(round.at) {
            return None;
        }
        let eyes: Vec<Eye> = round.eyes.into_inner().into_values().collect();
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
        let (asked, n, ver) = (Asked::new(&b, keys), b.n, b.t.ver);
        drop(b);
        // 한 확인 안에서는 두 사람과 재시작 대조가 같은 대화 문맥을 쓴다.
        let block = self.about(&block.join("\n\n"));
        let breaker = words::say("breaker", &[]);
        // 대화 내용과 기준, 작업 폴더가 달라져도 예전 판정을 가져오지 않는다.
        let signature = if !made.snap.can_resume() {
            String::new()
        } else {
            let content = json!([block, breaker, keys, made.said, ver]);
            sha256_hex(content.to_string().as_bytes())
        };
        Round { at, asked, signature, ver, block, breaker, said: made.said, n, order: order.into(), eyes: Mutex::default(), bad: Mutex::default() }
    }

    /// 재시작 때만 파일을 다시 대조한다. 바뀐 파일이 있거나 확인 근거가 없으면 보통처럼 새로 본다.
    fn restore_witnesses(&self, r: &Round, n: i64) {
        let (saved, snap) = {
            let b = self.b.lock();
            let Some(made) = b.now() else { return };
            (b.witnesses.clone(), made.snap.clone())
        };
        if !snap.can_resume() {
            return;
        }
        let latest = snap::take(self.app, self.jid, &r.said);
        if snap != latest && !self.gone(r.at) {
            self.changed(r.at, latest);
            return;
        }
        if r.signature.is_empty() || saved.is_empty() || !latest.can_resume() || !snap.same(&latest) {
            return;
        }
        let mut eyes = r.eyes.lock();
        for (slot, v) in saved {
            if !(0..n).contains(&slot) || v["signature"] != r.signature || v["ver"] != r.ver || v["id"].as_i64() != r.at.map(|x| x.1) {
                continue;
            }
            let Some(eye) = Eye::restore(&v["eye"], &r.asked) else { continue };
            if eyes.values().any(|old| old.who == eye.who) {
                continue;
            }
            // 이어 볼 사람을 뽑을 때도 이미 해 본 엔진은 뒷순위로 둔다.
            if let Some((who, _)) = eye.who.split_once(':') {
                r.order.lock().make_contiguous().sort_by_key(|c| c.pick.engine == who);
            }
            eyes.insert(slot, eye);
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
                if r.eyes.lock().contains_key(&i) || self.gone(r.at) {
                    continue;
                }
                d.ram.lock().looks(self.jid, now()); // 막 부른 AI 가 곧 잡을 램을 미리 센다
                let one = s.spawn(move || self.sit(r, i, n));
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
    fn sit(&self, r: &Round, i: i64, n: i64) {
        while !self.gone(r.at) {
            let Some(c) = r.order.lock().pop_front() else { return };
            let out_of = r.bad.lock().iter().any(|(why, b)| *why == "login" && b.pick.engine == c.pick.engine);
            let Some((model, effort)) = route::eased(self.app, &c.engine, &c.pick.model).filter(|_| !out_of) else { continue };
            let at = trial::place(self.jid).join(i.to_string());
            let _ = write_file(&at.join("결과.md"), r.said.as_bytes());
            let mut text = r.block.replace("{box}", &at.to_string_lossy());
            if i > 0 {
                text.push_str("\n\n");
                text.push_str(&r.breaker);
            }
            let ask = trial::Ask { by: &c, model: &model, effort: &effort, at: &at, text, times: 2.0 };
            let (out, ran) = trial::sit(self.app, self.j, ask);
            if out.ok() {
                let mut eye = look::read(&out.text, &r.asked, ran);
                eye.pics = look::photos(&at, &r.asked).into_iter().filter_map(|(k, p)| Some((k, snap::shot(self.jid, r.n, i, &p)?))).collect();
                eye.who = format!("{}:{model}/{}.{i}", c.pick.engine, r.n);
                eye.label = trial::name(&Choice { pick: route::Pick { model, ..c.pick.clone() }, engine: c.engine.clone() });
                if n > 1 && !r.signature.is_empty() && !self.gone(r.at) {
                    if let Some(receipt) = eye.receipt() {
                        self.done(r.at, "witness", json!({"slot": i, "signature": r.signature, "ver": r.ver, "eye": receipt}));
                    }
                }
                r.eyes.lock().insert(i, eye);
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
        let unresolved = count("unsure") + count("wrong");
        let failed = count("fail");
        let said = if unresolved > 0 {
            let (who, left) = (ga(&names.join(" · ")), unresolved + odd);
            match (ok, failed) {
                (0, 0) => format!("{who} 살펴봤지만 {left}개는 아직 확인하지 못했어요."),
                (0, _) => format!("{who} 확인한 결과예요. {failed}개는 고치고 {left}개는 더 확인할게요."),
                (_, 0) => format!("{who} 확인한 결과예요. {ok}개 통과 · {left}개는 더 확인이 필요해요."),
                _ => format!("{who} 확인한 결과예요. {ok}개 통과 · {failed}개 수정 · {left}개는 더 확인이 필요해요."),
            }
        } else {
            format!(
                "{} 기준 {}개를 직접 해 봤어요: {ok}개 통과{}{}.",
                ga(&names.join(" · ")),
                keys.len(),
                more(count("fail"), "고쳐요"),
                more(odd, "판정이 갈려 한 번 더 봐요")
            )
        };
        self.app.store.note_quiet(self.jid, &said);
    }
}

/// 같은 일부 항목에서 또 막히면 그 부분부터 본다. 새 기준이나 이견은 먼저 생략하지 않는다.
/// 여기서 통과해도 thin 에 옛 판의 증거와 한 명만 살핀 항목이 남아, 지금 판 전체 확인을 거쳐야 끝난다.
fn focus(b: &Book, keys: &mut Vec<String>) -> bool {
    if b.t.rounds < 2 || keys.len() < 4 || !b.odd.is_empty() || b.t.passed.is_some() {
        return false;
    }
    let mut bad = Vec::new();
    for k in keys.iter() {
        let Some(c) = b.t.crits.get(k) else { return false };
        match c.claim {
            None if b.why.get(k).is_some_and(|w| w.r == "fail") => bad.push(k.clone()),
            Some(Claim::Pass) if c.ver != Some(b.t.ver) => {}
            _ => return false,
        }
    }
    if bad.is_empty() || bad.len() * 2 > keys.len() {
        return false;
    }
    *keys = bad;
    true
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

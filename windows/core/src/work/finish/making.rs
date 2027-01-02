//! 완주의 만드는 쪽: 만들기, 고치기, 다듬기, 합치기와 그 대화가 멈췄을 때 할 일(server/finish.py 의 Run 가운데).
use super::run::{Run, Way};
use super::snap::{self, Snap};
use super::table::Do;
use super::trouble::trouble;
use super::{who, words};
use crate::engines::{self, Fail};
use crate::prelude::*;
use crate::result::lines;
use crate::work::choose::Choice;
use crate::work::early;
use crate::work::handoff::{self, Broken};
use crate::work::hold::Why;
use crate::work::turn::{Before, Took};
use crate::{models, route};

/// 다른 AI 에게 넘긴 까닭: 이름, 화면의 말, 탈의 갈래
const WHO: [(&str, &str, Fail); 3] =
    [("stuck", "고쳐도 나아지지 않아", Fail::Other), ("crash", "답 없이 멈춰", Fail::Down), ("limit", "한도에 도달해", Fail::Limit)];
/// 다른 길로 할 때 보여 주는 지난 고침의 수
const TRIES: usize = 4;

fn listed(rows: &[String]) -> String {
    rows.iter().map(|r| format!("- {r}")).collect::<Vec<_>>().join("\n")
}

fn keys(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(|k| st(k).to_string()).collect()
}

impl Run<'_> {
    // ---- 시키기
    /// 만드는 대화에 한 번 시킨다. 이 대화가 아직 일을 모르면 일 전체를 앞에 붙인다.
    pub fn ask(&mut self, text: &str, again: bool) -> Took {
        self.request(text, again, false)
    }
    pub(super) fn request(&mut self, text: &str, again: bool, report: bool) -> Took {
        let s = &self.app.store;
        let mut said = text.to_string();
        if let Some(what) = self.circle.take() {
            said = format!("{}\n\n{said}", words::say("circle", &[("what", &what)]));
        } else if again && (self.entry.is_none() || self.sid.is_some()) {
            said = format!("{}\n\n{said}", words::say("again", &[]));
        }
        if let Some(entry) = &self.entry {
            said = format!("{entry}\n\n{said}");
            if self.sid.is_none() {
                s.update_job_quiet(self.jid, json!({"session_id": null})); // 앞선 AI 의 대화 번호로 이으려 하지 않게
            }
        }
        let pick = &self.c.pick;
        let up = self.b.lock().up;
        let (model, effort) = if up { route::harder(&self.c.engine, &pick.model, pick.sent()) } else { (pick.model.clone(), pick.sent().into()) };
        let kind = if self.sid.is_some() { "followup" } else { "work" };
        let took = self.call.go_as(said, self.sid.clone(), kind, (&model, &effort), report);
        self.unask();
        self.sid = s.job(self.jid).and_then(|j| j.os("session_id").map(String::from)).or(self.sid.take());
        if self.sid.is_some() {
            self.entry = None;
        }
        took
    }

    /// 도구를 쓰려고 묻다가 끊긴 카드를 거둔다. 답을 기다리는 AI 가 이제 없다.
    pub fn unask(&self) {
        for a in self.app.store.q("SELECT id FROM asks WHERE job_id=? AND status='pending' AND blocking=1 AND tool_name IS NOT NULL", [self.jid]) {
            self.app.store.expire_ask(a.i("id"));
        }
    }

    /// 만드는 대화에 시키고, 나온 것을 새 판으로 담는다. 바뀐 것이 없으면 같은 판이다. touched 는 옛 증거를 버릴 기준(null 이면 모두).
    fn work(&mut self, text: &str, again: bool, touched: Value) -> Option<Way> {
        let at = self.at();
        let took = self.ask(text, again);
        if self.gone(at) {
            return None;
        }
        let raw = took.out.text.trim().to_string();
        if !took.out.ok() || raw.is_empty() {
            return self.failed(at, took);
        }
        let now = snap::take(self.app, self.jid, &raw);
        // 결과가 파일이면 하면서 한 말은 빼고 마지막 말만 보인다
        let last = Some(took.last()).filter(|l| !l.is_empty() && !now.bare() && raw.ends_with(l));
        let said = words::plain(lines::reported(last.unwrap_or(&raw)));
        let told = lines::is_said(&raw);
        let (e, same) = {
            let b = self.b.lock();
            let nos = b.numbers();
            let old = b.now().filter(|o| o.snap.same(&now) && (words::untouched(&raw) || said == o.said));
            let ver = if old.is_some() { b.t.ver } else { b.made.keys().max().copied().unwrap_or(0) + 1 };
            let (kept, marked) = old.map_or((said.as_str(), told), |o| (o.said.as_str(), o.told));
            let wrong: Vec<&String> = words::wrong(&raw).iter().filter_map(|n| nos.get(n)).collect();
            (json!({"ver": ver, "touched": touched, "snap": now, "said": kept, "told": marked, "did": words::first(&said), "wrong": wrong}), old.is_some())
        };
        self.done(at, "done", e);
        if !same {
            self.early(&format!("요약: {}\n\n{}", words::first(&said), words::marked(&said, told)));
        }
        None
    }

    // ---- 멈췄을 때
    /// 만드는 AI 가 끝까지 못 갔다. 까닭마다 할 일이 다르다.
    fn failed(&mut self, at: Option<(i64, i64)>, took: Took) -> Option<Way> {
        let (app, e) = (self.app, &self.c.engine);
        let moved = self.b.lock().t.ai;
        let kind = trouble(&took.out, took.silent.is_some() || took.circle.is_some());
        self.circle.clone_from(&took.circle);
        if kind == "lost" && self.sid.is_some() {
            self.add(json!({"t": "hold", "why": "restart"}));
            return Some(self.move_on("same", "crash")); // 고장이 아니다: 지금까지 한 것을 넘김 파일로 받아 새 대화로 잇는다
        }
        let mut until = None;
        if kind == "limit" {
            engines::limited(app, e.as_ref(), &self.c.pick.model, &took.out);
            until = route::asleep(app, &route::Want::of_job(app, self.j)).or_else(|| engines::resting(app, e.name()));
        }
        self.done(at, "fault", json!({"kind": if kind == "lost" { "crash" } else { kind }, "until": until}));
        let (hold, ai) = {
            let b = self.b.lock();
            (b.t.hold.as_ref().map(|h| h.why.clone()), b.t.ai)
        };
        let why = hold.as_deref().unwrap_or("");
        let other = || self.more && !who::others(app, self.j, e.name()).is_empty();
        if why == "limit" && route::able(app, e) || ["limit", "login"].contains(&why) && other() {
            return Some(Way::Took(Box::new(took))); // 같은 AI 의 다른 센 모델이나 다른 AI 로: 보통 일과 같은 길이다
        }
        if hold.is_some() || kind == "net" {
            return Some(self.park(None));
        }
        (ai > moved).then(|| self.move_on("ai", "crash"))
    }

    /// 이 대화로는 더 나아가지 못한다. "ai" 는 다른 AI 에게, 없거나 "way" 면 같은 AI 의 새 대화로 노력을 올려서, "same" 은 그대로. 지금까지 한 것은 넘김 파일로 전한다.
    fn move_on(&self, way: &str, why: &'static str) -> Way {
        let (app, pick, e) = (self.app, &self.c.pick, &self.c.engine);
        let to_other = way == "ai" && self.more && !who::others(app, self.j, e.name()).is_empty();
        let said = self.b.lock().now().map(|m| m.said.clone()).unwrap_or_default();
        handoff::leave(app, self.jid, &Broken { label: &pick.label, model: &pick.model, fail: why, err: "", text: &said, dead: self.sid.as_deref() });
        app.store.update_job_quiet(self.jid, json!({"session_id": null, "followup": null}));
        if to_other {
            let (_, words, fail) = WHO.iter().find(|w| w.0 == why).unwrap_or(&WHO[1]);
            return Way::Other(Before { label: pick.label.clone(), fail: *fail, why: words });
        }
        let mut next = Choice::clone(self.c);
        if way != "same" {
            // 넘길 AI 가 없으면 이 AI 의 더 센 모델로
            let up = if way == "ai" && !self.j.b("want") { route::stronger(e, &pick.model) } else { None };
            next.pick.model = up.unwrap_or_else(|| route::with_effort(e, &pick.model, "xhigh"));
            next.pick.model_label = models::label(&pick.engine, &next.pick.model);
        }
        Way::Same(Box::new(next))
    }

    /// 대화에 남겨 둘 몫까지 왔으면 다른 AI 에게 넘기거나 새로 찰 때까지 쉰다. 사용자가 이어서 하기를 눌렀으면 끝까지 쓴다.
    fn share(&self) -> Option<Way> {
        let until = who::over(self.app, &self.c.engine).filter(|_| !self.b.lock().pushed)?;
        if self.more && who::others(self.app, self.j, self.c.engine.name()).iter().any(|c| who::over(self.app, &c.engine).is_none()) {
            return Some(self.move_on("ai", "limit"));
        }
        self.add(json!({"t": "hold", "why": "limit", "until": until}));
        Some(self.park(Some(Why::Share)))
    }

    // ---- 할 일
    pub fn make(&mut self, again: bool) -> Option<Way> {
        if !again {
            self.begin(Do::Make, json!({}));
        }
        let text = words::say("make", &[("crits", &words::crits(&self.b.lock(), None, false))]);
        self.work(&text, again, Value::Null)
    }

    pub fn plan(&mut self, again: bool) -> Option<Way> {
        if !again {
            self.begin(Do::Plan, json!({}));
        }
        let at = self.at();
        let says = self.b.lock().t.says;
        let fits = |r: &Self| r.found["says"] == says;
        self.hear(f64::MAX);
        if !fits(self) && !self.halted() {
            self.find(); // 아직 안 찾았거나, 찾는 사이에 말씀이 더해졌다
            self.hear(f64::MAX);
        }
        if !self.gone(at) && fits(self) {
            self.done(at, "done", self.found.clone());
        }
        None
    }

    pub fn fix(&mut self, arg: &Value, again: bool) -> Option<Way> {
        let (bad, way, ver) = (keys(&arg[0]), st(&arg[1]).to_string(), int(&arg[2]));
        if !again {
            if let Some(out) = self.share() {
                return Some(out);
            }
            if way != "same" && self.b.lock().t.makers.contains(&self.who) {
                return Some(self.move_on(&way, "stuck"));
            }
            let notes = {
                let b = self.b.lock();
                if way == "same" && !b.t.polished && !b.unheard(&bad) {
                    b.better.len()
                } else {
                    0
                }
            };
            let undone = self.restore(ver);
            self.begin(Do::Fix, json!({"arg": arg, "up": way != "same", "undone": undone, "notes": notes}));
            self.app.store.mark_job(self.jid, "fix", None);
        }
        let new = self.b.lock().unheard(&bad);
        if !new {
            // 새 말씀을 하는 동안은 앞 차례의 결과를 "고치는 중"으로 보이지 않는다
            early::mark(&self.app.store, self.jid, early::FIX);
        }
        let text = self.fix_text(&bad, &way, new);
        self.work(&text, again, json!([]))
    }

    fn fix_text(&self, bad: &[String], way: &str, new: bool) -> String {
        let b = self.b.lock();
        let all = words::crits(&b, None, false);
        let mut text = if new { words::say("words", &[("crits", &all)]) } else { words::say("fix", &[("bad", &words::crits(&b, Some(bad), true))]) };
        if !new && b.also {
            text += &format!("\n{}", words::say("also", &[("notes", &listed(&b.better))]));
        }
        if way != "same" {
            let tries = &b.tries[b.tries.len().saturating_sub(TRIES)..];
            text = format!("{}\n\n{text}", words::say("way", &[("n", &b.t.stall.to_string()), ("tries", &listed(tries))]));
        }
        if self.entry.is_some() && self.sid.is_none() && !new {
            text = format!("[끝났다고 볼 기준]\n{all}\n\n{text}");
        }
        if b.undone {
            text = format!("{}\n\n{text}", words::say("undone", &[]));
        }
        text
    }

    pub fn polish(&mut self, n: &Value, again: bool) -> Option<Way> {
        if !again {
            if let Some(out) = self.share() {
                return Some(out);
            }
            self.begin(Do::Polish, json!({"arg": n}));
        }
        let text = words::say("polish", &[("notes", &self.better())]);
        self.work(&text, again, json!([]))
    }

    pub fn merge(&mut self, again: bool) -> Option<Way> {
        self.work(&words::say("merge", &[]), again, json!([]))
    }

    /// 고치면 나아질 것들.
    pub fn better(&self) -> String {
        listed(&self.b.lock().better)
    }

    /// 파일을 그 판으로 되돌린다. 되돌렸으면 true.
    pub fn restore(&self, ver: i64) -> bool {
        let (want, last): (Snap, Option<Snap>) = {
            let b = self.b.lock();
            let Some(made) = b.made.get(&ver).filter(|_| b.disk != Some(ver)) else { return false };
            (made.snap.clone(), b.disk.and_then(|v| b.made.get(&v)).map(|m| m.snap.clone()))
        };
        let now = snap::take(self.app, self.jid, "");
        let left = snap::put_back(self.app, self.jid, &want, &now, last.as_ref());
        self.add(json!({"t": "put", "ver": ver}));
        if !left.is_empty() {
            let names = left.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            self.app.store.note_quiet(self.jid, &format!("앞선 판으로 되돌리지 못한 것이 있어요: {names}"));
        }
        true
    }
}

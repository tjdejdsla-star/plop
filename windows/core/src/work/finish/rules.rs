//! 완주가 다음에 할 일을 고르는 순수 계산(server/loop.py).
//! 기록(한 줄 = JSON 하나)만 보고 표를 만들고, 표만 보고 다음 할 일 하나를 고른다. 시계, 파일, AI 를 부르지 않아
//! 어디서 끊겨도 같은 기록이면 늘 같은 답이 나온다. 기록과 답의 짝(cases.json)은 지금 plop 의 본체와 같은 것을 쓴다.
use super::table::{score, Claim, Crit, Do, Hold, Next, Step, Table};
use crate::util::*;
use serde_json::Value;
use std::collections::BTreeSet;

/// 잠깐 끊김: 같은 단계를 다시 하는 간격(초)
const WAITS: [i64; 3] = [30, 120, 600];
/// 저절로 이어 했는데 한 걸음도 못 가고 또 막히면 이렇게 늘려 기다린다(초). 다 쓰면 사용자에게
const LONG: [i64; 5] = [600, 1800, 3600, 7200, 14400];
/// 같은 단계가 까닭 없이 이만큼 죽으면 다른 AI, 한 번 더 죽으면 멈춤
const CRASH: i64 = 2;

/// 풀리면 저절로 이어 하는 멈춤
const AUTO: [&str; 2] = ["limit", "net"];
/// 사용자가 하실 일. 해결되면 저절로 이어 한다
const ASK: [&str; 5] = ["login", "disk", "pay", "denied", "folder"];
/// 사용자가 눌러야만 다시 움직인다
pub const ONLY_YOU: [&str; 3] = ["user", "still", "broken"];

/// [["1","eye"], …]
fn pairs(v: &Value) -> impl Iterator<Item = (&str, &str)> {
    v.as_array().into_iter().flatten().map(|p| (st(&p[0]), st(&p[1])))
}

fn words(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

impl Table {
    fn stop(&mut self, why: &str, until: Option<f64>) {
        // 이어 해도 자꾸 그 자리: 혼자 돌지 않고 사용자에게
        let stuck = (AUTO.contains(&why) || ASK.contains(&why)) && self.idle >= LONG.len() as i64;
        let (why, until) = if stuck { ("still", None) } else { (why, until) };
        let wait = (AUTO.contains(&why) && until.is_none()).then(|| LONG[self.idle as usize]);
        self.hold = Some(Hold { why: why.into(), until, wait });
        self.gen += 1; // 앞서 돌던 것의 답은 이제 받지 않는다
        (self.nets, self.dead) = (0, 0);
    }

    /// 하던 단계를 버린다. 늦게 온 답도 받지 않는다.
    fn drop_step(&mut self) {
        self.step = None;
        self.gen += 1;
    }

    /// 단계의 결과가 지금 하는 단계의 것인가. 멈춘 뒤 늦게 온 답과 겹쳐 온 답은 버린다.
    pub fn waits_for(&self, e: &Value) -> bool {
        self.step.as_ref().is_some_and(|s| int(&e["gen"]) == self.gen && int(&e["id"]) == s.id)
    }

    /// 기록 한 줄을 표에 더한다.
    pub fn apply(&mut self, e: &Value) {
        match st(&e["t"]) {
            "plan" => {
                self.crits = pairs(&e["crits"]).map(|(k, kind)| (k.into(), Crit::new(kind))).collect();
                self.full = truthy(&e["full"]);
            }
            // 만드는 사이 다른 AI 가 찾은 빠진 기준. 그사이 말씀이 바뀌었으면 버린다
            "more" if !self.full && int(&e["says"]) == self.says => self.add(&e["add"]),
            "have" => {
                self.ver = int(&e["ver"]);
                self.makers = e["who"].as_str().map(String::from).into_iter().collect();
            }
            // 이미 멈춰 있으면 사용자의 멈춤만 덮는다
            "hold" if self.end.is_none() && (self.hold.is_none() || e["why"] == "user") => self.stop(st(&e["why"]), e["until"].as_f64()),
            "go" => self.go(e),
            "say" => self.say(e),
            "open" => self.end = None, // 끝난 것을 원본에 합치려다 막혔다: 표는 그대로 두고 다시 이어 간다
            "enough" if self.end.is_none() && !self.is_step(Do::Send) => {
                if self.best.is_some() {
                    self.return_to_best();
                }
                self.drop_step();
                (self.hold, self.end) = (None, Some("enough".into()));
            }
            "changed" if self.waits_for(e) => self.file_changed(e),
            "final" if self.end.as_deref() == Some("enough") && e["snap"].is_object() => self.file_changed(e),
            "back" => self.back(int(&e["ver"])),
            "sent" => {
                self.step = None;
                let key = st(&e["key"]);
                if truthy(&e["ok"]) {
                    self.sends.insert(key.into(), true);
                } else {
                    self.sends.remove(key);
                }
            }
            "begin" => self.begin(e),
            "fault" | "done" if self.waits_for(e) => self.came(e),
            _ => {}
        }
    }

    fn file_changed(&mut self, e: &Value) {
        // 외부에서 고친 파일에는 이전 판의 근거와 복원 지점을 쓰지 않는다.
        // 이미 보낸 것과 남은 작업 한도는 그대로 둔다.
        self.drop_step();
        (self.best, self.passed, self.notes) = (None, None, 0);
        self.made(Do::Merge, e);
    }

    fn add(&mut self, add: &Value) {
        for (k, kind) in pairs(add) {
            self.crits.entry(k.into()).or_insert_with(|| Crit::new(kind));
        }
        self.full = true;
    }

    /// 이어 하기. 사용자가 멈춘 것은 사용자만 다시 움직이고, 저절로 이어 하기는 그 까닭이 풀렸을 때만 한다.
    fn go(&mut self, e: &Value) {
        let (by_you, why) = (e["by"] == "user", st(&e["why"]));
        let Some(held) = self.hold.as_ref().map(|h| h.why.clone()).filter(|h| by_you || (h == why && !ONLY_YOU.contains(&why))) else { return };
        let waited = AUTO.contains(&held.as_str()) || ASK.contains(&held.as_str());
        self.idle = if by_you { 0 } else { self.idle + i64::from(waited) };
        self.nets = if by_you || held != "net" { 0 } else { WAITS.len() as i64 }; // 한 번 길게 쉬었으면 다음은 딱 한 번만 불러 본다
        self.hold = None;
        self.gen += 1;
        if let Some(s) = self.step.as_mut().filter(|s| s.job != Do::Send) {
            s.gen = self.gen; // 멈출 때 하던 단계를 이번 세대로 다시 잡는다
            self.calls += s.cost();
        }
        // 그사이 바깥이 바뀌었으면 앞선 판의 증거도 함께 낡은 것이 된다
        let old = [&mut self.best, &mut self.passed].into_iter().flatten().map(|s| &mut s.crits);
        for crits in std::iter::once(&mut self.crits).chain(old) {
            for k in words(&e["touched"]) {
                if let Some(c) = crits.get_mut(k).filter(|c| c.is(Claim::Pass)) {
                    c.set(Some(if c.kind == "human" { Claim::Human } else { Claim::Pass }), None);
                }
            }
        }
    }

    /// 더하거나 바꾼 말씀, 또는 "이건 좋아요"(ok). 끝난 뒤에 하셔도 거기서 이어 간다.
    fn say(&mut self, e: &Value) {
        let add: Vec<(&str, &str)> = pairs(&e["add"]).collect();
        self.crits.extend(add.iter().map(|(k, kind)| (k.to_string(), Crit::new(kind))));
        let dropped = words(&e["drop"]).filter(|k| self.crits.remove(*k).is_some()).count();
        let ver = self.ver;
        for k in words(&e["ok"]) {
            if let Some(c) = self.crits.get_mut(k) {
                *c = Crit { kind: "human".into(), claim: Some(Claim::Pass), ver: Some(ver), by: ["user".to_string()].into(), unsure: c.unsure };
            }
        }
        if truthy(&e["ok"]) && add.is_empty() && dropped == 0 {
            // 좋다고만 하셨으면 새로 다듬거나 다시 보지 않는다. 남은 것이 없어졌으면 완주다
            if self.end.is_some() && self.crits.values().all(|c| c.is(Claim::Pass)) {
                self.end = Some("finish".into());
            }
            return;
        }
        self.end = None;
        if truthy(&e["undone"]) && ver > 0 {
            // 아직 안 한 것이 뻔한 말씀: 확인하느라 돌지 않고 바로 만드는 AI 에게
            // 당사자가 안 된다고 한 한 항목은 바로 고친다. 새 판도 그 사람이 확인한다.
            for (k, _) in add.iter().filter(|(k, kind)| *kind != "human" || e["repair"] == *k) {
                if let Some(c) = self.crits.get_mut(*k) {
                    (c.claim, c.ver) = (Some(Claim::Fail), Some(ver));
                }
            }
        }
        if truthy(&e["cut"]) && self.step.is_some() && !self.is_step(Do::Send) {
            self.drop_step(); // 하던 것이 쓸모없어졌으면 그 자리에서 끊는다
            (self.nets, self.dead) = (0, 0);
        }
        (self.best, self.passed, self.checked) = (None, None, None);
        (self.stall, self.rounds, self.calls, self.idle, self.notes, self.polished) = (0, 0, 0, 0, 0, false);
        self.says += 1;
    }

    /// 앞선 판으로 되돌림: 그 판의 증거가 그대로 살아 있다.
    fn back(&mut self, ver: i64) {
        let hit = [&self.passed, &self.best].into_iter().flatten().find(|s| s.ver == ver).cloned();
        if let Some(snap) = hit {
            self.return_to(&snap);
        }
        if self.polished {
            self.notes = 0;
        }
    }

    fn begin(&mut self, e: &Value) {
        let Some(job) = Do::of(st(&e["do"])) else { return };
        self.n += 1;
        let step = Step { id: self.n, job, gen: self.gen, ai: e["ai"].as_i64().unwrap_or(1), again: None };
        self.calls += step.cost();
        self.step = Some(step);
        if matches!(job, Do::Fix | Do::Stuck) {
            self.return_to_best();
        }
        match job {
            Do::Fix => {
                self.rounds += 1;
                self.polished |= truthy(&e["notes"]); // 고치면서 더 나아질 것까지 함께 맡겼으면 따로 다듬지 않는다
            }
            Do::Polish => (self.polished, self.passed) = (true, Some(self.snap())),
            Do::Merge => self.passed = None, // 바탕이 달라졌다: 다시 둘이 본다
            Do::Send => drop(self.sends.entry(st(&e["key"]).into()).or_insert(false)),
            _ => {}
        }
        if let Some(who) = e["who"].as_str().filter(|w| job.works() && !w.is_empty()) {
            self.makers.insert(who.into());
        }
    }

    /// 하던 단계의 결과.
    fn came(&mut self, e: &Value) {
        let Some(job) = self.step.as_ref().map(|s| s.job) else { return };
        if e["t"] == "fault" || (job == Do::Make && int(&e["ver"]) == 0) {
            return self.fault(e); // 빈손으로 끝났다고 한 것도 탈로 센다
        }
        (self.nets, self.dead, self.idle) = (0, 0, 0);
        self.step = None;
        match job {
            Do::Plan => self.add(&e["add"]),
            _ if job.works() => self.made(job, e),
            Do::Run | Do::Look => self.looked(job, e),
            Do::Send => drop(self.sends.insert(st(&e["key"]).into(), true)),
            // 끝맺기 직전에 표를 한 번 더 본다. 그사이 달라졌으면 끝맺지 않는다
            _ if matches!(self.next(&[]), Next::Do(now, _) if now == job) => self.end = Some(job.name().into()),
            _ => {}
        }
    }

    fn fault(&mut self, e: &Value) {
        let kind = st(&e["kind"]);
        let again = if kind == "net" && self.nets < WAITS.len() as i64 {
            self.nets += 1; // 짧게 쉬고 같은 단계를 다시
            WAITS[self.nets as usize - 1]
        } else if AUTO.contains(&kind) || ASK.contains(&kind) {
            return self.stop(kind, e["until"].as_f64());
        } else {
            // 꺼짐, 조용함, 처음 보는 오류. plop 까지 함께 꺼졌으면 다시 켜질 때 이 줄을 적는다
            self.dead += 1;
            if self.dead > CRASH {
                return self.stop("broken", None);
            }
            self.ai += i64::from(self.dead == CRASH);
            0
        };
        if let Some(s) = &mut self.step {
            s.again = Some(again);
            self.calls += s.cost();
        }
    }

    /// 결과물을 바꾸는 단계가 끝났다.
    fn made(&mut self, job: Do, e: &Value) {
        for k in words(&e["wrong"]) {
            // "이 기준은 틀렸어요": 다른 AI 가 보고 맞다고 하면 사람 몫이 된다
            if let Some(c) = self.crits.get_mut(k).filter(|c| c.is(Claim::Fail)) {
                c.set(None, None);
            }
        }
        let ver = int(&e["ver"]);
        if ver == self.ver {
            self.stall += i64::from(job == Do::Fix); // 고친 것이 없다: 확인하느라 시간을 쓰지 않고, 나아지지 않은 것으로 센다
            return;
        }
        (self.ver, self.checked) = (ver, None);
        let hit: Option<Vec<&str>> = e["touched"].is_array().then(|| words(&e["touched"]).collect());
        for (k, c) in &mut self.crits {
            let touched = hit.as_ref().is_none_or(|h| h.contains(&k.as_str())) || c.is(Claim::Fail);
            if touched {
                c.unsure = 0
            }
            if c.kind == "human" {
                if touched {
                    c.set(Some(Claim::Human), None);
                } else if c.is(Claim::Pass) {
                    c.ver = Some(ver);
                }
            } else if touched && !c.is(Claim::Human) {
                c.set(None, None);
            }
        }
    }

    /// 기준마다 직접 해 본 판정이 왔다.
    fn looked(&mut self, job: Do, e: &Value) {
        let who: Vec<&str> = words(&e["who"]).filter(|w| !self.makers.contains(*w)).collect(); // 만든 대화의 판정은 세지 않는다
        if job == Do::Look && who.is_empty() {
            return;
        }
        for (k, got) in e["got"].as_object().into_iter().flatten() {
            let Some(c) = self.crits.get_mut(k).filter(|c| !c.is(Claim::Human)) else { continue };
            match st(got) {
                "unsure" => {
                    // 볼 길이 없었다: 다른 AI 가 한 번 더, 그래도면 사람 몫
                    let tried = words(&e["eyes"][k]).filter(|w| who.contains(w)).collect::<BTreeSet<_>>();
                    c.unsure += if tried.len() >= 2 { 2 } else { 1 };
                    c.set((c.unsure >= 2).then_some(Claim::Human), None);
                }
                "wrong" => c.set(Some(Claim::Human), None),
                "pass" => {
                    let old = if c.is(Claim::Pass) && c.ver == Some(self.ver) { std::mem::take(&mut c.by) } else { BTreeSet::new() };
                    c.set(Some(Claim::Pass), Some(self.ver));
                    // 함께 보았어도 이 기준을 통과라고 한 대화만
                    let eyes: Vec<&str> = match &e["eyes"][k] {
                        Value::Array(_) => words(&e["eyes"][k]).filter(|w| !self.makers.contains(*w)).collect(),
                        _ => who.clone(),
                    };
                    c.by = old.into_iter().chain(eyes.into_iter().map(String::from)).collect();
                }
                _ => c.set(Some(Claim::Fail), Some(self.ver)),
            }
        }
        self.notes = self.notes.max(int(&e["notes"]));
        if self.crits.values().all(|c| c.claim.is_some()) {
            self.record();
        }
    }

    /// 이 판을 다 보았다: 최고 기록과 견준다.
    fn record(&mut self) {
        let same = self.best.as_ref().is_some_and(|b| b.ver == self.ver);
        if self.checked == Some(self.ver) {
            if same {
                self.best = Some(self.snap()); // 마지막에 다시 보다 틀린 것이 나왔다: 기록을 바로잡는다
            }
            return;
        }
        self.checked = Some(self.ver);
        let better = self.best.as_ref().is_none_or(|b| score(&self.crits, &self.crits) > score(&b.crits, &self.crits));
        if better {
            (self.best, self.stall) = (Some(self.snap()), 0);
        } else if !same {
            self.stall += 1;
        }
    }
}

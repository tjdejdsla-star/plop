//! 분배표: 일 하나를 어떤 모델과 노력으로 시작하고, 언제 올리고 내릴지(server/alloc.py).
//! 단계(steps)는 cards.json 의 engines.<종류>.alloc 에 있다. 그 파일만 바꾸면 기준이 바뀐다.
//! 여기는 계산만 한다. 시계와 저장소는 learn.rs 가 본다.
use super::need::Need;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::HashMap;

/// 다시 하게 만든 결과 / 뚜렷이 좋았던 결과
const BAD: [&str; 4] = ["redo", "fix", "failed", "down"];
const GOOD: [&str; 2] = ["pass", "up"];

// ---------------------------------------------------------------- 한도 빠르기
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum State {
    #[default]
    Ok,
    Tight,
    Crit,
    /// 거의 다 썼다
    Reserve,
}

/// 가장 빠듯한 한도 창.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pace {
    pub state: State,
    pub pct: i64,
    pub name: String,
    /// 이 빠르기로 버틸 시간 / 풀릴 때까지 남은 시간. 1 이상이면 넉넉하다
    pub ratio: f64,
}

/// 한도 창 하나.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub name: &'static str,
    pub pct: f64,
    /// 풀리는 때
    pub reset: f64,
    /// 창 길이(초)
    pub span: f64,
    /// 최근 몇 시간의 빠르기(%/시간)
    pub recent: Option<f64>,
}

pub fn pace(windows: &[Window], now: f64, save: &str) -> Pace {
    let mut worst = Pace::default();
    if save == "quality" {
        return worst;
    }
    let (crit, tight) = if save == "save" { (0.65, 1.3) } else { (0.5, 1.0) };
    for w in windows {
        let left = w.reset - now;
        if left <= 0.0 || w.span <= 0.0 {
            continue;
        }
        let passed = (w.span - left).max(60.0);
        // 창 초반에는 잰 값이 들쭉날쭉해 고른 빠르기 쪽으로 기운다
        let k = ((passed / w.span).min(1.0) / 0.25).min(1.0);
        let mut rate = k * w.pct / passed + (1.0 - k) * 100.0 / w.span;
        if let Some(r) = w.recent.filter(|r| *r >= 0.0) {
            rate = 0.5 * rate + 0.5 * r / 3600.0;
        }
        let ratio = (100.0 - w.pct) / rate.max(1e-9) / left;
        let state = match () {
            _ if w.pct >= 92.0 => State::Reserve,
            _ if w.pct < 8.0 && w.recent.unwrap_or(0.0) == 0.0 => State::Ok,
            _ if ratio < crit => State::Crit,
            _ if ratio < tight => State::Tight,
            _ => State::Ok,
        };
        if state > worst.state || (state == worst.state && state != State::Ok && ratio < worst.ratio) {
            worst = Pace { state, pct: w.pct.round() as i64, name: w.name.into(), ratio };
        }
    }
    worst
}

/// AI 를 고를 때 깎는 점수. 뚜렷이 더 잘하는 일은 남도록 능력 한 칸(0.25)보다 작게 깎는다.
/// 바로 답해야 하는 자리(대화, 나누기)는 거의 다 쓸 때까지 깎지 않는다.
pub fn pace_penalty(p: &Pace, waiting: bool, hard: bool) -> f64 {
    match p.state {
        _ if waiting => (p.state == State::Reserve && p.pct >= 97) as i64 as f64,
        State::Reserve => 1.6,
        State::Crit => 0.2,
        State::Tight if !hard => 0.2,
        _ => 0.0,
    }
}

/// 한도 사정 한마디("이번 주 한도를 빠르게 쓰고 있어(21%)").
pub fn pace_text(p: &Pace) -> String {
    let head = if p.name.is_empty() { "한도".to_string() } else { format!("{} 한도", p.name) };
    match p.state {
        State::Ok => String::new(),
        State::Reserve => format!("{head}를 거의 다 써서({}%)", p.pct),
        State::Crit => format!("{head}를 아주 빠르게 쓰고 있어({}%)", p.pct),
        State::Tight => format!("{head}를 빠르게 쓰고 있어({}%)", p.pct),
    }
}

// ---------------------------------------------------------------- 지난 결과
/// 끝난 일 하나의 모습과 결과.
#[derive(Clone, Debug, Default)]
pub struct Past {
    /// AI 종류
    pub kind: String,
    pub need: String,
    pub feel: bool,
    pub level: i64,
    pub step: usize,
    pub marks: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub n: i64,
    pub bad: i64,
}

/// (AI 종류, 일의 종류, 손맛, 난이도, 단계) → 결과. 일의 종류와 손맛을 뭉친 줄도 함께 둔다.
type Key = (String, Option<String>, Option<bool>, i64, usize);
#[derive(Clone, Debug, Default)]
pub struct History(HashMap<Key, Tally>);

impl History {
    pub fn of(past: &[Past]) -> History {
        let mut h = HashMap::<Key, Tally>::new();
        for p in past.iter().filter(|p| !p.marks.is_empty()) {
            let bad = p.marks.iter().any(|m| BAD.contains(&m.as_str()));
            let need = Some(p.need.clone());
            for (n, f) in [(need.clone(), Some(p.feel)), (need, None), (None, None)] {
                let t = h.entry((p.kind.clone(), n, f, p.level, p.step)).or_default();
                t.n += 1;
                t.bad += bad as i64;
            }
        }
        History(h)
    }

    /// 가장 잘게 나눈 줄부터, 기록이 넉넉한 줄을 찾는다.
    fn look(&self, kind: &str, r: &Need, level: i64, step: usize) -> Option<Tally> {
        let need = Some(r.kind.clone());
        [(need.clone(), Some(r.feel), 4), (need, None, 4), (None, None, 8)]
            .into_iter()
            .find_map(|(n, f, enough)| self.0.get(&(kind.to_string(), n, f, level, step)).filter(|t| t.n >= enough).copied())
    }

    /// 한 단계 올릴지(+1) 내릴지(-1). can_down 은 아껴야 할 때만.
    fn advise(&self, kind: &str, r: &Need, level: i64, step: usize, can_down: bool) -> (i64, Tally) {
        let share = |t: Tally| t.bad as f64 / t.n as f64;
        let cur = self.look(kind, r, level, step);
        if let Some(t) = cur.filter(|t| share(*t) >= 0.4) {
            return (1, t);
        }
        if can_down && step > 0 {
            if let Some(low) = self.look(kind, r, level, step - 1) {
                return if share(low) <= 0.15 { (-1, low) } else { (0, low) };
            }
            // 한 번 내려 본다. 그래서 다시 하게 되면 그 기록이 다시 올린다
            if let Some(t) = cur.filter(|t| t.n >= 8 && share(*t) <= 0.1) {
                return (-1, t);
            }
        }
        (0, Tally::default())
    }
}

/// 뚜렷이 좋았던 결과인가(설정 화면의 셈에 쓴다).
pub fn is_good(marks: &[String]) -> bool {
    !marks.iter().any(|m| BAD.contains(&m.as_str())) && marks.iter().any(|m| GOOD.contains(&m.as_str()))
}

/// 기록에 남은 모델·노력이 분배표의 몇 번째 단계였나.
pub fn step_of(tab: &Value, model: &str, effort: &str) -> Option<usize> {
    let m = model.to_lowercase();
    if m.is_empty() {
        return None;
    }
    let mut hit = None;
    for (i, s) in tab["steps"].as_array().into_iter().flatten().enumerate() {
        let sm = st(&s["model"]).to_lowercase();
        if !sm.is_empty() && (m.contains(&sm) || sm.contains(&m)) {
            if effort.is_empty() || st(&s["effort"]).is_empty() || st(&s["effort"]) == effort {
                return Some(i);
            }
            hit = hit.or(Some(i));
        }
    }
    let lines = tab["lines"].as_object().into_iter().flatten();
    lines.filter_map(|(_, l)| l.as_array()?.iter().position(|x| st(x).to_lowercase() == m)).next().or(hit)
}

// ---------------------------------------------------------------- 단계 고르기
/// 고른 단계와 까닭.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub step: usize,
    pub base: usize,
    pub model: String,
    pub effort: String,
    pub trace: Vec<(&'static str, String, i64)>,
}

impl Plan {
    /// jobs.pick.alloc 에 적는 꼴.
    pub fn value(&self) -> Value {
        let trace: Vec<Value> = self.trace.iter().map(|(k, t, d)| json!({"k": k, "t": t, "d": d})).collect();
        json!({"step": self.step, "base": self.base, "trace": trace})
    }

    /// 고른 모델·노력의 까닭 한 줄. 기본 그대로면 빈 글.
    pub fn why(&self, model: &str) -> String {
        const TOLD: [&str; 7] = ["top", "learn_up", "learn_down", "pace", "risk", "redo", "cap"];
        let told: Vec<_> = self.trace.iter().filter(|t| TOLD.contains(&t.0)).collect();
        let Some(last) = told.last() else {
            return String::new();
        };
        let reason = &if ["redo", "pace"].contains(&last.0) { last } else { &told[0] }.1;
        let model = if model.is_empty() { &self.model } else { model };
        let what = format!("{model} {}", crate::models::effort_label(&self.effort));
        match what.trim() {
            "" => format!("{reason} 해요."),
            w => format!("{reason} {} 해요.", super::words::ro(w)),
        }
    }
}

/// 이 일을 이 AI 에게 맡길 때의 단계. models 는 그 AI 가 지금 내놓는 모델(모르면 None).
pub fn plan(tab: &Value, r: &Need, kind: &str, pace: &Pace, models: Option<&[String]>) -> Option<Plan> {
    let steps = tab["steps"].as_array().filter(|s| !s.is_empty())?;
    if r.quick && tab["quick"].is_object() {
        // 기다리는 사람이 있는 가벼운 부탁
        let q = &tab["quick"];
        let model = [st(&q["model"]), st(&steps[0]["model"])].into_iter().find(|m| !m.is_empty()).unwrap_or("");
        return Some(Plan {
            model: models.and_then(|have| named(model, have)).unwrap_or(model).into(),
            effort: st(&q["effort"]).into(),
            trace: vec![("quick", "바로 답할 가벼운 부탁이라".into(), 0)],
            ..Default::default()
        });
    }
    let mut w = Walk::new(tab, r, kind, pace, steps.len());
    w.start();
    w.learn();
    w.slow_down();
    w.keep_safe();
    w.again();
    let step = w.step.min(steps.len() - 1);
    let (step, model, effort) = offered(tab, steps, r, step, models)?;
    Some(Plan { step, base: w.base, model, effort, trace: w.trace })
}

/// 표에 적힌 이름에 맞는 지금의 모델. 새 판이 자주 나오는 AI 는 표에 가족 이름("astra")만 적는다: 그 이름이 든 첫 모델.
pub fn named<'a>(name: &str, models: &'a [String]) -> Option<&'a str> {
    let family = name.to_lowercase();
    let same = models.iter().find(|m| *m == name);
    same.or_else(|| models.iter().find(|m| !family.is_empty() && m.to_lowercase().contains(&family))).map(String::as_str)
}

/// 그 단계의 모델. 지금 내놓지 않는 모델이면 공통 줄, 그것도 없으면 가까운 아래 단계, 그래도 없으면 위 단계.
fn offered(tab: &Value, steps: &[Value], r: &Need, step: usize, models: Option<&[String]>) -> Option<(usize, String, String)> {
    let line = tab["lines"][r.kind.as_str()].as_array();
    let own = |i: usize| line.and_then(|l| l.get(i)).map(st).filter(|m| !m.is_empty()).unwrap_or(st(&steps[i]["model"]));
    let at = |i: usize, m: &str| (i, m.to_string(), st(&steps[i]["effort"]).to_string());
    let Some(have) = models.filter(|m| !m.is_empty()) else {
        return Some(at(step, own(step)));
    };
    let near = std::iter::once(step).chain((0..step).rev()).chain(step + 1..steps.len());
    near.flat_map(|i| [(i, own(i)), (i, st(&steps[i]["model"]))]).find_map(|(i, m)| Some(at(i, named(m, have)?)))
}

/// 단계를 올리고 내리는 걸음.
struct Walk<'a> {
    tab: &'a Value,
    r: &'a Need,
    kind: &'a str,
    pace: &'a Pace,
    level: i64,
    /// 다시 하는 횟수
    redo: i64,
    top: Option<usize>,
    /// 다시 하는 어려운 일이 올라갈 수 있는 끝
    redo_top: Option<usize>,
    work_top: usize,
    last: usize,
    step: usize,
    base: usize,
    /// 가장 센 단계로 정해졌나
    gate: bool,
    trace: Vec<(&'static str, String, i64)>,
}

/// 분배표의 칸 하나. 없으면 other.
fn at(v: &Value, other: usize) -> usize {
    if v.is_number() || v.is_string() {
        int(v).max(0) as usize
    } else {
        other
    }
}

fn listed(v: &Value, kind: &str) -> bool {
    !kind.is_empty() && v.as_array().into_iter().flatten().any(|x| x == kind)
}

impl<'a> Walk<'a> {
    fn new(tab: &'a Value, r: &'a Need, kind: &'a str, pace: &'a Pace, n: usize) -> Self {
        let top = tab["top"].is_object().then(|| at(&tab["top"]["step"], n - 1));
        let redo_top = top.map(|t| at(&tab["top"]["redo"], t));
        let work_top = at(&tab["work_top"], top.map(|t| t.saturating_sub(1)).unwrap_or(n - 1));
        let level = if r.lv > 0 { r.lv } else { (r.level - r.heavy as i64).max(2) }.clamp(2, 4);
        let redo = if r.stuck && r.redo == 0 { 1 } else { r.redo };
        Walk { tab, r, kind, pace, level, redo, top, redo_top, work_top, last: n - 1, step: 0, base: 0, gate: false, trace: vec![] }
    }

    fn note(&mut self, k: &'static str, t: impl Into<String>, d: i64) {
        self.trace.push((k, t.into(), d));
    }

    /// 난이도와 일의 모습으로 첫 단계를 정한다.
    fn start(&mut self) {
        let (r, tab) = (self.r, self.tab);
        // 표에 없으면 난이도 순서대로
        let usual = if tab["base"].is_object() { 1 } else { self.level as usize - 2 };
        let level = self.level.to_string();
        let common = at(&tab["base"][level.as_str()], usual);
        self.step = if r.review { common } else { at(&tab["base_by_kind"][r.kind.as_str()][level.as_str()], common) };
        self.note("level", ["쉬운 일이라", "보통 난이도라", "어려운 일이라"][self.level as usize - 2], 0);
        if r.heavy && self.level >= 3 && listed(&tab["heavy_up"], &r.kind) && self.step < self.work_top {
            self.step += 1;
            self.note("heavy", "여러 단계로 길게 이어지는 일이라 노력을 한 칸 더", 1);
        }
        let cap = &tab["cap"][r.kind.as_str()];
        if !r.kind.is_empty() && !cap.is_null() && self.step > at(cap, self.step) {
            self.step = at(cap, self.step);
            self.note("cap", "이런 일은 노력을 더 줘도 결과가 거의 같아서", -1);
        }
        if r.feel && self.level >= 3 && listed(&tab["feel_up"], &r.kind) && self.step < self.work_top {
            self.step += 1;
            self.note("feel", "보고 느끼는 완성도로 갈리는 일이라 한 칸 더", 1);
        }
        if let Some(top) = self.top.filter(|_| self.level >= at(&tab["top"]["level"], 4) as i64) {
            let known = listed(&tab["top"]["kinds"], &r.kind);
            if (r.heavy && known) || (r.feel && (r.heavy || known)) {
                self.gate = true;
                let up = top as i64 - self.step as i64;
                self.step = top;
                let t = if r.feel {
                    "어렵고 섬세한 설계·디자인이라 가장 높은 단계로"
                } else {
                    "어렵고 큰 설계·판단이라 가장 높은 단계로"
                };
                if up != 0 {
                    self.note("top", t, up);
                }
            }
        }
        self.base = self.step;
    }

    /// 이런 일을 이 단계에서 자주 다시 했으면 올리고, 아껴야 할 때 깨끗했던 종류는 한 칸 내려 본다.
    fn learn(&mut self) {
        if self.gate || self.redo > 0 {
            return;
        }
        let saving = self.pace.state != State::Ok || self.r.save == "save";
        let can_down = saving && !self.r.risk && self.level < 4;
        let (d, t) = self.r.past.advise(self.kind, self.r, self.level, self.step, can_down);
        if d > 0 && self.step < self.work_top {
            self.step += 1;
            self.note("learn_up", format!("이런 일은 한 단계 가볍게 했을 때 {}번 가운데 {}번 다시 하게 돼서", t.n, t.bad), 1);
        } else if d < 0 {
            self.step -= 1;
            self.note("learn_down", format!("이런 일은 가볍게 해도 {}번 가운데 {}번만 다시 해서", t.n, t.bad), -1);
        }
    }

    /// 한도가 빠듯하면 노력부터 줄이고, 위험할 때만 모델을 내린다. 다시 하는 일은 건드리지 않는다.
    fn slow_down(&mut self) {
        if self.pace.state == State::Ok || self.redo > 0 {
            return;
        }
        let (was, set) = (self.step, &self.tab["pace"]);
        if self.gate {
            self.step = self.work_top; // 가장 센 단계는 넉넉할 때만
        }
        let cap = at(&set["tight_cap"], self.work_top.saturating_sub(1));
        self.step = self.step.min(cap);
        if self.pace.state >= State::Crit && !self.r.risk {
            // 어려운 일, 크고 길게 이어지는 일, 손맛으로 갈리는 일은 모델이 결과를 가르므로 노력만 줄인다
            let floor = match self.level {
                ..=2 => 0,
                l if l >= 4 || self.r.feel || self.r.heavy => at(&set["crit_hard"], cap),
                _ => at(&set["crit_normal"], cap.saturating_sub(1)),
            };
            self.step = self.step.min(floor);
        }
        if self.step < was {
            let d = self.step as i64 - was as i64;
            self.note("pace", format!("{} 한 단계 가볍게", pace_text(self.pace)), d);
        }
    }

    fn keep_safe(&mut self) {
        let floor = at(&self.tab["risk_floor"], 1);
        if self.r.risk && self.step < floor {
            self.step = floor;
            self.note("risk", "잘못되면 되돌리기 어려운 일이라 가볍게 하지 않고", 1);
        }
    }

    /// 다시 하는 중이면 한 번에 한 칸씩 올린다. 어려운 일만 맨 끝 단계(top.redo)까지.
    fn again(&mut self) {
        if self.redo <= 0 {
            return;
        }
        let level = if self.r.level > 0 { self.r.level } else { self.level };
        let limit = self.redo_top.filter(|_| level >= at(&self.tab["top"]["stuck_level"], 4) as i64).unwrap_or(self.work_top);
        let was = self.step;
        self.step = (self.step.max(self.base) + self.redo as usize).min(limit).min(self.last);
        if self.step > was {
            let t = if self.redo == 1 {
                "이전 결과가 부족해 다시 하는 일이라 한 단계 올려".to_string()
            } else {
                format!("이전 결과가 부족해 {}번째 다시 하는 일이라 더 올려", self.redo)
            };
            let d = self.step as i64 - was as i64;
            self.note("redo", t, d);
        }
    }
}

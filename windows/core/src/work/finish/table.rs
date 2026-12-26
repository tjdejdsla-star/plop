//! 완주의 표: 기준마다 지금 어떤지와 하는 단계. 표는 기록(rules)이 채우고, 다음 할 일(next)이 읽는다.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Plan,
    Make,
    /// 명령으로 볼 수 있는 기준을 plop 이 직접 돌린다
    Run,
    Look,
    Fix,
    Polish,
    Merge,
    Send,
    /// 앞선 판으로 되돌린다
    Back,
    Finish,
    Left,
    Stuck,
}

const NAMES: [(Do, &str); 12] = [
    (Do::Plan, "plan"),
    (Do::Make, "make"),
    (Do::Run, "run"),
    (Do::Look, "look"),
    (Do::Fix, "fix"),
    (Do::Polish, "polish"),
    (Do::Merge, "merge"),
    (Do::Send, "send"),
    (Do::Back, "back"),
    (Do::Finish, "finish"),
    (Do::Left, "left"),
    (Do::Stuck, "stuck"),
];

impl Do {
    pub fn name(self) -> &'static str {
        NAMES.iter().find(|(d, _)| *d == self).map_or("", |(_, n)| n)
    }

    pub fn of(name: &str) -> Option<Do> {
        NAMES.iter().find(|(_, n)| *n == name).map(|(d, _)| *d)
    }

    /// 결과물을 바꾸는 단계인가.
    pub fn works(self) -> bool {
        matches!(self, Do::Make | Do::Fix | Do::Polish | Do::Merge)
    }

    pub(super) fn uses_ai(self) -> bool {
        matches!(self, Do::Plan | Do::Make | Do::Look | Do::Fix | Do::Polish)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Claim {
    Pass,
    Fail,
    /// 사람만 볼 수 있음
    Human,
}

/// 기준 하나.
#[derive(Clone, Debug)]
pub struct Crit {
    /// eye(AI 가 봄), cmd(명령으로 봄), human(사람만)
    pub(super) kind: String,
    /// None 은 아직 모름
    pub claim: Option<Claim>,
    /// 그 판정을 얻은 결과물의 판. 지금 판과 다르면 옛 증거다
    pub ver: Option<i64>,
    /// 통과라고 한 AI 대화들의 이름. 만든 대화는 세지 않는다
    pub by: BTreeSet<String>,
    pub(super) unsure: i64,
}

impl Crit {
    pub(super) fn new(kind: &str) -> Crit {
        Crit { kind: kind.into(), claim: (kind == "human").then_some(Claim::Human), ver: None, by: BTreeSet::new(), unsure: 0 }
    }

    pub(super) fn set(&mut self, claim: Option<Claim>, ver: Option<i64>) {
        (self.claim, self.ver, self.by) = (claim, ver, BTreeSet::new());
    }

    pub(super) fn is(&self, claim: Claim) -> bool {
        self.claim == Some(claim)
    }
}

pub(super) type Crits = BTreeMap<String, Crit>;

/// 어느 판과 그 판의 증거.
#[derive(Clone, Debug)]
pub(super) struct Snap {
    pub(super) ver: i64,
    pub(super) crits: Crits,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub id: i64,
    pub job: Do,
    pub(super) gen: i64,
    /// 함께 부르는 AI 의 수
    pub(super) ai: i64,
    /// 잠깐 쉬고 다시 하는 단계면 쉴 초
    pub again: Option<i64>,
}

impl Step {
    pub(super) fn cost(&self) -> i64 {
        self.ai * i64::from(self.job.uses_ai())
    }
}

#[derive(Clone, Debug)]
pub struct Hold {
    pub why: String,
    pub until: Option<f64>,
    /// 언제 풀리는지 모를 때 기다릴 초
    pub wait: Option<i64>,
}

/// 다음 할 일. 기록이 같으면 늘 같다.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// 이미 끝맺었다
    Over(String),
    Wait(String),
    /// 보내던 중에 끊겼다: 보냈는지 모르니 다시 보내지 않고 알아본다
    AskSent(i64),
    /// 하던 단계를 다시
    Again(Do),
    /// 새 단계와 덧붙일 것
    Do(Do, Value),
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub crits: Crits,
    /// 기준을 다 뽑았나
    pub full: bool,
    pub ver: i64,
    pub(super) best: Option<Snap>,
    /// 다듬기 전, 모두 통과했던 판
    pub(super) passed: Option<Snap>,
    pub(super) checked: Option<i64>,
    pub rounds: i64,
    pub stall: i64,
    pub(super) calls: i64,
    pub(super) nets: i64,
    pub(super) dead: i64,
    pub(super) idle: i64,
    /// 자꾸 죽어서 다른 AI 로 바꾼 횟수
    pub ai: i64,
    /// 말씀을 하신 횟수
    pub says: i64,
    pub(super) notes: i64,
    pub(super) polished: bool,
    pub gen: i64,
    pub(super) n: i64,
    pub step: Option<Step>,
    pub hold: Option<Hold>,
    /// 보낸 것마다 끝났나
    pub(super) sends: BTreeMap<String, bool>,
    /// 만든 대화들
    pub makers: BTreeSet<String>,
    pub end: Option<String>,
}

pub(super) fn keys(crits: &Crits, keep: impl Fn(&Crit) -> bool) -> Vec<&str> {
    crits.iter().filter(|(_, c)| keep(c)).map(|(k, _)| k.as_str()).collect()
}

/// 통과한 기준의 수. 그사이 사람 몫이 된 것은 양쪽에서 똑같이 뺀다.
pub(super) fn score(crits: &Crits, now: &Crits) -> usize {
    crits.iter().filter(|(k, c)| c.is(Claim::Pass) && now.get(*k).is_some_and(|n| !n.is(Claim::Human))).count()
}

impl Table {
    pub fn new() -> Table {
        Table { gen: 1, ..Default::default() }
    }

    pub(super) fn snap(&self) -> Snap {
        Snap { ver: self.ver, crits: self.crits.clone() }
    }

    pub(super) fn is_step(&self, job: Do) -> bool {
        self.step.as_ref().is_some_and(|s| s.job == job)
    }

    /// 그 판의 표. 그 뒤에 사람 몫이 된 기준은 사람 몫으로 둔다.
    pub(super) fn table_of(&self, snap: &Snap) -> Crits {
        let mine = |k: &String| self.crits.get(k).filter(|c| c.is(Claim::Human));
        snap.crits.iter().map(|(k, c)| (k.clone(), mine(k).unwrap_or(c).clone())).collect()
    }

    pub(super) fn return_to(&mut self, snap: &Snap) {
        if snap.ver != self.ver {
            self.crits = self.table_of(snap);
            (self.ver, self.checked) = (snap.ver, Some(snap.ver));
        }
    }

    /// 가장 좋았던 판과 그 판의 증거로 돌아간다.
    pub(super) fn return_to_best(&mut self) {
        let best = self.best.get_or_insert(Snap { ver: self.ver, crits: self.crits.clone() }).clone();
        self.return_to(&best);
    }
}

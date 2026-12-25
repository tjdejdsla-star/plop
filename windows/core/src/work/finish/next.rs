//! 표만 보고 다음 할 일 하나를 고른다. 표가 같으면 늘 같다.
use super::table::{keys, Claim, Crit, Do, Next, Table};
use serde_json::{json, Value};

/// 최고 기록이 이만큼 그대로면 같은 AI 가 노력을 올려 다른 길로, 다른 AI 가 이어받음, 막힘
const OTHER_WAY: i64 = 1;
const OTHER_AI: i64 = 2;
const GIVE_UP: i64 = 3;
/// 고치기는 모두 합쳐 이만큼까지
const ROUNDS: i64 = 8;
/// 마지막 안전줄: 어떤 까닭으로든 AI 를 이만큼 불렀으면 멈춘다
const CALLS: i64 = 60;
/// 눈으로 보는 기준은 지금 판에서 만들지 않은 대화 이만큼이 통과라고 해야 한다
pub const EYES: usize = 2;

impl Table {
    /// 다음 할 일. sends 는 끝맺기 전에 보낼 것.
    pub fn next(&self, sends: &[&str]) -> Next {
        if let Some(end) = &self.end {
            return Next::Over(end.clone());
        }
        if let Some(h) = &self.hold {
            return Next::Wait(h.why.clone());
        }
        let (todo, job) = match &self.step {
            Some(s) if s.job == Do::Send => return Next::AskSent(s.id),
            Some(s) => (Next::Again(s.job), s.job),
            None => {
                let (job, arg) = self.fresh(sends);
                (Next::Do(job, arg), job)
            }
        };
        if job.uses_ai() && self.calls >= CALLS {
            return Next::Do(Do::Stuck, json!(keys(&self.crits, |c| c.claim.is_none() || c.is(Claim::Fail))));
        }
        todo
    }

    fn fresh(&self, sends: &[&str]) -> (Do, Value) {
        if self.ver == 0 {
            return (Do::Make, Value::Null);
        }
        if !self.full {
            return (Do::Plan, Value::Null); // 기준을 다 뽑기 전에는 확인도 끝도 없다
        }
        if self.crits.values().any(|c| c.kind == "cmd" && c.claim.is_none()) {
            // AI 없이 plop 이 직접. 싸므로 늘 전부
            return (Do::Run, json!(keys(&self.crits, |c| c.kind == "cmd" && !c.is(Claim::Human))));
        }
        let miss = keys(&self.crits, |c| c.claim.is_none());
        if !miss.is_empty() {
            return (Do::Look, json!(miss));
        }
        if self.crits.values().any(|c| c.is(Claim::Fail)) {
            return self.repair();
        }
        let thin = |c: &Crit| !c.is(Claim::Human) && (c.ver != Some(self.ver) || (c.kind == "eye" && c.by.len() < EYES));
        let cmd = keys(&self.crits, |c| c.kind == "cmd" && thin(c));
        if !cmd.is_empty() {
            return (Do::Run, json!(cmd)); // 통과했지만 옛 판의 증거뿐인 것
        }
        let thin = keys(&self.crits, thin);
        if !thin.is_empty() {
            return (Do::Look, json!(thin)); // 옛 증거뿐이거나 한 명만 본 것. 아직 안 본 AI 가 본다
        }
        if self.notes > 0 && !self.polished {
            return (Do::Polish, json!(self.notes));
        }
        if let Some(key) = sends.iter().find(|k| self.sends.get(**k) != Some(&true)) {
            return (Do::Send, json!(key));
        }
        match keys(&self.crits, |c| c.is(Claim::Human)) {
            human if human.is_empty() => (Do::Finish, Value::Null),
            human => (Do::Left, json!(human)),
        }
    }

    /// 안 되는 것이 있다: 되돌리거나, 고치거나, 막혔다고 한다.
    fn repair(&self) -> (Do, Value) {
        if let Some(p) = self.passed.as_ref().filter(|p| p.ver != self.ver) {
            return (Do::Back, json!(p.ver)); // 다듬다가 깨졌으면 모두 통과했던 판으로 되돌려 끝낸다
        }
        let top = self.best.clone().filter(|b| b.ver != self.ver).unwrap_or_else(|| self.snap());
        let was = self.table_of(&top);
        let bad = keys(&was, |c| c.is(Claim::Fail));
        if bad.is_empty() {
            return (Do::Back, json!(top.ver)); // 가장 좋았던 판에서 안 되던 것이 사람 몫이 되었다
        }
        if self.stall >= GIVE_UP || self.rounds >= ROUNDS {
            return (Do::Stuck, json!(bad));
        }
        let way = match self.stall {
            n if n >= OTHER_AI => "ai",
            n if n >= OTHER_WAY => "way",
            _ => "same",
        };
        (Do::Fix, json!([bad, way, top.ver]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(next: Next) -> Value {
        match next {
            Next::Over(end) => json!(["over", end]),
            Next::Wait(why) => json!(["wait", why]),
            Next::AskSent(id) => json!(["ask-sent", id]),
            Next::Again(job) => json!(["again", job.name()]),
            Next::Do(job, arg) => json!([job.name(), arg]),
        }
    }

    #[test]
    fn the_same_record_gives_the_same_next_step_as_the_other_cores() {
        let cases: Vec<Value> = serde_json::from_str(include_str!("cases.json")).unwrap();
        assert!(cases.len() >= 60);
        for case in cases {
            let mut t = Table::new();
            for (n, (e, want)) in case["events"].as_array().unwrap().iter().zip(case["next"].as_array().unwrap()).enumerate() {
                t.apply(e);
                assert_eq!(told(t.next(&["mail"])), *want, "{} {n}: {e}\n{t:#?}", case["name"]);
            }
        }
    }
}

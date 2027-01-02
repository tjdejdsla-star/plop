//! 시험하는 것을 때마다 본다: 물음의 답, 고치기 일의 끝, 양쪽 견주기.
//!
//! 한쪽이 12·24·40개가 되었을 때만 견준다. 자꾸 들여다보면 우연을 나아짐으로 잘못 읽는다.
use super::record::{self, measure, side};
use super::weigh::{fisher, judge, mid, Verdict};
use super::{next, on, read, tell, Goal, Lever, Seen, State, Trial, DAY, TRY};
use crate::prelude::*;
use crate::route::words::trait_name;
use crate::{own, site, talk};
use std::sync::atomic::{AtomicU64, Ordering};

const LOOKS: [usize; 3] = [12, 24, 40];
/// 견줄 일이 모이지 않으면 그만두는 때
const GIVE_UP: f64 = 42.0 * DAY;
/// 자리에 둔 고침을 사람이 합치기를 기다리는 때 / 물음의 답을 기다리는 때
const HELD: f64 = 7.0 * DAY;
const SILENT: f64 = 14.0 * DAY;
/// 남긴 것은 이만큼 쓸 때마다 다시 본다
const AGAIN: usize = 20;

/// 물음의 답은 바로, 나머지는 한 시간에 한 번.
#[derive(Default)]
struct Clock(AtomicU64);

pub fn tick(app: &A) {
    let hourly = app.of::<Clock>().0.fetch_add(1, Ordering::Relaxed).is_multiple_of(60);
    if on() && (hourly || read(&app.store).trials.iter().any(|t| t.state == State::Ask)) {
        look(app, hourly);
    }
}

pub fn look(app: &A, all: bool) {
    let s = &app.store;
    if all {
        super::unused::keep(app);
    }
    super::change(s, |book| {
        for t in &mut book.trials {
            match t.state {
                State::Ask => answered(app, t),
                State::Making if all => made(app, t),
                State::Trial if all => compare(app, t),
                State::In if all => still_good(s, t),
                _ => {}
            }
        }
        next(s, book);
    });
}

fn answered(app: &A, t: &mut Trial) {
    let s = &app.store;
    let Some(r) = s.one("SELECT text FROM msgs WHERE dir='out' AND reply_to=? ORDER BY id LIMIT 1", [t.card]) else {
        if now() - t.born > SILENT {
            t.end(State::Out, "답이 없어서");
        }
        return;
    };
    if !r.s("text").trim().starts_with(TRY) {
        return t.end(State::Out, "하지 않기로 함");
    }
    let words = format!("{}plop 을 이렇게 고쳐 줘. {}\n이유: {}", own::TAG, t.text, t.why);
    match talk::hand_in(app, &words, "hub", json!({})).first() {
        Some(id) => (t.job, t.state) = (*id, State::Making),
        None => t.end(State::Out, "맡기지 못해서"),
    }
}

/// 맡긴 고치기 일이 끝났나. 원본에 합쳐졌으면 그때부터 견준다.
fn made(app: &A, t: &mut Trial) {
    let s = &app.store;
    let j = s.job(t.job);
    if j.as_ref().is_some_and(|j| !["done", "failed", "canceled"].contains(&j.s("status"))) {
        return;
    }
    let (mark, done) = (site::mark(app, t.job), j.as_ref().filter(|j| j.s("status") == "done"));
    match done {
        Some(j) if mark.can_undo && !mark.held => {
            t.before = record::before(s, &t.need, j.f("started"));
            (t.state, t.started, t.looked) = (State::Trial, now(), 0);
        }
        Some(j) if now() - j.f("finished") <= HELD => {}
        _ => {
            t.end(State::Out, "원본에 들어가지 않아서");
            tell(s, t, &format!("시도한 개선이 검토를 통과하지 못해 적용하지 않았어요. '{}'", t.say));
        }
    }
}

impl Trial {
    /// 붙인 쪽과 안 붙인 쪽. 코드는 고친 뒤에 시작한 일과 그 앞에 끝난 일.
    fn sides(&self, s: &Store) -> (Vec<i64>, Vec<i64>) {
        if self.lever == Lever::Code {
            return (record::since(s, &self.need, self.started).into_iter().filter(|id| *id != self.job).collect(), self.before.clone());
        }
        let of = |side: u8| self.jobs.iter().filter(|(_, v)| **v == side).map(|(id, _)| *id).collect();
        (of(1), of(0))
    }

    pub(super) fn count(&self, v: Option<f64>) -> String {
        match v {
            None => "-".into(),
            Some(v) if self.goal.is_share() => format!("{:.0}%", v * 100.0),
            Some(v) if v < 1.0 => format!("{v:.2}"),
            Some(v) => format!("{v:.1}"),
        }
    }

    fn what(&self) -> &'static str {
        match self.goal {
            _ if !self.sign.is_empty() => "일마다 이 오류가 난 횟수",
            Goal::Unmet => "못 한 것이 남은 일",
            Goal::Redo => "다시 한 일",
            Goal::Fail => "일마다 실패한 명령",
            Goal::Use => "일마다 쓴 양",
        }
    }
}

fn compare(app: &A, t: &mut Trial) {
    let s = &app.store;
    let (new, old) = t.sides(s);
    let cases = measure(s, &[new.clone(), old.clone()].concat(), &t.sign);
    let (new, old, goal) = (side(&cases, &new), side(&cases, &old), t.goal);
    let seen = Seen { n: [new[&goal].len(), old[&goal].len()], v: [mid(goal, &new[&goal]), mid(goal, &old[&goal])] };
    let size = LOOKS.into_iter().rfind(|n| *n <= seen.n[0].min(seen.n[1])).unwrap_or(0);
    let change = format!("{} {}에서 {}", t.what(), t.count(seen.v[1]), t.count(seen.v[0]));
    t.now = Some(seen);
    let late = now() - t.started > GIVE_UP;
    if size <= t.looked && !late {
        return;
    }
    t.looked = size;
    let (last, kind) = (late || size == LOOKS[2], trait_name(&t.need));
    match if size == 0 { Verdict::Unsure } else { judge(goal, &new, &old) } {
        Verdict::Better => {
            t.redone = [hits(&old[&Goal::Redo]), old[&Goal::Redo].len()];
            t.kept_from = t.jobs.keys().last().copied().unwrap_or(0);
            t.end(if t.lever == Lever::Note { State::In } else { State::Kept }, &change);
            tell(s, t, &format!("{kind} 일이 나아졌어요({change}). '{}' 앞으로도 이렇게 해요.", t.say));
        }
        Verdict::Worse(why) => drop(app, t, kind, why, &change),
        Verdict::Unsure if last => {
            let why = if size == 0 { "비교할 작업이 부족해서" } else { "차이가 없어서" };
            if t.lever == Lever::Note {
                return drop(app, t, kind, why, &change);
            }
            // 나빠지지 않은 코드는 남긴다. 몇 주 뒤에 되돌리면 그 위에 쌓인 고침과 부딪친다
            t.end(State::Kept, &format!("{why} ({change})"));
            tell(s, t, &format!("plop 을 고친 뒤 비교해 봤는데 {why} 그대로 뒀어요. '{}'", t.say));
        }
        Verdict::Unsure => {}
    }
}

fn hits(v: &[f64]) -> usize {
    v.iter().filter(|v| **v > 0.0).count()
}

/// 해 보던 것을 뺀다. 코드는 원본에서 되돌린다(새로 짓는 것은 own 이 알아서 한다).
fn drop(app: &A, t: &mut Trial, kind: &str, why: &str, change: &str) {
    let s = &app.store;
    let ended = format!("{why} ({change})");
    if t.lever == Lever::Note {
        t.end(State::Out, &ended);
        return tell(s, t, &format!("{kind} 일에 해 보던 방법을 {why} 뺐어요. '{}'", t.say));
    }
    if site::take_back(app, t.job).1.is_empty() {
        t.end(State::Out, &ended);
        return tell(s, t, &format!("plop 을 고친 뒤 {why} 되돌렸어요. '{}'", t.say));
    }
    t.end(State::Stuck, &ended);
    tell(s, t, &format!("plop 을 고친 뒤 {why} 되돌리려 했는데 다 되돌리지 못했어요. '{}'", t.say));
}

/// 남긴 한 줄: 그 뒤로 다시 하는 일이 뚜렷이 늘었으면 뺀다.
fn still_good(s: &Store, t: &mut Trial) {
    let after: Vec<i64> = t.jobs.range(t.kept_from + 1..).map(|(id, _)| *id).collect();
    let redo = side(&measure(s, &after, ""), &after).remove(&Goal::Redo).unwrap_or_default();
    let times = redo.len() / AGAIN;
    if times <= t.watched {
        return;
    }
    t.watched = times;
    let late = &redo[redo.len().saturating_sub(2 * AGAIN)..];
    if fisher(t.redone[0], t.redone[1], hits(late), late.len()) < 0.05 {
        t.end(State::Out, "남긴 뒤 다시 하는 일이 늘어서");
        tell(s, t, &format!("{} 일에 쓰던 방법을 다시 하는 일이 늘어서 뺐어요. '{}'", trait_name(&t.need), t.say));
    }
}

//! 때가 되면(server/schedule.py once, _due, fire): 일을 시작하고, 놓친 차례를 다룬다.
//!
//! 약속: 같은 차례를 두 번 하지 않는다. PC 가 꺼져 있던 동안 지난 것은 켜진 뒤 한 번만 하고, 많이 늦었으면 되풀이는 건너뛰고 한 번짜리는 묻는다.
use super::row::{self, Booked, Follow, DAILY, REMIND, RUN};
use super::when::rule::Kind;
use super::when::say;
use super::{check, event, history, inbox, marks};
use crate::prelude::*;
use crate::store::NewMsg;
use crate::{talk, threads};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// 메신저에서 plop 스스로를 가리키는 이름
pub const AGENT: &str = "plop";
pub const LABEL: &str = "플롭";
/// 이만큼까지는 늦어도 그대로 한다
const LATE_OK: f64 = 2.0 * 3600.0;
/// 이만큼 늦으면 늦었다고 적는다
const LATE_SAY: f64 = 300.0;
const QUIET_TAIL: &str = "\n(앞 차례와 견주어 달라진 것이 없으면 결과 첫 줄을 '변화 없음' 한 마디로만 적어 주세요.)";

/// 때가 된 것을 한 번 살핀다.
pub fn due(app: &A) {
    let (s, at) = (&app.store, now());
    settle_clock(s, at);
    for b in row::due(s, at) {
        // 한 줄이 잘못돼도 뒤의 예약은 돌고, 그 줄이 다음에도 앞을 막지 않게 멈춰 둔다
        if catch_unwind(AssertUnwindSafe(|| turn(app, &b, at))).is_err() {
            crate::note!("예약을 돌리다 멈췄어요({}번)", b.id);
            row::set_status(s, &b, "paused", Some("돌리다 오류가 나 멈춰 뒀어요"));
        }
    }
}

/// 시계를 바꾸거나 다른 시간대로 옮기면 적어 둔 다음 차례가 어긋난다. 되풀이하는 것은 지금 시계로 다시 맞춘다.
fn settle_clock(s: &Store, at: f64) {
    for b in row::live(s) {
        let Some(next) = b.next.filter(|n| *n > at && b.status == "on" && b.rule.repeats()) else { continue };
        let Some(want) = b.rule.next_done(at, b.last.unwrap_or(0.0)) else { continue };
        // "30분마다"는 지금부터 세므로 늘 뒤로 밀린다. 시계를 되돌려 한 간격보다 멀어졌을 때만 고친다
        let off = if b.rule.kind == Kind::Every { next > want + 90.0 } else { (next - want).abs() > 1.0 };
        if off && b.more.until.is_none_or(|t| want <= t) {
            row::set_next(s, b.id, Some(want));
        }
    }
}

fn turn(app: &A, b: &Booked, at: f64) {
    let s = &app.store;
    let Some(planned) = b.next else { return };
    if b.more.until.is_some_and(|t| at > t) {
        return row::finish(s, b.id, Some("정한 때가 지나 끝냈어요"));
    }
    let late = at - planned;
    let next = b.rule.next_done(at, planned).filter(|n| b.more.until.is_none_or(|t| *n <= t));
    row::set_next(s, b.id, next); // 돌리다 꺼져도 같은 차례가 두 번 돌지 않게 먼저 적는다
    let limit = next.map_or(LATE_OK, |n| LATE_OK.min((n - at) / 2.0));
    if b.kind != REMIND && late > limit {
        if b.rule.repeats() {
            skip(s, b, &format!("{} 꺼져 있어 {} 차례를 건너뜀", pc!("PC 가"), say::time(planned, at)));
        } else {
            inbox::ask_missed(app, b, planned);
        }
    } else if b.rule.repeats() && history::running(s, b) {
        skip(s, b, "앞 차례의 일이 아직 안 끝나 이번 차례를 건너뜀");
    } else if b.checks.any() {
        let (app, b) = (app.clone(), b.clone());
        App::thread("예약 살피기", move || {
            if check::changed(&app, &b) {
                fire(&app, &b, late, false);
            } else {
                skip(&app.store, &b, check::SKIP);
            }
        });
    } else {
        fire(app, b, late, false);
    }
    s.changed();
}

fn skip(s: &Store, b: &Booked, note: &str) {
    row::set_note(s, b.id, note);
    history::log(s, b.id, note, &Value::Null, false, true);
    s.changed();
}

/// 예약 하나를 지금 한다. manual 은 사람이 누른 것.
pub fn fire(app: &A, b: &Booked, late: f64, manual: bool) {
    let s = &app.store;
    let mins = (late / 60.0) as i64;
    let mut note = match () {
        _ if manual => "직접 시작".to_string(),
        _ if late >= LATE_SAY => format!("{mins}분 늦게 시작"),
        _ => String::new(),
    };
    let made = match b.kind.as_str() {
        REMIND => remind(s, b, late, mins),
        DAILY => {
            let (said, made) = crate::daily::send(app);
            note = if said.is_empty() { note } else { said };
            made
        }
        RUN => match work(app, b) {
            Ok(made) => made,
            Err(e) => {
                note = e.msg;
                Value::Null
            }
        },
        other => {
            crate::note!("모르는 예약 종류예요: {other}");
            return;
        }
    };
    row::set_ran(s, b.id, &note, &made);
    history::log(s, b.id, &note, &made, manual, false);
    if let Some(reply) = made["talk"].as_i64() {
        inbox::wait_reply(s, reply, b.id); // 이 차례를 적은 뒤라야 답에서 생긴 일을 여기에 이을 수 있다
    }
    if let Some(n) = b.more.max_runs.filter(|n| b.runs + 1 >= *n) {
        row::finish(s, b.id, Some(&format!("정한 횟수({n}번)를 다 돌아 멈춤")));
    }
    s.changed();
}

fn remind(s: &Store, b: &Booked, late: f64, mins: i64) -> Value {
    let text = b.event().map_or_else(|| b.text.clone(), |e| event::text(e, now()));
    let tail = if late >= LATE_SAY { format!(" ({mins}분 늦음)") } else { String::new() };
    let id = s.msg_send(NewMsg {
        agent: AGENT.into(),
        text: format!("알림: {text}{tail}"),
        kind: "alert".into(),
        label: Some(LABEL.into()),
        level: Some(2), // 내가 정해 둔 때가 됐다
        open: Some("talk".into()),
        ..Default::default()
    });
    json!({"msg": id})
}

/// 이어 갈 스레드. 지운 스레드면 새로 시작한다.
fn thread(s: &Store, b: &Booked) -> Option<i64> {
    let there = |id: &i64| s.n("SELECT COUNT(*) FROM threads WHERE id=? AND deleted_at IS NULL", [id]) > 0;
    b.more.thread().filter(there).or_else(|| {
        let project = b.project.as_deref().and_then(|p| threads::project(s, p, false))?;
        Some(threads::open(s, Some(&project), &head(&crate::rules::tidy(&b.text), 60)))
    })
}

/// 맡긴 말처럼 시작한다 → 생긴 것 {"jobs", "talk"}.
fn work(app: &A, b: &Booked) -> Result<Value, Bad> {
    let s = &app.store;
    let line = talk::Line {
        text: format!("{}{}", b.text, if b.quiet { QUIET_TAIL } else { "" }),
        src: "schedule".into(),
        mode: "auto".into(),
        want: b.want.clone(),
        att: b.att.clone(),
        here: json!({"thread": thread(s, b), "effort": b.effort, "capped": b.capped.then_some(true)}),
        ..Default::default()
    };
    let out = talk::take(app, line)?;
    let jobs: Vec<i64> = out["parts"].as_array().into_iter().flatten().filter_map(|p| p["id"].as_i64()).collect();
    marks::put(app, &jobs, b.id);
    follow(s, b, &jobs);
    let mut made = json!({"jobs": jobs});
    if let Some(reply) = out["talk"]["reply_id"].as_i64() {
        made["talk"] = json!(reply);
        if let Some(me) = out["talk"]["id"].as_i64() {
            // 대화에는 내가 쓴 말처럼 남으니, 예약에서 온 것임을 적는다
            s.x("UPDATE talk SET text=? WHERE id=?", (format!("(예약) {}", b.text), me));
        }
    }
    Ok(made)
}

/// 대화가 맡기기로 한 일을 그 답을 기다리던 차례의 것으로 적는다. 그래야 지난 기록에서 열리고, 앞 차례가 안 끝났는지도 안다.
pub fn tie(app: &A, b: &Booked, reply: i64, jobs: &[i64]) {
    let s = &app.store;
    row::tie(s, b, reply, jobs);
    history::tie(s, b.id, reply, jobs);
    marks::put(app, jobs, b.id);
    follow(s, b, jobs);
}

/// 첫 차례의 스레드를 기억한다. 조용한 예약도 앞 차례와 견주어야 하니 한 스레드에 잇는다.
fn follow(s: &Store, b: &Booked, jobs: &[i64]) {
    let first = matches!(b.more.follow, Some(Follow::First(None))) || (b.quiet && b.more.follow.is_none());
    let Some(job) = jobs.first().filter(|_| first) else { return };
    let id = threads::of(s, "job", *job).unwrap_or_else(|| threads::open(s, None, &head(&crate::rules::tidy(&b.text), 60)));
    for j in jobs {
        threads::attach(s, "job", *j, id);
    }
    row::set_more(s, b.id, &row::More { follow: Some(Follow::First(Some(id))), ..b.more.clone() });
}

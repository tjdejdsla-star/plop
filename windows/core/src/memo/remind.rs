//! 메모의 한 걸음을 알림으로 걸기(server/memo.py _to_remind·unremind). 때를 고르지 않으면 내일 아침이다. 때를 재고 울리는 일은 예약 조각이 한다.
use super::table::{self, State};
use super::{acts, ask};
use crate::prelude::*;
use crate::schedule;

const LINE: usize = 80;

/// 걸어 둔, 아직 울리지 않은 알림 {"line", "day", "sched"}.
pub fn of(s: &Store, m: &Row) -> Option<Value> {
    Some(m.json("remind")).filter(|r| r["sched"].as_i64().is_some_and(|id| schedule::waits(s, id)))
}

/// 알림을 건다. 메모는 담아 둔 채로 두고, 사정이 바뀔 때까지 다시 묻지 않는다. line 이 비면 '해 본다면' 한 걸음을 적는다.
/// at 은 사람이 고른 때("금요일", "2027-01-05 09:00"). 비면 내일 아침. 걸어 둔 것이 있으면 그때로 옮긴다.
pub fn set(app: &A, m: &Row, line: &str, at: &str) -> Result<Value, Bad> {
    let (s, id) = (&app.store, m.i("id"));
    let step = m.json("think")["step"].as_str().unwrap_or("").to_string();
    let line = [line, &step, m.s("apply_plan"), m.s("title")].into_iter().find(|t| !t.trim().is_empty()).unwrap_or("메모 해 보기");
    let line = head(&one_line(line), LINE);
    let chosen = !at.trim().is_empty();
    let alarm = {
        let _one = s.lock(); // 두 번 눌러도 알림은 하나
        let old = table::row(s, id).and_then(|m| of(s, &m)).map(|r| int(&r["sched"]));
        if old.is_some() && !chosen {
            return bad(400, "이미 알림을 걸어 뒀어요.");
        }
        let alarm = schedule::remind(s, &line, if chosen { at } else { "내일" })?;
        let remind = json!({"line": line, "sched": alarm.id, "day": alarm.day, "at": now()});
        let state = if State::of(m) == State::Out { State::Kept } else { State::of(m) };
        let mut cols = json!({"state": state.name(), "archived": 0, "remind": remind.to_string(), "fresh": 0, "out_thread": null, "updated": now()});
        acts::put_off(s, m, &mut cols);
        table::set(s, id, cols);
        if let Some(old) = old {
            schedule::unremind(s, old); // 때를 다시 고르면 옮긴다. 새것을 적은 다음에 거둬야 못 걸어도 옛것이 남는다
        }
        alarm
    };
    let on = if ["오늘", "내일", "모레"].contains(&alarm.said.as_str()) { alarm.said } else { format!("{}에", alarm.said) };
    table::log(s, id, &format!("{on} 알려 드리기로 했어요."));
    if State::of(m) == State::Out {
        ask::hide_thread(s, m.oi("out_thread"));
    }
    let on = if chosen { on } else { "내일 아침에".into() };
    let mut out = acts::done(app, id, &format!("{on} 알려 드릴게요. 메모는 저장한 것에 그대로 있어요."))?;
    out["to"] = json!("remind");
    Ok(out)
}

/// 걸어 둔 알림을 거둔다 → 거둔 것이 있나.
pub fn drop(s: &Store, m: &Row) -> bool {
    let waiting = of(s, m).is_some_and(|r| schedule::unremind(s, int(&r["sched"])));
    if m.b("remind") {
        table::set(s, m.i("id"), json!({"remind": null}));
    }
    waiting
}

pub fn clear(app: &A, id: i64) -> Result<Value, Bad> {
    let (s, m) = (&app.store, acts::need(&app.store, id)?);
    if !drop(s, &m) {
        return bad(400, "걸어 둔 알림이 없어요.");
    }
    table::log(s, id, "알림을 지우셨어요.");
    acts::done(app, id, "알림을 지웠어요.")
}

//! 메모의 한 걸음을 내일 아침 알림으로 걸기(server/memo.py _to_remind·unremind). 때를 재고 울리는 일은 예약 조각이 한다.
use crate::prelude::*;

const NOT_YET: &str = "아직 윈도우에서는 알림을 걸지 못해요. 메모는 담아 둔 채로 있어요.";

/// 걸어 둔, 아직 울리지 않은 알림 {"line", "day", "sched"}.
pub fn of(_: &Store, m: &Row) -> Option<Value> {
    Some(m.json("remind")).filter(|r| truthy(&r["sched"]))
}

pub fn tomorrow(_: &A, _: &Row, _: &str) -> Result<Value, Bad> {
    bad(409, NOT_YET)
}

pub fn drop(_: &A, _: &Row) -> bool {
    false
}

pub fn clear(app: &A, id: i64) -> Result<Value, Bad> {
    super::acts::need(&app.store, id)?;
    bad(400, "걸어 둔 알림이 없어요.")
}

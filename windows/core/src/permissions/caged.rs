//! 상자(engines::cage) 안에서 남의 결과를 직접 돌려 보는 AI 의 동작.
//! 상자 밖은 운영체제가 막으니 돌려 보는 것은 묻지 않고, 그 밖에 물어야 할 것은 하지 않는다. 확인하는 일로 사람을 부르지 않는다.
use super::kinds::Kind;
use crate::app::A;
use parking_lot::Mutex;
use std::collections::HashMap;

pub const NOT_NOW: &str = "직접 돌려 보는 검토에서는 하지 않는 동작이에요. 다른 길로 확인하고, 길이 없으면 그 기준은 확인 못 함으로 적으세요.";
const FREE: [Kind; 9] =
    [Kind::ReadWork, Kind::ReadOut, Kind::WriteShop, Kind::WriteWork, Kind::WriteOut, Kind::Command, Kind::Unclear, Kind::Web, Kind::Install];

/// 일마다 지금 상자 안에서 도는 AI 의 수
#[derive(Default)]
struct In(Mutex<HashMap<i64, usize>>);

/// 버리면 상자에서 나온다.
pub struct Inside<'a>(&'a A, i64);

pub fn enter(app: &A, job: i64) -> Inside<'_> {
    *app.of::<In>().0.lock().entry(job).or_default() += 1;
    Inside(app, job)
}

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        self.0.of::<In>().0.lock().retain(|job, n| {
            *n -= usize::from(*job == self.1);
            *n > 0
        });
    }
}

pub(super) fn holds(app: &A, job: i64) -> bool {
    app.of::<In>().0.lock().contains_key(&job)
}

/// 상자가 지켜 주는 동작인가.
pub(super) fn free(kind: Kind) -> bool {
    FREE.contains(&kind)
}

//! 완주(server/finish.py·loop.py): 만들고, 만들지 않은 AI 가 직접 해 보고, 안 되는 것을 고치기를 모두 통과할 때까지 이어 한다.
//! 규칙은 rules·next(순수한 계산), 기록은 book(finish_log), 도는 것은 run·making·check·close, 화면과 단추는 show·press.
mod book;
mod check;
mod close;
mod look;
mod making;
mod next;
mod press;
mod rules;
mod run;
mod show;
mod snap;
mod table;
#[cfg(test)]
mod tests;
mod trouble;
mod who;
mod words;

pub use press::{closing, ending, fine, get, late, post, pressed, shot, start};
pub use run::{drive, Way};
pub use show::{beside, card, now_line};
pub use trouble::Circle;

use crate::route::FINISH;
use crate::store::Row;
use crate::{lastask, ship};

/// 끝난 일의 담아 둔 판을 남겨 두는 날
const KEEP_DAYS: f64 = 14.0;

/// 이 일을 완주로 할까. 검토, 미션 묶음, 가벼운 부탁, 허락받은 것만 하는 차례는 보통대로 한다.
pub fn on(j: &Row) -> bool {
    let granted = ship::granted(j.s("followup")) || lastask::granted(j.s("followup"));
    j.s("effort") == FINISH && !["review", "project", "quick"].contains(&j.s("kind")) && !granted
}

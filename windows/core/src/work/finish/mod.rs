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

/// 다른 대화에 넘길 때도 증거가 나온 판과 지금 판을 구분한다.
pub(super) fn evidence(app: &crate::app::A, id: i64) -> Option<(String, Vec<serde_json::Value>)> {
    use table::Claim;
    let saved = book::kept(app, id)?;
    let b = saved.lock();
    let v = b.t.ver;
    let ver = if b.disk == Some(v) { format!("기록 {v}판") } else { format!("최근 {v}판, 수정 도중이라 현재 판 미확인") };
    let checks = b
        .rows()
        .into_iter()
        .map(|r| {
            let state = match b.claim(&r) {
                Some(Claim::Human) => "human",
                _ if r.crit.ver != Some(v) || b.disk != Some(v) => "unknown",
                Some(Claim::Pass) => "pass",
                Some(Claim::Fail) => "fail",
                None => "unknown",
            };
            let how = b.why.get(r.key).map_or("", |w| w.how.as_str());
            serde_json::json!({"state":state,"what":format!("{}번 {}",r.no,if r.key=="0" {"사용자 요청"}else{r.text}),"how":how})
        })
        .collect();
    Some((ver, checks))
}

/// 끝난 일의 담아 둔 판을 남겨 두는 날
const KEEP_DAYS: f64 = 14.0;

/// 이 일을 완주로 할까. 검토, 미션 묶음, 가벼운 부탁, 허락받은 것만 하는 차례는 보통대로 한다.
pub fn on(j: &Row) -> bool {
    let granted = ship::granted(j.s("followup")) || lastask::granted(j.s("followup"));
    j.s("effort") == FINISH && !["review", "project", "quick"].contains(&j.s("kind")) && !granted
}

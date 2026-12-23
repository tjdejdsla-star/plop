//! 말에서 떼어 낸 것을 받는 자리: 적어 두기, 예약, plop 에 대한 의견(server/keep.py, schedule.py book).
//!
//! 예약이나 메모를 맡는 조각은 아래 KEEPERS 에 한 줄을 더해 표시 하나를 받는다.
use crate::prelude::*;

pub use super::marks::{FEEDBACK as MARK_FEEDBACK, KEEP as MARK_KEEP, TASK as MARK_TASK, WHEN as MARK_WHEN};

/// 떼어 낸 줄 하나와 그 둘레.
pub struct Slip<'a> {
    /// 앞 대화까지 읽고 풀어 쓴 줄. 표시만 있었으면 받은 말 그대로
    pub line: &'a str,
    /// 사용자가 한 말(첨부 빼고)
    pub said: &'a str,
    /// 함께 온 [첨부] 글
    pub att: &'a str,
    pub src: &'a str,
    pub want: Option<&'a str>,
    /// 보고 있던 자리
    pub here: &'a Value,
}

/// 표시 하나를 맡는 함수: 답에 덧붙일 한 줄을 준다. 못 맡으면 None(일로 넘긴다).
pub type Keeper = fn(&A, &Slip) -> Option<String>;

/// 표시 → 맡는 함수. 위에서부터 묻는다.
const KEEPERS: &[(&str, Keeper)] = &[(MARK_KEEP, |a, s| Some(keep(a, s.line))), (MARK_WHEN, crate::schedule::book)];

pub const FEEDBACK: &str = "plop 피드백으로 적어 뒀어요. plop 을 만드는 쪽에서 읽고 고칩니다.";

/// 표시가 붙은 줄을 맡긴다. None 이면 일로 넘긴다.
pub(super) fn give(app: &A, mark: &str, slip: &Slip) -> Option<String> {
    KEEPERS.iter().filter(|(m, _)| *m == mark).find_map(|(_, f)| f(app, slip))
}

/// 간직해 달라는 말과 사람이 몸으로 할 일: 때가 있으면 일정에, 없으면 메모에 담고, 어디에 적었는지 말한다.
pub fn keep(app: &A, line: &str) -> String {
    crate::schedule::appoint(app, line, "hub").unwrap_or_else(|| crate::memo::put(app, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_that_is_not_work_has_a_keeper() {
        for mark in [MARK_KEEP, MARK_WHEN] {
            assert!(KEEPERS.iter().any(|(m, _)| *m == mark), "{mark}");
        }
    }
}

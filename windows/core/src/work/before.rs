//! 시작해도 되는지 묻는 카드(시작 전): 답할 때까지 그 일을 세워 두고, 담아 두기로 하면 그만두고 맡긴 말을 메모에 담는다.
use crate::permissions::START;
use crate::prelude::*;
use std::collections::HashSet;

pub const WAIT: &str = "시작해도 되는지 답을 기다려요";

/// 아직 답하지 않은 일들.
pub fn unsaid(s: &Store) -> HashSet<i64> {
    s.q("SELECT job_id FROM asks WHERE status='pending' AND kind=? AND job_id IS NOT NULL", [START]).iter().map(|r| r.i("job_id")).collect()
}

/// 지금은 시작하지 않는다. 어디에 담았는지 말한다.
pub fn put_aside(app: &A, job: i64) -> Option<String> {
    let j = app.store.job(job).filter(|j| ["planning", "queued"].contains(&j.s("status")))?;
    super::cancel(app, job).then(|| crate::memo::put(app, j.s("raw")))
}

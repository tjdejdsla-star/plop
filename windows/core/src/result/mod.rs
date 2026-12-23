//! 일이 낸 글을 사람이 읽을 결과로: 요약, 결과 파일, 보고 한 장, 다음에 누를 단추(server/readable.py, outgate.py, nextact.py).
use crate::store::{Finish, Row};
use crate::util::*;
use serde_json::Value;

/// AI 가 낸 마지막 글에서 뽑은 것.
#[derive(Clone, Debug, Default)]
pub struct Digest {
    pub fin: Finish,
    /// jobs.report 에 적을 보고(head, changes, evidence, missed …)
    pub report: Value,
    /// 내가 확인할 것
    pub mine: Vec<String>,
    /// 다음에 누를 단추
    pub next: Vec<Value>,
}

/// 마지막 글을 읽는다. AI 를 부르지 않는다.
pub fn digest(job: &Row, text: &str) -> Digest {
    let _ = job;
    let summary = text.lines().rev().find_map(|l| l.trim().strip_prefix("요약:").map(|s| s.trim().to_string())).unwrap_or_else(|| cut(&one_line(text), 300));
    Digest { fin: Finish { summary: Some(summary), path: None, text: Some(text.into()) }, ..Default::default() }
}

/// 지시문에 넣을 보고 수준 안내(설정 > 보고: easy, mid, pro).
pub fn report_rule() -> String {
    String::new()
}

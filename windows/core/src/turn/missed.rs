//! 답이 없어 건너뛴 일: 자리를 비운 사이 기한이 지난 물음. '다시 하기'를 누르면 그 동작만 허락해 두고 일을 이어 시킨다.
use crate::permissions::{again, plain};
use crate::prelude::*;
use crate::threads::page::{marks, Page};
use crate::threads::text::report;
use std::collections::HashMap;

/// 이만큼 지난 것은 묻지 않는다
const KEEP: f64 = 86400.0;
const TEXT: &str = "답이 없어서 건너뛰었어요";
/// 결과 카드에 적는 수
const SHOWN: usize = 2;

/// 일을 멈춰서 거둔 물음은 답이 없었던 것이 아니다.
const WHERE: &str = "status='expired' AND blocking=1 AND tool_name IS NOT NULL AND decided>=expires";

/// 뒤에 같은 것을 다시 물어 허락했나. +status 로 적어 이 일의 카드만 본다. 그냥 두면 SQLite 가 허용한 카드 몇만 장을 다 훑는다.
const LATER: &str = "SELECT COUNT(*) FROM asks WHERE job_id=? AND id>? AND +status='allowed' AND tool_name=? AND tool_input=?";

/// 이런 물음이 남은 일을 찾는 조각 SQL(받은 편지함이 이 일들의 스레드를 함께 본다).
pub fn jobs_sql() -> String {
    format!("SELECT a.job_id FROM asks a WHERE a.{} AND a.decided>{}", WHERE.replace(" AND ", " AND a."), now() - KEEP)
}

/// 일마다 답을 못 받고 지나간 물음(나중 것부터). 뒤에 다시 물어 허락한 것은 뺀다.
pub fn read(s: &Store, jobs: &[i64]) -> HashMap<i64, Vec<Row>> {
    let mut out: HashMap<i64, Vec<Row>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for part in jobs.chunks(800) {
        let sql = format!("SELECT * FROM asks WHERE {WHERE} AND decided>{} AND job_id IN ({}) ORDER BY id DESC", now() - KEEP, marks(part.len()));
        for a in s.q(&sql, rusqlite::params_from_iter(part)) {
            let job = a.i("job_id");
            let new = seen.insert(again::print(job, a.s("tool_name"), &a.json("tool_input")));
            if new && s.n(LATER, (job, a.i("id"), a.s("tool_name"), a.s("tool_input"))) == 0 {
                out.entry(job).or_default().push(a);
            }
        }
    }
    out
}

/// 건너뛴 동작의 이름: '파일 지우기'
fn name(a: &Row) -> String {
    plain::noun(&plain::of_row(a).map_or(a.s("title").to_string(), |p| p.text))
}

fn line(a: &Row) -> String {
    let line = plain::of_row(a).map_or(String::new(), |p| p.line.replace('\n', " · "));
    [name(a), line].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn acts(a: &Row) -> Value {
    json!([{"id": "again", "label": "다시 하기", "call": {"path": format!("/ask/{}/again", a.i("id")), "body": {}}}])
}

/// 마지막 일이 건너뛴 것 가운데 내 차례로 올릴 것 하나.
/// 밖으로 내보내려던 일이거나, 그 때문에 멈췄거나, 못 한 것이 남았을 때만 올린다.
pub fn need(page: &Page, last: &Row) -> Option<Value> {
    let stuck = last.s("status") == "failed" || truthy(&report(last)["missed"]);
    let fits = |a: &&Row| stuck || plain::of_row(a).is_some_and(|p| p.out);
    let open = |a: &&Row| !page.closed.has(&format!("ask:{}", a.i("id")), a.f("decided"));
    page.family(&[last]).iter().filter_map(|j| page.missed.get(j)).flatten().filter(fits).find(open).map(
        |a| json!({"kind": "missed", "text": TEXT, "sub": TEXT, "note": line(a), "acts": acts(a), "ref": format!("ask:{}", a.i("id")), "step": "다시 하기"}),
    )
}

/// 결과 카드에 적을 줄들. 내 차례 카드로 떠 있는 것(shown)은 뺀다.
pub fn lines(rows: &[&Row], shown: &str) -> Vec<Value> {
    let rest = rows.iter().filter(|a| format!("ask:{}", a.i("id")) != shown);
    rest.take(SHOWN).map(|a| json!({"id": "skipped", "state": "held", "text": TEXT, "line": line(a), "acts": acts(a)})).collect()
}

/// 건너뛴 동작을 허락하고 그 일에 이어서 다시 하게 한다. 할 수 없는 때면 false.
pub fn again(app: &A, ask: i64) -> bool {
    let s = &app.store;
    let Some(a) = s.ask(ask).filter(|a| a.s("status") == "expired" && a.b("tool_name")) else { return false };
    let Some(j) = a.oi("job_id").and_then(|j| s.job(j)).filter(|j| ["done", "failed"].contains(&j.s("status"))) else { return false };
    let input = a.json("tool_input");
    let what = Some(st(&input["command"]).to_string()).filter(|c| !c.is_empty()).unwrap_or_else(|| input.to_string());
    let text = format!(
        "앞서 '{}'에 답이 없어서 건너뛴 동작을 사용자가 방금 허락했다. 아래 동작을 글자 그대로 한 번 다시 하고(이미 됐으면 하지 않는다), \
         그 때문에 못 한 것을 마저 끝낸 뒤 같은 형식으로 끝맺어라.\n{what}",
        name(&a)
    );
    again::give(s, j.i("id"), a.s("tool_name"), &input);
    if !crate::work::carry_on(app, &j, &head(&text, 4000), "건너뛴 일 다시 하기") {
        return false;
    }
    super::close::set(s, &format!("ask:{ask}"), true);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_looks_only_at_the_cards_of_that_job() {
        let s = crate::store::memory_store();
        let how: String = s.q(&format!("EXPLAIN QUERY PLAN {}", super::LATER), (1, 1, "Bash", "{}")).iter().map(|r| r.s("detail").to_string()).collect();
        assert!(how.contains("asks_job"), "{how}");
    }
}

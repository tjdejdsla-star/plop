//! 결과가 먼저 나온 일: 다른 AI 의 확인이나 고치기가 남았어도 무엇이 나왔는지부터 보인다.
//! 보고(report)의 early 가 그 표시이고, 일이 끝나면 지운다. 카드는 threads/finish 가 그린다.
use crate::prelude::*;
use crate::result;
use crate::work::followup;

/// 마지막 확인을 하는 중
pub const CHECK: &str = "check";
/// 확인하다 찾은 것을 고치는 중
pub const FIX: &str = "fix";
/// 확인하다 멈춰서, 이어 하면 다시 확인한다
const AGAIN: &str = "again";

/// 방금 끝난 차례의 글을 그 일에 미리 적는다.
pub fn now(s: &Store, jid: i64, text: &str, how: &str) {
    let Some(j) = s.job(jid) else { return };
    let mut last = j.clone();
    last.set("result_text", text);
    show(s, &j, &last, how);
}

/// 마지막 미션의 결과를 프로젝트에 미리 적는다.
pub fn show(s: &Store, p: &Row, last: &Row, how: &str) {
    if p.json("report")["early"] != how {
        write(s, p, last, how);
    }
}

/// 새로 나온 결과. 앞서 보이던 것이 있어도 바꾼다.
pub fn put(s: &Store, jid: i64, text: &str) {
    let Some(j) = s.job(jid) else { return };
    let mut last = j.clone();
    last.set("result_text", text);
    write(s, &j, &last, CHECK);
}

/// 보이던 결과는 그대로 두고 하는 것만 바꾼다.
pub fn mark(s: &Store, jid: i64, how: &str) {
    let mut report = s.job(jid).map(|j| j.json("report")).unwrap_or_default();
    if truthy(&report["early"]) && report["early"] != how {
        report["early"] = json!(how);
        s.update_job(jid, json!({"report": report}));
    }
}

fn write(s: &Store, p: &Row, last: &Row, how: &str) {
    let text = last.s("result_text");
    let d = result::digest(p, text);
    let mut report = if d.report.is_object() { d.report } else { json!({}) };
    report["early"] = json!(how);
    let summary = d.fin.summary.filter(|x| !x.is_empty()).or(last.os("summary").map(String::from));
    let path = d.fin.path.map_or_else(|| last.v("path").clone(), Value::from);
    s.update_job(p.i("id"), json!({"report": report, "summary": summary, "path": path, "result_text": text}));
}

/// 확인하던 일이 멈췄다: 이어 할 때 다시 확인하도록 고친 보고. 확인하던 중이 아니면 None.
pub fn again(j: &Row) -> Option<Value> {
    let mut report = j.json("report");
    if report["early"] != CHECK {
        return None;
    }
    report["early"] = json!(AGAIN);
    Some(report)
}

/// 확인하다 멈춘 일이면 나와 있던 결과. 이어 할 때 다시 하지 않고 확인부터 한다.
pub fn kept(j: &Row) -> Option<String> {
    let text = j.os("result_text").filter(|t| !t.trim().is_empty())?;
    (j.json("report")["early"] == AGAIN && followup::only_goes_on(j)).then(|| text.to_string())
}

/// 다시 하느라 앞의 결과가 더는 맞지 않는다.
pub fn clear(s: &Store, p: i64) {
    let mut report = s.job(p).map(|p| p.json("report")).unwrap_or_default();
    if report.as_object_mut().is_some_and(|r| r.shift_remove("early").is_some()) {
        s.update_job_quiet(p, json!({"report": report}));
    }
}

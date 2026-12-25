//! 대화 AI 에게 건네는 지금 현황(server/worker.py _status_text). "어디까지 됐어?"에 바로 답하게, 어디까지 왔고 무엇을 하는지까지 적는다.
use crate::prelude::*;

const STEPS: [&str; 5] = ["받음", "정리", "작업", "검토", "끝"];

pub(super) fn text(app: &A) -> String {
    format!("{}\n- 지금 시각: {}", so_far(app, false), fmt("%Y-%m-%d %H:%M", now()))
}

/// 시각을 뺀 현황. 밖에서 읽는 글(status.rs)에는 결과 파일의 자리도 적는다.
pub fn so_far(app: &A, files: bool) -> String {
    let all = Value::Object(crate::state::full(app));
    let list = |k: &str| all[k].as_array().cloned().unwrap_or_default();
    let jobs = list("jobs");
    let mut out: Vec<String> = vec![];
    if jobs.is_empty() {
        out.push("- 하는 중이거나 기다리는 일: 없음".into());
    }
    out.extend(jobs.iter().take(12).map(job));
    out.extend(list("asks").iter().take(5).map(|a| format!("- 확인 기다리는 카드: {} / {}", st(&a["title"]), head(st(&a["what"]), 80))));
    out.extend(list("done").iter().take(8).map(|d| done(d, files)));
    let owner = conf::owner_name();
    out.extend(list("mine").iter().filter(|m| !truthy(&m["done"])).take(8).map(|m| format!("- {owner}이(가) 확인할 것: {}", st(&m["title"]))));
    out.extend(crate::schedule::brief(&app.store));
    let names: Vec<String> =
        app.store.q("SELECT name FROM projects WHERE state!='hidden' ORDER BY updated DESC LIMIT 40", []).iter().map(|r| r.s("name").into()).collect();
    if !names.is_empty() {
        out.push(format!("- 사용자의 프로젝트: {}", names.join(", ")));
    }
    let used = |v: &Value| v.as_f64().map(|p| format!("{p:.0}%")).unwrap_or("모름".into());
    out.push(format!("- 사용량: 5시간 {}, 이번 주 {}", used(&all["usage"]["five"]), used(&all["usage"]["week"])));
    out.push(format!("- {}", crate::connectors::line(&app.store)));
    out.join("\n")
}

/// 제목에 이름이 없는 일도 "그 앱 어디까지 됐어?"에 답하게 프로젝트 이름을 붙인다.
fn place(v: &Value) -> String {
    match st(&v["topic"]) {
        "" => String::new(),
        crate::store::FIX_TOPIC => " (프로젝트: plop)".into(),
        t => format!(" (프로젝트: {t})"),
    }
}

fn job(j: &Value) -> String {
    let title = format!("{}{}", st(&j["title"]), place(j));
    let mut step = STEPS.get(int(&j["step"]) as usize).copied().unwrap_or("작업").to_string();
    if truthy(&j["failed"]) {
        let why = Some(st(&j["error"])).filter(|e| !e.is_empty()).unwrap_or("모름");
        return format!("- 멈춤: {title} [{step}] (까닭: {})", head(why, 200));
    }
    if truthy(&j["waiting"]) {
        return format!("- 사용자 답을 기다림: {title} [{step}]");
    }
    if !["running", "planning"].contains(&st(&j["status"])) {
        return format!("- 차례를 기다림: {title} [{step}]");
    }
    let plan: Vec<&Value> = j["plan"].as_array().into_iter().flatten().filter(|p| truthy(&p["t"])).collect();
    if let Some(n) = plan.iter().position(|p| p["s"] == "c") {
        step.push_str(&format!(", {}단계 가운데 {}째: {}", plan.len(), n + 1, head(st(&plan[n]["t"]), 40)));
    }
    let doing = head(st(&j["now"]), 80);
    let doing = if doing.is_empty() { doing } else { format!(" 지금: {doing}") };
    format!("- 하는 중: {title} [{step}]{doing}")
}

fn done(d: &Value, file: bool) -> String {
    let sum = head(st(&d["summary"]), 120);
    let sum = if sum.is_empty() { sum } else { format!(" → {sum}") };
    let at = if file && truthy(&d["path"]) { format!(" (파일: {})", st(&d["path"])) } else { String::new() };
    format!("- 끝냄 {} {}: {}{}{sum}{at}", st(&d["day"]), st(&d["at"]), st(&d["title"]), place(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_job_tells_how_far_it_is() {
        let j = json!({"title": "표지", "topic": "책", "step": 2, "status": "running", "plan": [{"t": "읽기", "s": "d"}, {"t": "그리기", "s": "c"}], "now": "색 고르는 중"});
        assert_eq!(job(&j), "- 하는 중: 표지 (프로젝트: 책) [작업, 2단계 가운데 2째: 그리기] 지금: 색 고르는 중");
        assert_eq!(job(&json!({"title": "표지", "step": 1, "failed": true})), "- 멈춤: 표지 [정리] (까닭: 모름)");
        assert_eq!(job(&json!({"title": "표지", "step": 1, "status": "queued"})), "- 차례를 기다림: 표지 [정리]");
        let d = json!({"day": "2026-12-25", "at": "12:00", "title": "표지", "path": "책/표지.png"});
        assert_eq!(done(&d, true), done(&d, false) + " (파일: 책/표지.png)");
    }
}

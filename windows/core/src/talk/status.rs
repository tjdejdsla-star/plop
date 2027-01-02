//! 대화 AI 에게 건네는 지금 현황(server/worker.py _status_text). "어디까지 됐어?"에 바로 답하게, 어디까지 왔고 무엇을 하는지까지 적는다.
use crate::prelude::*;
use crate::threads;
use regex::Regex;
use std::sync::LazyLock;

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

/// 스레드 전체의 상황을 묻는 말인가. 지금 현황에는 도는 일과 오늘 끝난 일만 있어서, 이때만 모든 스레드를 함께 건넨다.
fn asks_all(said: &str) -> bool {
    static ALL: LazyLock<Regex> = LazyLock::new(|| {
        let (all, what) = ("전체|모든|모두|전부|빠짐\\s*없이|싹", "스레드|쓰레드|프로젝트|작업|상황|현황|진행");
        Regex::new(&format!("(?:{all})[^\\n.?!]{{0,16}}(?:{what})|(?:스레드|쓰레드|프로젝트|작업)[^\\n.?!]{{0,8}}(?:{all}|다 )")).unwrap()
    });
    static WHAT: LazyLock<Regex> = LazyLock::new(|| Regex::new("상황|현황|진행|어디까지|어떻게 (?:돼|되)|파악|정리|요약|훑").unwrap());
    static ONE: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?:이|그|여기|지금) ?(?:스레드|쓰레드|프로젝트|작업)").unwrap());
    ALL.is_match(said) && WHAT.is_match(said) && !ONE.is_match(said)
}

/// 스레드 전체를 묻는 말이면 열린 스레드 모두의 제목·상태·마지막 한 줄. here 는 묻고 있는 스레드.
pub(super) fn threads_asked(s: &Store, said: &str, here: Option<i64>) -> Option<String> {
    if !asks_all(said) {
        return None;
    }
    let rows = s.q("SELECT * FROM threads WHERE state!='hidden' AND archived_at IS NULL AND id!=? ORDER BY updated DESC", [here.unwrap_or(0)]);
    // 카드가 많아도 한 번에 읽어 두는 양만 제한하고 오래된 대화까지 싣는다.
    let mut lines = Vec::with_capacity(rows.len());
    for part in rows.chunks(300) {
        lines.extend(threads::card::cards(s, part).iter().map(thread));
    }
    Some(format!(
        "[열린 스레드 모두 · {}개]\n{}\n\
         (사용자는 스레드 전체를 묻고 있다. 위 줄을 하나도 빼지 말고 프로젝트별로 묶어 제목과 지금 상태를 모두 적는다. \
         내 차례와 멈춘 것을 맨 앞에 두고, 끝난 것과 대화만 한 것은 짧게 적되 제목은 남긴다. 여기 있는 것으로 바로 답하고 일로 넘기지 않는다. \
         정리한 것을 파일로 만들거나 다른 곳에 적어 달라고 했을 때만 일로 넘긴다.)\n\n",
        lines.len(),
        lines.join("\n")
    ))
}

fn thread(c: &Value) -> String {
    let home = c["project"].as_str().or(c["cand"].as_str()).unwrap_or("프로젝트 없음");
    let title = st(&c["title"]);
    let last = [&c["sub"], &c["last"]].into_iter().map(|v| one_line(st(v))).find(|t| !t.is_empty() && t != title && t != "대화").unwrap_or_default();
    let last = if last.is_empty() { last } else { format!(" → {}", head(&last, 80)) };
    format!("- [{home}] {title} · {}{last}", st(&c["state"]))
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
    let plan: Vec<_> = crate::store::progress_steps(j["plan"].as_array().map_or(&[], Vec::as_slice)).collect();
    if let Some(n) = plan.iter().position(|p| p["s"] == "c") {
        step.push_str(&format!(", {}단계 가운데 {}째: {}", plan.len(), n + 1, crate::threads::text::step_name(st(&plan[n]["t"]))));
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
    fn asking_about_every_thread_brings_them_all() {
        let s = crate::store::memory_store();
        let here = threads::open(&s, None, "물어보는 곳");
        let all: Vec<String> = (0..130).map(|n| format!("줄 {n}번째 이야기")).collect();
        for title in &all {
            let t = threads::open(&s, None, title);
            s.x("UPDATE threads SET updated=? WHERE id=?", (now() - 40.0 * 86400.0, t));
        }
        for said in ["스레드 전체 상황 파악해서 업데이트해", "모든 스레드 진행 상황 정리해 줘", "작업 전부 어디까지 됐어?", "전체 현황 알려 줘"]
        {
            let told = threads_asked(&s, said, Some(here)).expect(said);
            assert!(all.iter().all(|t| told.contains(&format!("] {t} · "))), "{told}");
            assert!(!told.contains("물어보는 곳") && told.contains("모두 · 130개"));
        }
        for said in ["이 스레드 전체 정리해 줘", "표지 전체를 파란색으로 해 줘", "지금 뭐 해?", "진행 상황 알려 줘"] {
            assert_eq!(threads_asked(&s, said, None), None, "{said}");
        }
    }

    #[test]
    fn older_threads_are_not_lost_after_the_first_page() {
        let s = crate::store::memory_store();
        let oldest = threads::open(&s, None, "차 재료");
        threads::attach(&s, "talk", s.add_talk("hub", "녹차와 국화예요.", true, json!({})), oldest);
        for n in 1..=300 {
            threads::open(&s, None, &format!("열린 대화 {n}"));
        }
        let hidden = threads::open(&s, None, "숨긴 대화");
        let archived = threads::open(&s, None, "보관한 대화");
        s.x("UPDATE threads SET state='hidden' WHERE id=?", [hidden]);
        s.x("UPDATE threads SET archived_at=? WHERE id=?", (now(), archived));
        let told = threads_asked(&s, "스레드 전체 상황 파악해서 업데이트해", None).unwrap();
        assert!(told.contains("녹차와 국화예요.") && told.contains("모두 · 301개"));
        assert!(!told.contains("숨긴 대화") && !told.contains("보관한 대화"));
    }

    #[test]
    fn progress_skips_past_rounds() {
        let j = json!({"status":"running","plan":[{"t":"처음","s":"d"}, {"t":"수정","s":"d","followup":1},
                                                  {"t":"확인","s":"c","followup":1}, {"t":"저장","s":"w","followup":1}]});
        assert!(job(&j).contains("3단계 가운데 2째: 확인"));
    }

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

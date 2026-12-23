//! 만들어 둔 PR 이 바뀌었는지 때마다 보고 그 일의 스레드에 한 줄 남긴다(server/gitpr.py 의 watch_once).
//! 보기만 한다. 고친 커밋을 저절로 올리지 않는다.
use super::{auto, gh, look};
use crate::prelude::*;
use crate::site::rec;
use crate::{talk, threads};

pub fn tick(app: &A) {
    if conf::get()["gitpr"]["off"] == true || gh::program(app).is_none() {
        return;
    }
    let open = |s: &rec::Site| s.pr_number.is_some() && !["merged", "closed"].contains(&st(&s.pr_last["state"]));
    let jobs: Vec<(i64, rec::Site)> = rec::jobs().into_iter().flat_map(|job| rec::load(job).sites.into_iter().filter(open).map(move |s| (job, s))).collect();
    if jobs.is_empty() || !gh::ready(app) {
        return;
    }
    for (job, s) in jobs {
        let Ok(v) = look::view(app, &s) else { continue };
        if let Some(line) = news(&s.pr_last, &v) {
            app.store.note_quiet(job, &line);
            tell(app, job, &line);
        }
        look::keep(app, job, &s, &v);
        if v["state"] == "merged" {
            crate::site::merged_outside(app, job, &s.origin);
        }
        auto::run(app, job, &s, &v);
        app.store.changed();
    }
}

/// 그 일의 스레드에 한 줄 말한다.
pub fn tell(app: &A, job: i64, line: &str) {
    if let Some(thread) = threads::of(&app.store, "job", job) {
        let id = talk::say(app, line, json!({"pr": job}));
        threads::attach(&app.store, "talk", id, thread);
    }
}

/// 지난번과 달라진 것 한 줄. 처음 본 것은 기준으로만 삼는다.
fn news(last: &Value, v: &Value) -> Option<String> {
    let n = &v["number"];
    if last.is_null() {
        return None;
    }
    match (st(&v["state"]), st(&v["checks"])) {
        ("merged", _) => Some(format!("합쳐졌어요 · PR #{n}")),
        ("closed", _) => Some(format!("PR #{n} 이 닫혔어요")),
        (_, "pass") if last["checks"] != "pass" => Some(format!("검사를 통과했어요 · PR #{n}")),
        (_, "fail") if last["checks"] != "fail" => Some(format!("검사가 실패했어요 · PR #{n}")),
        _ if int(&v["reviews"]) > int(&last["reviews"]) => Some(format!("리뷰가 달렸어요 · PR #{n}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_is_news() {
        let was = json!({"number": 7, "state": "open", "checks": "running", "reviews": 0});
        let now = |state: &str, checks: &str, reviews: i64| json!({"number": 7, "state": state, "checks": checks, "reviews": reviews});
        assert_eq!(news(&Value::Null, &now("open", "fail", 1)), None);
        assert_eq!(news(&was, &now("open", "running", 0)), None);
        assert_eq!(news(&was, &now("open", "pass", 0)).as_deref(), Some("검사를 통과했어요 · PR #7"));
        assert_eq!(news(&was, &now("open", "running", 1)).as_deref(), Some("리뷰가 달렸어요 · PR #7"));
        assert_eq!(news(&was, &now("merged", "pass", 0)).as_deref(), Some("합쳐졌어요 · PR #7"));
    }
}

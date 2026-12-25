//! 한도 안내를 적고, 화면에 보일 사용량을 만든다.
use super::*;
use crate::engines::Window;

fn window(kind: &str, pct: f64, reset: Option<f64>) -> Window {
    Window { kind: kind.into(), pct, reset, ..Default::default() }
}

#[test]
fn the_official_numbers_replace_what_was_heard() {
    let app = crate::engines::test_app();
    let later = now() + 7200.0;
    heard(app, "claude-7", &json!({"rate_limit_info": {"rateLimitType": "seven_day_fable", "status": "rejected", "resetsAt": later, "utilization": 1.0}}));
    assert!(is_full(&limit(app, "week_fable", "claude-7")));
    limits::official(app, "claude-7", &[window("five", 1.0, Some(later)), window("week", 40.0, Some(later))]);
    assert_eq!(limit(app, "five", "claude-7")["pct"], 1);
    assert!(!is_full(&limit(app, "week_fable", "claude-7")));
    let (shown, seen) = limits::windows(app, "claude-7");
    assert_eq!(shown.iter().map(|w| st(&w["name"])).collect::<Vec<_>>(), ["5시간", "이번 주"]);
    assert!(seen > 0.0);
}

#[test]
fn an_old_full_mark_is_dropped_when_the_page_cannot_be_read() {
    let app = crate::engines::test_app();
    heard(app, "claude-8", &json!({"rate_limit_info": {"rateLimitType": "seven_day", "status": "rejected", "resetsAt": now() + 7200.0}}));
    limits::official(app, "claude-8", &[]);
    assert!(is_full(&limit(app, "week", "claude-8")), "방금 거절된 것은 믿는다");
    let mut old = limit(app, "week", "claude-8");
    old["seen"] = json!(now() - 4000.0);
    app.store.set("limit_week:claude-8", old);
    limits::official(app, "claude-8", &[]);
    assert!(!is_full(&limit(app, "week", "claude-8")));
}

#[test]
fn changes_of_the_limit_are_written_down_once() {
    let app = crate::engines::test_app();
    let later = now() + 7200.0;
    for used in [0.3, 0.3, 0.4] {
        limits::note(app, "week", "claude", &json!({"utilization": used, "resetsAt": later}), false);
    }
    limits::note(app, "week", "claude-7", &json!({"utilization": 0.9, "resetsAt": later}), false);
    let kept: Vec<i64> = app.store.q("SELECT pct FROM limit_log WHERE reset=? ORDER BY id", [later]).iter().map(|r| r.i("pct")).collect();
    assert_eq!(kept, [30, 40]);
}

#[test]
fn what_a_job_took_from_the_limit_is_learned_from_the_notices() {
    let app = crate::engines::test_app();
    let (s, t) = (&app.store, now());
    let later = t + 90_000.0;
    for i in 0..4 {
        s.x("INSERT INTO limit_log(at,kind,pct,reset) VALUES(?,'five',?,?)", (t - 4000.0 + 1000.0 * i as f64, 10 + 4 * i, later));
        s.x(
            "INSERT INTO runs(kind,engine,started,finished,cost) VALUES('work','claude',?,?,2.0)",
            (t - 3900.0 + 1000.0 * i as f64, t - 3800.0 + 1000.0 * i as f64),
        );
    }
    assert_eq!(limits::share(s, "five", 1.0), None);
    limits::note(app, "five", "claude", &json!({"utilization": 0.26, "resetsAt": later}), false);
    let share = limits::share(s, "five", 1.0).unwrap();
    assert!((2.0..2.6).contains(&share), "2 를 쓸 때마다 4% 씩 올랐다: {share}");
}

#[test]
fn a_month_is_added_up_by_day_model_and_project() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    let job = |parent: Option<i64>| s.add_job(crate::store::NewJob { title: "표 만들기".into(), parent, ..Default::default() });
    let (a, b) = (job(None), job(None));
    let part = job(Some(a));
    let t = crate::threads::open(s, Some("여행"), "표");
    crate::threads::attach(s, "job", a, t);
    let run = |job: i64, days_ago: f64, tokens: i64, model: &str| {
        let sql = "INSERT INTO runs(job_id,kind,started,input_tokens,output_tokens,cost,engine,model) VALUES(?,'work',?,?,1,0.5,'claude',?)";
        s.x(sql, (job, now() - days_ago * 86400.0, tokens - 1, model));
    };
    run(a, 0.0, 100, "opus");
    run(part, 0.0, 300, "opus");
    run(b, 20.0, 50, "");
    let v = p.call("GET", "/usage/report?days=30", Value::Null).unwrap();
    assert_eq!(v["total"], json!({"runs": 3, "tokens": 450, "cost": 1.5}));
    assert_eq!((v["by_day"].as_array().unwrap().len(), &v["by_day"][1]["day"]), (2, &json!(day(now()))));
    assert_eq!(v["by_model"][1], json!({"runs": 1, "tokens": 50, "cost": 0.5, "engine": "claude", "model": "(기본)"}));
    assert_eq!(v["by_project"][0], json!({"runs": 2, "tokens": 400, "cost": 1.0, "project": "여행", "jobs": 1}), "나눠 돈 일은 하나로 센다");
    assert_eq!(p.call("GET", "/usage/report", Value::Null).unwrap()["total"]["runs"], 2);
    assert_eq!(p.call("GET", "/usage/report?days=8", Value::Null), Err(400));
}

#[test]
fn a_plan_says_until_when_its_ai_rests() {
    let app = crate::engines::test_app();
    let plan = |v: &Value| v["plans"].as_array().unwrap().iter().find(|p| p["ai"] == "claude").cloned().unwrap();
    assert!(plan(&plans::build(app))["cool"].is_null());
    crate::engines::rest(app, "claude", now() + 3600.0, "한도");
    assert!(plan(&plans::build(app))["cool"].is_string());
}

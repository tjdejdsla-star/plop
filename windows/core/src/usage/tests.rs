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

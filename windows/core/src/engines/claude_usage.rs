//! Claude 의 공식 사용량 글("/usage")에서 한도 창을 읽는다(server/usage.py). 글이라 모양이 바뀔 수 있어, 아는 줄만 읽는다.
use super::Window;
use crate::util::local_now;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;
use std::sync::LazyLock;

/// "Current session: 12% used · resets 3:30pm (Asia/Seoul)", "Current week (Fable): 40% used · resets Dec 10 at 1am (…)"
pub fn windows(text: &str) -> Vec<Window> {
    static LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?im)^\s*Current (session|week)(?:\s*\(([^)]+)\))?\s*:\s*(\d+(?:\.\d+)?)\s*%\s*used\b(.*)$").unwrap());
    static RESET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bresets?\s+([^·|]+)").unwrap());
    let one = |c: regex::Captures| {
        let model = c.get(2).map(|m| m.as_str().trim().to_lowercase()).filter(|m| !m.starts_with("all")).unwrap_or_default();
        let (kind, name) = match (c[1].eq_ignore_ascii_case("session"), model.as_str()) {
            (true, _) => ("five".to_string(), "5시간"),
            (false, "") => ("week".to_string(), "이번 주"),
            (false, m) => (format!("week_{}", m.split_whitespace().next().unwrap_or(m)), "이번 주"),
        };
        let reset = RESET.captures(&c[4]).and_then(|r| when(&r[1], local_now().naive_local()));
        Some(Window {
            kind,
            name: name.into(),
            group: model,
            pct: c[3].parse().ok()?,
            reset: reset.and_then(|t| Some(t.and_local_timezone(Local).earliest()?.timestamp() as f64)),
        })
    };
    LINE.captures_iter(text).filter_map(one).collect()
}

/// "Dec 10 at 1am (Asia/Seoul)", "3:30pm" → 그때. 괄호 안의 시간대는 늘 이 PC 의 것이라 보지 않는다.
fn when(text: &str, now: NaiveDateTime) -> Option<NaiveDateTime> {
    static AT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^\s*(?:([a-z]{3})[a-z]*\s+(\d{1,2}),?\s+(?:at\s+)?)?(\d{1,2})(?::(\d{2}))?\s*([ap])m\b").unwrap());
    let c = AT.captures(text)?;
    let hour = c[3].parse::<u32>().ok()? % 12 + if c[5].eq_ignore_ascii_case("p") { 12 } else { 0 };
    let time = NaiveTime::from_hms_opt(hour, c.get(4).map_or(Some(0), |m| m.as_str().parse().ok())?, 0)?;
    let Some(month) = c.get(1) else {
        let today = now.date().and_time(time);
        return Some(if today <= now { today + Duration::days(1) } else { today });
    };
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month = MONTHS.iter().position(|m| month.as_str().eq_ignore_ascii_case(m))? as u32 + 1;
    let at = |year: i32| Some(NaiveDate::from_ymd_opt(year, month, c[2].parse().ok()?)?.and_time(time));
    // 지난 날짜면 해를 넘긴 것이다(12월에 본 1월)
    at(now.year()).filter(|t| *t > now - Duration::days(2)).or_else(|| at(now.year() + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_official_page_is_read_line_by_line() {
        let text = "You are using your subscription\n\nCurrent session: 12% used · resets 3:30pm (Asia/Seoul)\n\
                    Current week (all models): 40.5% used · resets Dec 10 at 1am (Asia/Seoul)\nCurrent week (Fable): 7% used\nExtra usage: off";
        let w = windows(text);
        let kinds: Vec<(&str, f64)> = w.iter().map(|w| (w.kind.as_str(), w.pct)).collect();
        assert_eq!(kinds, [("five", 12.0), ("week", 40.5), ("week_fable", 7.0)]);
        assert!(w[0].reset.is_some() && w[2].reset.is_none());
        assert!(windows("Something new").is_empty());
    }

    #[test]
    fn a_reset_is_always_ahead() {
        let day = |y, m, d, h, min| NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap();
        let now = day(2026, 12, 23, 16, 0);
        assert_eq!(when("3:30pm (Asia/Seoul)", now), Some(day(2026, 12, 24, 15, 30)));
        assert_eq!(when("11pm", now), Some(day(2026, 12, 23, 23, 0)));
        assert_eq!(when("12am", now), Some(day(2026, 12, 24, 0, 0)));
        assert_eq!(when("Jan 2 at 1am (Asia/Seoul)", now), Some(day(2027, 1, 2, 1, 0)));
        assert_eq!(when("Dec 24, 1:05am", now), Some(day(2026, 12, 24, 1, 5)));
        assert_eq!(when("soon", now), None);
    }
}

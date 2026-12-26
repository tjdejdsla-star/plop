//! 언제 도는지. {"at": ["07:30"], "days": "1-5"} 또는 {"every": 초, "hours": "7-18", "days": "1-7"}. 요일은 1(월)~7(일).
use crate::prelude::*;
use chrono::{Datelike, Local, TimeZone, Timelike};

const DAY: i64 = 86400;
/// 정한 시각에 PC 가 꺼져 있었으면 이 안에 켜질 때만 늦게라도 돈다
const LATE: f64 = 2.0 * 3600.0;
const DAYS: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];

/// "7-18", "1,3,5" → 숫자들. 비었거나 틀리면 모두.
pub fn span(v: &Value, lo: u32, hi: u32) -> Vec<u32> {
    let text = st(v).replace(' ', "");
    let mut got: Vec<u32> = vec![];
    for part in text.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
            got.extend((lo..=hi).filter(|n| (a..=b).contains(n)));
        }
    }
    got.sort_unstable();
    got.dedup();
    if got.is_empty() {
        (lo..=hi).collect()
    } else {
        got
    }
}

/// "7:30" → (7, 30)
pub fn clock(v: &str) -> Option<(u32, u32)> {
    let (h, m) = v.split_once(':')?;
    let read = |s: &str, max: u32| s.parse::<u32>().ok().filter(|n| !s.starts_with('+') && *n < max);
    Some((read(h, 24)?, read(m, 60).filter(|_| m.len() == 2)?))
}

/// 정한 시각들.
fn times(w: &Value) -> Vec<(u32, u32)> {
    w["at"].as_array().into_iter().flatten().filter_map(|v| clock(st(v))).collect()
}

fn every(w: &Value) -> i64 {
    Some(int(&w["every"])).filter(|n| *n > 0).unwrap_or(DAY)
}

/// 지금 돌 차례인가. last 는 정해진 때 마지막으로 돈 시각(없으면 0), fetches 는 명령으로 새 자료를 살피는 기능인가.
pub fn due(w: &Value, fetches: bool, at: f64, last: f64) -> bool {
    let Some(t) = Local.timestamp_opt(at as i64, 0).single() else { return false };
    if !span(&w["days"], 1, 7).contains(&t.weekday().number_from_monday()) {
        return false;
    }
    if w["at"].as_array().is_some_and(|l| !l.is_empty()) {
        let today = |(h, m): (u32, u32)| t.with_hour(h)?.with_minute(m)?.with_second(0).map(|t| t.timestamp() as f64);
        return times(w).into_iter().filter_map(today).any(|due| due <= at && at < due + LATE && last < due);
    }
    let often = if fetches && int(&w["every"]) <= 0 { 1800 } else { every(w) };
    span(&w["hours"], 0, 23).contains(&t.hour()) && at - last >= often.max(300) as f64
}

/// 한 차례의 이름. 같은 차례에 두 번 돌지 않게 한다.
pub fn slot(w: &Value, at: f64) -> String {
    let (day, now) = (crate::util::day(at), clock(&hm(at)));
    let mut past: Vec<(u32, u32)> = times(w).into_iter().filter(|t| Some(*t) <= now).collect();
    past.sort_unstable();
    if w["at"].as_array().is_some_and(|l| !l.is_empty()) {
        return format!("at:{day}-{}", past.last().map_or("early".into(), |(h, m)| format!("{h:02}:{m:02}")));
    }
    let every = every(w);
    if every < DAY {
        format!("every:{}", at as i64 / every.max(300))
    } else {
        format!("day:{day}")
    }
}

/// 사람이 읽는 때: "평일 07:30"
pub fn label(w: &Value) -> String {
    let days = span(&w["days"], 1, 7);
    let day = match &days[..] {
        [1, 2, 3, 4, 5, 6, 7] => "매일".to_string(),
        [1, 2, 3, 4, 5] => "평일".into(),
        [6, 7] => "주말".into(),
        some => format!("{}요일", some.iter().map(|d| DAYS[*d as usize - 1]).collect::<Vec<_>>().join("·")),
    };
    let at: Vec<&str> = w["at"].as_array().into_iter().flatten().map(st).collect();
    if !at.is_empty() {
        return format!("{day} {}", at.join(", "));
    }
    let often = match every(w) {
        n if n >= 2 * DAY => format!("{}일마다", n / DAY),
        n if n >= DAY => "하루 한 번".into(),
        n if n % 3600 == 0 => format!("{}시간마다", n / 3600),
        n => format!("{}분마다", n / 60),
    };
    let hours = span(&w["hours"], 0, 23);
    let (from, to) = (hours[0], hours[hours.len() - 1] + 1);
    if hours.len() == 24 {
        format!("{day} {often}")
    } else {
        format!("{day} {from}시~{to}시 {often}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-07 은 월요일
    fn at(day: u32, h: u32, m: u32) -> f64 {
        Local.with_ymd_and_hms(2026, 12, day, h, m, 0).unwrap().timestamp() as f64
    }

    #[test]
    fn it_runs_in_its_hours_and_not_too_often() {
        let w = json!({"every": 1200, "hours": "7-18", "days": "1-5"});
        let ten = at(7, 10, 0);
        assert!(due(&w, true, ten, 0.0) && due(&w, true, ten, ten - 1300.0) && !due(&w, true, ten, ten - 600.0));
        assert!(!due(&w, true, at(12, 10, 0), 0.0), "주말");
        assert!(!due(&w, true, at(7, 20, 0), 0.0), "밤");
        assert!(due(&json!({}), true, ten, ten - 1900.0) && !due(&json!({}), false, ten, ten - 1900.0), "살피는 명령이 없으면 하루 한 번");
    }

    #[test]
    fn a_set_time_comes_once_and_not_too_late() {
        let w = json!({"at": ["08:00"]});
        let eight = at(7, 8, 0);
        assert!(due(&w, false, eight + 60.0, 0.0) && !due(&w, false, eight + 120.0, eight + 60.0));
        assert!(!due(&w, false, eight - 60.0, 0.0) && !due(&w, false, eight + 3.0 * 3600.0, 0.0));
        let twice = json!({"at": ["07:30", "18:00"]});
        assert_eq!((slot(&twice, at(7, 9, 0)), slot(&twice, at(7, 19, 0))), ("at:2026-12-07-07:30".into(), "at:2026-12-07-18:00".into()));
        assert_eq!(slot(&json!({"every": 86400}), eight), "day:2026-12-07");
    }

    #[test]
    fn people_read_when_it_runs() {
        for (w, want) in [
            (json!({"at": ["07:30"], "days": "1-5"}), "평일 07:30"),
            (json!({"at": ["08:00", "18:00"]}), "매일 08:00, 18:00"),
            (json!({"at": ["09:00"], "days": "1,3"}), "월·수요일 09:00"),
            (json!({"every": 3600, "hours": "8-19", "days": "1-5"}), "평일 8시~20시 1시간마다"),
            (json!({"every": 5400}), "매일 90분마다"),
            (json!({"every": 172800}), "매일 2일마다"),
            (json!({}), "매일 하루 한 번"),
        ] {
            assert_eq!(label(&w), want);
        }
    }
}

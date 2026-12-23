//! 언제까지인지 읽는다(server/schedule.py _until_of, workmore.py read_until). 끝은 그날의 마지막 순간이다.
use super::ko;
use super::rule::{last_day, next_month, weekday};
use super::zone::Zone;
use super::{read, Rule};
use crate::util::one_line;
use chrono::{Datelike, Duration, NaiveDate};
use regex::Regex;
use std::sync::LazyLock;

fn end(d: NaiveDate) -> Option<f64> {
    d.and_hms_opt(23, 59, 59).map(|t| Zone::Here.epoch(t))
}

/// "이번 주", "다음 달", "연말", "12월 31일", "20일"의 끝. 지난 날이면 다음에 오는 그날.
pub fn until(words: &str, now: f64) -> Option<f64> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\d{1,2})\s*월\s*)?(\d{1,2})\s*일").unwrap());
    let (w, today) = (one_line(words), Zone::Here.wall(now).date());
    let (y, m) = (today.year(), today.month());
    let later = w.starts_with("다음");
    if w.ends_with('주') {
        return end(today + Duration::days(if later { 13 } else { 6 } - i64::from(weekday(today))));
    }
    if w.ends_with('달') {
        let (y, m) = if later { next_month(y, m) } else { (y, m) };
        return end(NaiveDate::from_ymd_opt(y, m, last_day(y, m))?);
    }
    if w == "올해" || w == "연말" {
        return end(NaiveDate::from_ymd_opt(y, 12, 31)?);
    }
    let c = DATE.captures(&w)?;
    let day = c[2].parse().ok()?;
    let tries = match c.get(1).and_then(|m| m.as_str().parse().ok()) {
        Some(month) => [(y, month), (y + 1, month)],
        None => [(y, m), next_month(y, m)],
    };
    tries.iter().filter_map(|(y, m)| end(NaiveDate::from_ymd_opt(*y, *m, day)?)).find(|t| *t > now)
}

/// 화면이나 API 가 보낸 끝("2026-12-31", "다음 주 금요일", "이번 달까지") → 그날의 끝.
pub fn day_end(text: &str, now: f64) -> Option<f64> {
    let t = text.trim();
    let t = ["까지만", "전까지", "까지"].iter().find_map(|s| t.strip_suffix(s)).unwrap_or(t).trim();
    if let Ok(day) = t.parse::<NaiveDate>() {
        return end(day);
    }
    if let Some(at) = until(t, now) {
        return Some(at);
    }
    let when = read(t, now).or_else(|| ko::read(&format!("{t} 23시 59분"), now))?;
    if when.rule != Rule::once() {
        return None;
    }
    end(Zone::Here.wall(when.next).date())
}

//! 말로 적은 때를 읽고 말한다(server/when.py, when_en.py). 셈만 한다: 지금이 언제인지는 부르는 쪽이 준다.
mod due;
mod en;
mod extra;
mod ko;
pub mod rule;
pub mod say;
mod scan;
#[cfg(test)]
mod tests;
mod until;
mod zone;

pub use due::{dates_in_words, due, Due};
pub use rule::{Event, Rule};
pub use scan::{count, NUMBERS};
pub use until::{day_end, until};
pub use zone::Zone;

use chrono::{DateTime, NaiveDateTime};

/// 언제 하는지: 규칙과 다음 차례.
#[derive(Clone, Debug, PartialEq)]
pub struct When {
    pub rule: Rule,
    pub next: f64,
}

/// 글에서 찾은 때와, 때를 뗀 나머지 글.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub when: When,
    pub rest: String,
    /// "예약해 줘"라고 분명히 적었나
    pub lenient: bool,
}

/// 글에 때가 분명히 있으면 읽는다.
pub fn find(text: &str, now: f64) -> Option<Found> {
    find_in(text, now, false)
}

pub(super) fn find_in(text: &str, now: f64, booking: bool) -> Option<Found> {
    ko::find(text, now, booking).or_else(|| if en::fits(text) { en::find(text, now) } else { None })
}

/// 글 전체가 때일 때 읽는다. "2026-11-29T08:00"처럼 적은 것도 받는다.
pub fn read(phrase: &str, now: f64) -> Option<When> {
    if let Some(at) = at(phrase.trim()) {
        return (at > now).then(|| When { rule: Rule::once(), next: at });
    }
    ko::read(phrase, now).or_else(|| if en::fits(phrase) { en::read(phrase, now) } else { None })
}

/// 적힌 그대로의 때(2026-01-02 15:04, 그날, RFC 3339).
pub fn at(t: &str) -> Option<f64> {
    if let Ok(at) = DateTime::parse_from_rfc3339(t) {
        return Some(at.timestamp() as f64);
    }
    let day = || t.parse::<chrono::NaiveDate>().ok().map(|d| d.and_time(chrono::NaiveTime::MIN));
    let wall = ["%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"];
    wall.iter().find_map(|f| NaiveDateTime::parse_from_str(t, f).ok()).or_else(day).map(|at| Zone::Here.epoch(at))
}

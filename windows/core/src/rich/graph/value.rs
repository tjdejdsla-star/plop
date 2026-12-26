//! 칸에 적힌 글을 수와 때로 읽기.
use chrono::{Datelike, NaiveDate};
use fancy_regex::{Captures, Regex};
use std::sync::LazyLock;

const MISSING: [&str; 15] = ["", "-", "–", "—", "·", "?", "없음", "모름", "미정", "n/a", "na", "nan", "null", "none", "x"];
pub const CASH: [char; 5] = ['$', '€', '£', '¥', '₩'];

rx! {
    PIECE = r"([0-9][0-9,]*(?:\.[0-9]+)?|\.[0-9]+)\s*([조억만천백]+(?![가-힣]*분기))?";
    // 1.2.3, 2026-12-01, 010-1234-5678 은 수가 아니다
    BROKEN = r"^(?:\.[0-9]|[-/][0-9]+[-/][0-9])";
    THOUSANDS = r"^([kKMB])(?![A-Za-z가-힣])";
    SPAN = r"^(?:([0-9]+(?:\.[0-9]+)?)\s*시간)?\s*(?:([0-9]+(?:\.[0-9]+)?)\s*분)?\s*(?:([0-9]+(?:\.[0-9]+)?)\s*초)?$";
    DATE = r"^'?([0-9]{4})\s*[-./년]\s*([0-9]{1,2})\s*(?:[-./월]\s*(?:([0-9]{1,2})\s*일?)?)?(?:\s*\([^)]*\))?$";
    DAY = r"^([0-9]{1,2})\s*(?:/|월|\.)\s*([0-9]{1,2})\s*일?\.?(?:\s*\([^)]*\))?$";
    MONTH = r"^([0-9]{1,2})월(?:\s*(초|중순|말))?$";
    YEAR = r"^([12][0-9]{3})년?$";
    CLOCK = r"(?i)^(?:(오전|오후|AM|PM)\s*)?([0-9]{1,2})(?::([0-9]{2})|시(?:\s*([0-9]{1,2})분|\s*(반))?)\s*(AM|PM)?$";
    NTH = r"(?i)^(?:(D)\s*([-+]\s*[0-9]+)|([0-9]+)\s*(주|일|개월|달|년|회|단계|day|week|month)\s*(?:차|째)?|(day|week|month)\s*([0-9]+))$";
    FLOW = r"^(?:[월화수목금토일](?:요일)?|(?:[0-9]{2,4}년?\s*)?(?:[0-9]분기|Q[0-9]|[상하]반기)|[0-9]{2}년|그저께|어제|오늘|내일|모레|(?:지난|이번|다음)\s*(?:주|달|해|분기|학기)|작년|올해|내년)$";
    NAMED = r"(?i)^(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec|mon|tue|wed|thu|fri|sat|sun)[a-z]*\.?(?:\s*[0-9]+)?$";
}

/// 비워 둔 것과 같은 말인가.
pub fn blank(s: &str) -> bool {
    MISSING.contains(&s.to_lowercase().as_str())
}

pub fn mark(c: char) -> Option<f64> {
    Some(match c {
        '조' => 1e12,
        '억' => 1e8,
        '만' => 1e4,
        '천' => 1e3,
        '백' => 1e2,
        _ => return None,
    })
}

/// "1억 2,000만", "약 3.5%", "(120)", "1.2K", "2시간 30분"(분) 도 읽는다.
pub fn number(s: &str) -> Option<f64> {
    let s = s.trim().replace(['−', '–', '－'], "-");
    if blank(&s) {
        return None;
    }
    if let Some(v) = span(s.trim_start_matches(['약', '+', '-', ' '])) {
        return Some(if s.starts_with('-') { -v } else { v });
    }
    let s = s.as_str();
    let first = PIECE.captures(s).ok()??;
    if BROKEN.is_match(&s[first.get(1)?.end()..]).ok()? {
        return None;
    }
    let mut at = first.get(0)?.start();
    let minus = s[..at].trim_end_matches(|c| c == ' ' || CASH.contains(&c)).ends_with('-') || s.starts_with('(') && s.ends_with(')');
    let (mut total, mut piece) = (0.0, Some(first));
    while let Some(m) = piece.take() {
        let all = m.get(0)?;
        if !s[at..all.start()].trim().is_empty() {
            break;
        }
        let marks = m.get(2).map_or("", |x| x.as_str());
        total += marks.chars().filter_map(mark).fold(m[1].replace(',', "").parse::<f64>().ok()?, |v, by| v * by);
        at = all.end();
        if !marks.is_empty() {
            piece = PIECE.captures_from_pos(s, at).ok()?;
        }
    }
    if let Some(m) = THOUSANDS.captures(&s[at..]).ok()? {
        total *= match &m[1] {
            "M" => 1e6,
            "B" => 1e9,
            _ => 1e3,
        };
    }
    (total < 1e18).then_some(if minus { -total } else { total })
}

/// 걸린 시간을 분으로.
fn span(s: &str) -> Option<f64> {
    let m = SPAN.captures(s).ok()??;
    let n = |i| m.get(i).and_then(|x| x.as_str().parse::<f64>().ok());
    (n(1).or(n(2)).or(n(3))).map(|_| n(1).unwrap_or(0.0) * 60.0 + n(2).unwrap_or(0.0) + n(3).unwrap_or(0.0) / 60.0)
}

/// 때의 갈래. 갈래가 같은 것끼리만 견준다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Date,
    /// 해를 적지 않은 달과 날
    Day,
    Year,
    Clock,
    /// 3주차, D-7
    Nth(String),
}

impl Kind {
    /// 해나 자정을 넘기면 더할 것
    pub fn turn(&self) -> Option<f64> {
        match self {
            Kind::Day => Some(366.0),
            Kind::Clock => Some(1440.0),
            _ => None,
        }
    }
}

pub type Moment = (Kind, f64);

pub fn when(s: &str) -> Option<Moment> {
    let s = s.trim().trim_matches(['(', ')']);
    let caps = |r: &Regex| r.captures(s).ok().flatten();
    if let Some(m) = caps(&DATE) {
        let d = m.get(3).map_or(Some(1), |x| x.as_str().parse().ok())?;
        return Some((Kind::Date, day(m[1].parse().ok()?, m[2].parse().ok()?, d)?));
    }
    if let Some(m) = caps(&DAY) {
        return Some((Kind::Day, day(2024, m[1].parse().ok()?, m[2].parse().ok()?)?));
    }
    if let Some(m) = caps(&MONTH) {
        let d = match m.get(2).map(|x| x.as_str()) {
            Some("중순") => 15,
            Some("말") => 28,
            _ => 1,
        };
        return Some((Kind::Day, day(2024, m[1].parse().ok()?, d)?));
    }
    if let Some(m) = caps(&YEAR) {
        return Some((Kind::Year, m[1].parse().ok()?));
    }
    if let Some(at) = caps(&CLOCK).and_then(|m| clock(&m)) {
        return Some((Kind::Clock, at));
    }
    let m = caps(&NTH)?;
    let of = |a, b, c| m.get(a).or(m.get(b)).or(m.get(c)).map(|x| x.as_str());
    Some((Kind::Nth(of(1, 4, 5)?.to_lowercase()), of(2, 3, 6)?.replace(' ', "").parse().ok()?))
}

fn clock(m: &Captures<str>) -> Option<f64> {
    let n = |i| m.get(i).and_then(|x| x.as_str().parse::<u32>().ok());
    let half = m.get(1).or(m.get(6)).map_or(String::new(), |x| x.as_str().to_lowercase());
    let hour = match (n(2).filter(|h| *h <= 24)?, half.as_str()) {
        (h, "오후" | "pm") if h < 12 => h + 12,
        (12, "오전" | "am") => 0,
        (h, _) => h,
    };
    Some(f64::from(hour * 60 + n(3).or(n(4)).unwrap_or(if m.get(5).is_some() { 30 } else { 0 })))
}

fn day(y: i32, m: u32, d: u32) -> Option<f64> {
    NaiveDate::from_ymd_opt(y, m, d).filter(|_| y > 0).map(number_of)
}

fn number_of(d: NaiveDate) -> f64 {
    f64::from(d.num_days_from_ce())
}

pub fn date(n: f64) -> NaiveDate {
    NaiveDate::from_num_days_from_ce_opt(n.round_ties_even() as i32).unwrap_or_default()
}

/// 해를 떼고 달과 날로만.
pub fn yearless(m: Moment) -> Moment {
    match m {
        (Kind::Date, n) => (Kind::Day, date(n).with_year(2024).map_or(n, number_of)),
        other => other,
    }
}

/// 이름들이 때의 흐름인가(요일, 달, 분기, 날짜, 시각).
pub fn timely(labels: &[String]) -> bool {
    let one = |s: &&String| when(s).is_some() || [&FLOW, &NAMED].iter().any(|r| r.is_match(s.trim()).unwrap_or(false));
    labels.len() > 1 && labels.iter().filter(one).count() as f64 >= labels.len() as f64 * 0.9
}

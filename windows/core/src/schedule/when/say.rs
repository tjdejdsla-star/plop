//! 때를 사람이 읽는 말로(server/when.py 의 say_*). 쓰는 말이 한국어가 아니면 영어로 적는다.
use super::en;
use super::rule::{hm, Kind, Rule};
use super::scan::DAYS;
use super::zone::Zone;
use crate::i18n;
use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};

pub fn weekday_name(d: u32) -> char {
    DAYS.chars().nth(d as usize).unwrap_or('월')
}

pub fn clock((h, m): (u32, u32)) -> String {
    match (h, m) {
        (0, 0) => "밤 12시".into(),
        (12, 0) => "낮 12시".into(),
        _ => {
            let part = if h < 12 { "오전" } else { "오후" };
            let minute = if m > 0 { format!(" {m}분") } else { String::new() };
            format!("{part} {}시{minute}", if h % 12 == 0 { 12 } else { h % 12 })
        }
    }
}

/// "12월 3일 목요일".
pub fn day(d: NaiveDate) -> String {
    format!("{}월 {}일 {}요일", d.month(), d.day(), weekday_name(d.weekday().num_days_from_monday()))
}

/// 오늘에서 본 날: "오늘", "내일(11월 29일 일요일)", "12월 3일 목요일".
fn day_ko(d: NaiveDate, today: NaiveDate) -> String {
    let year = if d.year() == today.year() { String::new() } else { format!("{}년 ", d.year()) };
    let full = year + &day(d);
    match (d - today).num_days() {
        0 => "오늘".into(),
        1 => format!("내일({full})"),
        2 => format!("모레({full})"),
        _ => full,
    }
}

/// 한 번짜리 때: "오늘 오후 3시", "내일(11월 29일 일요일) 오전 8시", "12월 3일 목요일 오전 10시 30분".
fn time_ko(at: NaiveDateTime, now: NaiveDateTime) -> String {
    format!("{} {}", day_ko(at.date(), now.date()), clock((at.hour(), at.minute())))
}

/// "내일 오전 8시". 괄호 안의 날짜와 요일은 뺀다.
pub fn short(at: f64, now: f64) -> String {
    let said = time(at, now);
    match (said.find('('), said.find(')')) {
        (Some(a), Some(b)) if a < b => format!("{}{}", &said[..a], &said[b + 1..]),
        _ => said,
    }
}

pub fn time(at: f64, now: f64) -> String {
    time_in(i18n::is_ko(), at, now)
}

fn time_in(ko: bool, at: f64, now: f64) -> String {
    let (at, now) = (Zone::Here.wall(at), Zone::Here.wall(now));
    if ko {
        time_ko(at, now)
    } else {
        en::say_time(at, now)
    }
}

/// 시각 없이 날만: "내일(11월 29일 일요일)".
pub fn date(at: f64, now: f64) -> String {
    let (at, now) = (Zone::Here.wall(at).date(), Zone::Here.wall(now).date());
    if i18n::is_ko() {
        day_ko(at, now)
    } else {
        en::say_day(at, now)
    }
}

/// 언제까지: "12월 31일 목요일까지". 그날이 끝날 때까지면 시각은 적지 않는다.
pub fn until(at: f64, now: f64) -> String {
    until_in(i18n::is_ko(), Zone::Here.wall(at), Zone::Here.wall(now))
}

fn until_in(ko: bool, at: NaiveDateTime, now: NaiveDateTime) -> String {
    let all_day = (at.hour(), at.minute()) == (23, 59);
    match (ko, all_day) {
        (true, true) => format!("{}까지", day_ko(at.date(), now.date())),
        (true, false) => format!("{}까지", time_ko(at, now)),
        (false, true) => format!("until {}", en::say_day(at.date(), now.date())),
        (false, false) => format!("until {}", en::say_time(at, now)),
    }
}

fn day_names(days: &[u32]) -> String {
    days.iter().map(|d| weekday_name(*d).to_string()).collect::<Vec<_>>().join("·")
}

/// "평일", "주말", "매주 월·수요일", 요일이 없으면 빈 글.
fn day_group(days: &[u32]) -> String {
    match days {
        [] => String::new(),
        [0, 1, 2, 3, 4] => "평일".into(),
        [5, 6] => "주말".into(),
        _ => format!("매주 {}요일", day_names(days)),
    }
}

fn sorted(days: Option<&Vec<u32>>) -> Vec<u32> {
    let mut days = days.cloned().unwrap_or_default();
    days.sort_unstable();
    days
}

/// 되풀이 규칙: "매일 오전 8시", "평일 오전 7시 30분", "매주 월·수요일 오전 8시", "매달 1일 오전 9시", "30분마다".
fn rule_ko(r: &Rule) -> String {
    let at = clock(r.clock());
    let days = sorted(r.days.as_ref());
    match r.kind {
        Kind::Once => String::new(),
        Kind::Every => {
            let n = r.min.unwrap_or(60);
            let mut pre = day_group(&days);
            if let Some([a, b]) = &r.win {
                let say = |w: &String| clock(hm(w).unwrap_or((0, 0)));
                pre = format!("{pre} {}~{}", say(a), say(b));
            }
            let each = if n % 60 == 0 { format!("{}시간마다", n / 60) } else { format!("{n}분마다") };
            format!("{pre} {each}").trim().to_string()
        }
        Kind::Daily => format!("매일 {at}"),
        Kind::Weekly => match r.every {
            Some(n) if n > 1 && !matches!(days[..], [0, 1, 2, 3, 4] | [5, 6]) => {
                let each = if n == 2 { "격주".into() } else { format!("{n}주마다") };
                format!("{each} {}요일 {at}", day_names(&days))
            }
            _ => format!("{} {at}", day_group(&days)),
        },
        Kind::Monthly => match (r.nth, r.wd) {
            (Some(nth), Some(wd)) => format!("매달 {} 주 {}요일 {at}", nth_name(nth), weekday_name(wd)),
            _ if r.day == Some(-1) => format!("매달 말일 {at}"),
            _ => format!("매달 {}일 {at}", r.day.unwrap_or(1)),
        },
    }
}

fn nth_name(n: i64) -> &'static str {
    match n {
        1 => "첫째",
        2 => "둘째",
        3 => "셋째",
        4 => "넷째",
        5 => "다섯째",
        _ => "마지막",
    }
}

fn place(r: &Rule) -> Option<String> {
    r.tz.as_ref().map(|id| r.tz_say.as_ref().unwrap_or(id).clone())
}

pub fn rule(r: &Rule) -> String {
    rule_in(i18n::is_ko(), r)
}

fn rule_in(ko: bool, r: &Rule) -> String {
    match place(r) {
        _ if !ko => en::say_rule(r),
        Some(name) => format!("{} ({name} 시간)", rule_ko(r)),
        None => rule_ko(r),
    }
}

/// 언제 하는지. 되풀이면 규칙을, 한 번이면 그때를 적는다.
pub fn when(r: &Rule, next: f64, now: f64) -> String {
    when_in(i18n::is_ko(), r, next, now)
}

pub(super) fn when_in(ko: bool, r: &Rule, next: f64, now: f64) -> String {
    if r.repeats() {
        return rule_in(ko, r);
    }
    let here = time_in(ko, next, now);
    match (place(r), r.tz.as_deref().and_then(Zone::named)) {
        (Some(name), Some(zone)) if ko => {
            let there = zone.wall(next);
            format!("{here} ({name} 시간 {})", clock((there.hour(), there.minute())))
        }
        _ => here,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_read_like_a_person_says_them() {
        let say = |t: &str| rule_ko(&Rule::read(t));
        assert_eq!(say(r#"{"type":"weekly","days":[2,0],"at":"08:00"}"#), "매주 월·수요일 오전 8시");
        assert_eq!(say(r#"{"type":"weekly","days":[0],"at":"08:00","every":2,"anchor":"2026-12-28"}"#), "격주 월요일 오전 8시");
        assert_eq!(say(r#"{"type":"every","min":30,"days":[0,1,2,3,4],"win":["09:00","18:00"]}"#), "평일 오전 9시~오후 6시 30분마다");
        assert_eq!(say(r#"{"type":"monthly","nth":-1,"wd":4,"at":"17:30"}"#), "매달 마지막 주 금요일 오후 5시 30분");
        assert_eq!(say(r#"{"type":"monthly","day":-1,"at":"00:00"}"#), "매달 말일 밤 12시");
    }

    #[test]
    fn an_end_at_the_close_of_a_day_is_said_without_the_minute() {
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap();
        let now = at("2026-12-23 10:00:00");
        assert_eq!(until_in(true, at("2026-12-31 23:59:59"), now), "12월 31일 목요일까지");
        assert_eq!(until_in(true, at("2026-12-24 15:00:00"), now), "내일(12월 24일 목요일) 오후 3시까지");
        assert_eq!(until_in(false, at("2026-12-31 23:59:59"), now), "until Thu, Dec 31");
    }
}

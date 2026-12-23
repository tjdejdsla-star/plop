//! 일정: 사람이 몸으로 가는 약속(server/keep.py 의 일정 쪽). 예약과 같은 표에 두고, 달력에는 그날·그 시각으로 보인다.
//! 시각이 있으면 30분 전에, 날만 있으면 그날 아침 8시에 한 번 알린다.
use super::row::{self, From, New, REMIND};
use super::when::{self, say, Event, Rule, When, Zone};
use crate::prelude::*;
use crate::rules;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use regex::Regex;
use std::sync::LazyLock;

const AHEAD: Duration = Duration::minutes(30);
const MORNING: u32 = 8;
const EVENING: u32 = 18;

/// 일정의 날과 시각("28일", "내일 오후 3시", "2026-12-05 15:00", "12/5").
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub day: String,
    pub time: Option<String>,
}

pub fn read(text: &str, now: f64) -> Option<Moment> {
    static FULL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4})-(\d{1,2})-(\d{1,2})(?:\s+([01]?\d|2[0-3]):([0-5]\d))?$").unwrap());
    static UNTIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"까지|에\s*$").unwrap());
    let t = one_line(text);
    let t = t.trim_matches([' ', '.']);
    if t.is_empty() || t.chars().count() > 120 || matches!(t, "없음" | "없어요" | "없습니다" | "모름" | "-" | "—") {
        return None;
    }
    if let Some(c) = FULL.captures(t) {
        let n = |i: usize| c[i].parse::<u32>().unwrap_or(0);
        let day = NaiveDate::from_ymd_opt(n(1) as i32, n(2), n(3))?;
        return Some(Moment { day: day.to_string(), time: c.get(4).map(|_| format!("{:02}:{}", n(4), &c[5])) });
    }
    let t = if UNTIL.is_match(t) { t.to_string() } else { format!("{t}까지") };
    when::due(&t, now).map(|d| Moment { day: d.day, time: d.time })
}

fn at(e: &Event) -> Option<(NaiveDate, Option<NaiveDateTime>)> {
    let day: NaiveDate = e.day.parse().ok()?;
    let time = e.time.as_deref().and_then(when::rule::hm).and_then(|(h, m)| day.and_hms_opt(h, m, 0));
    Some((day, time))
}

/// 알릴 때. 이미 지난 일정이면 None.
pub fn remind_at(e: &Event, now: f64) -> Option<f64> {
    let (here, wall) = (Zone::Here, Zone::Here.wall(now));
    let (day, time) = at(e)?;
    let tries = match time {
        Some(at) => vec![at - AHEAD, at],
        None => {
            let hour = |h| day.and_time(NaiveTime::from_hms_opt(h, 0, 0).unwrap_or_default());
            let mut tries = vec![hour(MORNING), hour(EVENING)];
            if day == wall.date() && wall.hour() < 22 {
                tries.push(wall + Duration::hours(1));
            }
            tries
        }
    };
    tries.into_iter().find(|t| *t > wall).map(|t| here.epoch(t))
}

/// 적은 날의 "내일"이 아니라 지금에서 본 말로.
pub fn say(e: &Event, now: f64) -> String {
    let Some((day, time)) = at(e) else { return e.day.clone() };
    if let Some(at) = time {
        return say::time(Zone::Here.epoch(at), now);
    }
    match (day - Zone::Here.wall(now).date()).num_days() {
        0 => "오늘".into(),
        1 => "내일".into(),
        2 => "모레".into(),
        _ => format!("{}월 {}일", day.month(), day.day()),
    }
}

/// 알림에 적을 글: 이름과 때.
pub fn text(e: &Event, now: f64) -> String {
    if e.time.is_some() {
        format!("{} · {}", e.title, say(e, now))
    } else {
        e.title.clone()
    }
}

/// 이 일정의 예약 칸. 지난 일정이면 None.
pub fn when(e: Event, now: f64) -> Option<When> {
    let next = remind_at(&e, now)?;
    Some(When { rule: Rule { event: Some(e), ..Rule::once() }, next })
}

/// 사람이 할 일을 적은 말에 때가 있으면 일정에 적고, 어떻게 적었는지 말한다. 때가 없으면 None(메모 몫).
/// hint 는 때를 따로 적은 말("다음 주 금요일 3시").
pub fn appoint(s: &Store, line: &str, hint: &str, src: &str) -> Option<String> {
    static MEMO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*메모\s*[:：]").unwrap());
    let now = now();
    let line = rules::strip_tag(line.trim()).0;
    if MEMO.is_match(line) {
        return None; // "메모: 회의는 12월 30일까지 미룸"은 날짜가 들어 있어도 적어 둘 글이다
    }
    let title = Some(rules::mine_title(line)).filter(|t| !t.is_empty()).unwrap_or_else(|| line.into());
    let due = when::due(&title, now);
    let moment = read(hint, now).or_else(|| due.as_ref().map(|d| Moment { day: d.day.clone(), time: d.time.clone() }))?;
    let title = due.map(|d| d.rest).filter(|r| r.trim().chars().count() >= 2).unwrap_or(title);
    let title = head(Some(rules::clean_title(&title)).filter(|t| !t.is_empty()).as_deref().unwrap_or(&title), 80);
    let event = Event { title: title.clone(), day: moment.day, time: moment.time };
    let (said, text) = (say(&event, now), text(&event, now));
    let new = New::of(&text, when(event, now)?, REMIND);
    match row::add(s, &new, From { src, ..From::default() }) {
        Ok(_) => Some(format!("일정에 적었어요. {said} · {title}")),
        Err(e) => {
            crate::note!("일정을 적지 못했어요: {e}"); // 예약이 가득 찼으면 메모로 남겨 잃지 않는다
            None
        }
    }
}

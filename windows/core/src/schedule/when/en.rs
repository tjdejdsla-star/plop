//! 영어 때 읽기와 말하기(server/when_en.py). 한국어로 못 읽었고 한글이 없는 글만 여기로 온다.
//! 확실할 때만 본다: 되풀이는 글의 앞이나 뒤에 있을 때, 한 번은 "remind me" 같은 말이 있거나 "in 30 minutes, …"처럼 맨 앞에서 끊길 때.
use super::due::Due;
use super::rule::{put_clock, weekday, Kind, Rule};
use super::zone::Zone;
use super::{Found, When};
use crate::util::one_line;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use regex::{Captures, Regex};
use std::ops::Range;
use std::sync::LazyLock;

const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const DAY: &str = r"(?:mon(?:day)?|tue(?:s|sday)?|wed(?:nesday)?|thu(?:r|rs|rsday)?|fri(?:day)?|sat(?:urday)?|sun(?:day)?)s?";
const PART_AT: [(&str, (u32, u32)); 8] = [
    ("morning", (8, 0)),
    ("noon", (12, 0)),
    ("midday", (12, 0)),
    ("afternoon", (14, 0)),
    ("evening", (18, 0)),
    ("tonight", (21, 0)),
    ("night", (21, 0)),
    ("midnight", (0, 0)),
];
const NUMBERS: [(&str, i64); 18] = [
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("fifteen", 15),
    ("twenty", 20),
    ("thirty", 30),
    ("forty-five", 45),
    ("an", 1),
    ("a", 1),
];
const MIN_EVERY: i64 = 30;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("(?i){}", $pat.replace("{DAY}", DAY))).unwrap());)*
    };
}

rx! {
    TIME = r"\b(?:at\s+)?(?:(\d{1,2})(?::(\d{2}))?\s*(a\.?m\.?|p\.?m\.?|o'?clock)|(\d{1,2}):(\d{2})|(noon|midnight))\b|\bat\s+(\d{1,2})(?::(\d{2}))?\b";
    PART = r"\b(morning|noon|midday|afternoon|evening|tonight|night|midnight)\b";
    EVERY = r"\bevery\s+(\d{1,3}|[a-z\-]+)\s+(min(?:ute)?s?|hours?|hrs?)\b|\bevery\s+(hour|half[\s-]hour)\b|\bhourly\b";
    WEEKDAY = r"\b(?:every\s+weekday|on\s+weekdays|weekdays|every\s+work\s*day)\b";
    WEEKEND = r"\b(?:every\s+weekend|on\s+weekends|weekends)\b";
    WEEKLY = r"\b(every|on)\s+({DAY}(?:\s*(?:,|and|&)\s*{DAY})*)\b";
    MONTHLY = concat!(
        r"\b(?:on\s+the\s+(\d{1,2})(?:st|nd|rd|th)?\s+of\s+every\s+month|every\s+month\s+on\s+the\s+(\d{1,2})(?:st|nd|rd|th)?|",
        r"monthly\s+on\s+(?:the\s+)?(\d{1,2})(?:st|nd|rd|th)?|(?:on\s+)?the\s+last\s+day\s+of\s+(?:every|each)\s+month)\b"
    );
    DAILY = r"\b(?:every\s+day|everyday|daily|each\s+day|every\s+(?:morning|evening|night))\b";
    LATER = r"\bin\s+(\d{1,3}|[a-z\-]+)\s+(min(?:ute)?s?|hours?|hrs?|days?)\b|\bin\s+half\s+an\s+hour\b";
    WHICH = r"\b(today|tonight|tomorrow|day\s+after\s+tomorrow|this\s+(?:morning|afternoon|evening)|(?:next\s+|this\s+|on\s+)?{DAY})\b";
    ONE_DAY = r"{DAY}";
    CUE = r"\b(remind me|reminder|schedule|set (?:a|an) (?:alarm|reminder))\b";
    LEAD_IN = r"\bin\s+(?:\d+|half)";
    LEAD_COMMA = r"^[^,]{3,40},";
    AGO = r"\b(?:yesterday|last\s+(?:week|night|month)|ago)\b";
    REPEATS = r"\b(?:every|daily|weekly|monthly|hourly)\b";
    BY = r"\b(?:by|before|due|until)\s+({DAY}|today|tonight|tomorrow|end of (?:the )?(?:day|week))\b";
    LOOSE = r"\b(?:at|on|in|by)\s*([,.]|$)";
    SET_UP = r"^\s*(?:please\s+)?(?:schedule|set up)\s*:?\s*";
}

fn day_index(word: &str) -> Option<u32> {
    let w = word.to_lowercase();
    DAYS.iter().position(|d| w.get(..3).is_some_and(|head| d.starts_with(head))).map(|i| i as u32)
}

fn count(word: &str) -> Option<i64> {
    word.parse().ok().or_else(|| NUMBERS.iter().find(|(k, _)| k.eq_ignore_ascii_case(word)).map(|(_, n)| *n))
}

fn part_at(word: &str) -> Option<(u32, u32)> {
    PART_AT.iter().find(|(k, _)| k.eq_ignore_ascii_case(word)).map(|(_, at)| *at)
}

fn span(c: &Captures) -> Range<usize> {
    c.get(0).map_or(0..0, |m| m.range())
}

/// 글 속의 시각 하나와 그 자리.
fn time_in(t: &str) -> Option<((u32, u32), Range<usize>)> {
    let Some(c) = TIME.captures(t) else {
        let c = PART.captures(t)?;
        return Some((part_at(&c[1])?, span(&c)));
    };
    let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<u32>().ok());
    let (mut h, m) = if let Some(word) = c.get(6) {
        return Some((part_at(word.as_str())?, span(&c)));
    } else if let Some(h) = n(4) {
        (h, n(5).unwrap_or(0))
    } else if let Some(h) = n(1) {
        let half = c.get(3).map_or('-', |m| m.as_str().to_lowercase().chars().next().unwrap_or('-'));
        let h = match half {
            'p' if h < 12 => h + 12,
            'a' if h == 12 => 0,
            _ => h,
        };
        (h, n(2).unwrap_or(0))
    } else {
        (n(7)?, n(8).unwrap_or(0))
    };
    if c.get(7).is_some() {
        let near: String = t[span(&c).end..].chars().take(14).collect::<String>().to_lowercase();
        let late = near.contains("pm") || near.contains("evening") || near.contains("night");
        if (late || ((1..=6).contains(&h) && !near.contains("morning"))) && h < 12 {
            h += 12;
        }
    }
    (h < 24 && m < 60).then(|| ((h, m), span(&c)))
}

enum Sense {
    Repeat(Box<Rule>),
    Once(NaiveDateTime),
}

struct Read {
    sense: Sense,
    spans: Vec<Range<usize>>,
}

fn repeat(t: &str, at: Option<(u32, u32)>) -> Option<Option<(Rule, Range<usize>)>> {
    let timed = |kind: Kind| Rule { kind, ..Rule::daily(at.unwrap_or((8, 0))) };
    if let Some(c) = EVERY.captures(t) {
        let n = match (c.get(1), c.get(3)) {
            (Some(n), _) => count(n.as_str()).unwrap_or(0) * if c[2].to_lowercase().starts_with('h') { 60 } else { 1 },
            (_, Some(u)) if u.as_str().to_lowercase().starts_with("half") => 30,
            _ => 60,
        };
        return Some((n >= MIN_EVERY).then(|| (Rule { kind: Kind::Every, min: Some(n), ..Rule::default() }, span(&c))));
    }
    for (re, days) in [(&*WEEKDAY, vec![0, 1, 2, 3, 4]), (&*WEEKEND, vec![5, 6])] {
        if let Some(c) = re.captures(t) {
            return Some(Some((Rule { days: Some(days), ..timed(Kind::Weekly) }, span(&c))));
        }
    }
    if let Some(c) = MONTHLY.captures(t) {
        let day = (1..=3).find_map(|i| c.get(i)).map_or(Some(-1), |m| m.as_str().parse::<i64>().ok())?;
        return Some((day == -1 || (1..=31).contains(&day)).then(|| (Rule { day: Some(day), ..timed(Kind::Monthly) }, span(&c))));
    }
    if let Some(c) = WEEKLY.captures(t).filter(|c| c[1].eq_ignore_ascii_case("every")) {
        let mut days: Vec<u32> = ONE_DAY.find_iter(&c[2]).filter_map(|m| day_index(m.as_str())).collect();
        days.sort_unstable();
        days.dedup();
        return Some(Some((Rule { days: Some(days), ..timed(Kind::Weekly) }, span(&c))));
    }
    DAILY.captures(t).map(|c| {
        let word = c[0].to_lowercase();
        let part = PART_AT.iter().find(|(p, _)| at.is_none() && word.contains(p)).map(|(_, at)| *at);
        Some((Rule::daily(at.or(part).unwrap_or((8, 0))), span(&c)))
    })
}

fn once(t: &str, at: Option<(u32, u32)>, now: NaiveDateTime) -> Option<(NaiveDateTime, Option<Range<usize>>)> {
    let today = put_clock(now, (now.hour(), now.minute()));
    if let Some(c) = LATER.captures(t) {
        let mins = match c.get(1) {
            None => 30,
            Some(n) => {
                count(n.as_str()).filter(|n| *n > 0)?
                    * match c[2].to_lowercase().chars().next() {
                        Some('h') => 60,
                        Some('d') => 1440,
                        _ => 1,
                    }
            }
        };
        return Some((today + Duration::minutes(mins), Some(span(&c))));
    }
    let Some(c) = WHICH.captures(t) else {
        let next = put_clock(now, at?);
        return Some((if next <= now { next + Duration::days(1) } else { next }, None));
    };
    let (word, mut at) = (one_line(&c[1].to_lowercase()), at);
    let day = match word.as_str() {
        "today" => today,
        "tonight" => {
            at = at.or(part_at("tonight"));
            today
        }
        "tomorrow" => today + Duration::days(1),
        "day after tomorrow" => today + Duration::days(2),
        // 원본처럼 "this friday"도 오늘로 읽지만, 시각이 없으면 아침 8시가 지난 때라 예약하지 않는다
        w if w.starts_with("this ") => {
            at = at.or_else(|| part_at(&w[5..]));
            today
        }
        w => {
            let ahead = i64::from((7 + day_index(w.split(' ').next_back()?)? - weekday(now.date())) % 7);
            let gone = at.is_some_and(|at| at <= (now.hour(), now.minute()));
            today + Duration::days(if ahead == 0 && (w.starts_with("next ") || gone) { 7 } else { ahead })
        }
    };
    let next = put_clock(day, at.unwrap_or((8, 0)));
    (next > now).then(|| (next, Some(span(&c))))
}

fn resolve(t: &str, now: NaiveDateTime) -> Option<Read> {
    let (at, at_span) = time_in(t).map_or((None, None), |(at, s)| (Some(at), Some(s)));
    let (sense, main) = match repeat(t, at) {
        Some(got) => got.map(|(rule, s)| (Sense::Repeat(rule.into()), Some(s)))?,
        None => once(t, at, now).map(|(next, s)| (Sense::Once(next), s))?,
    };
    let alone = matches!(&sense, Sense::Repeat(r) if r.kind == Kind::Every) || (matches!(sense, Sense::Once(_)) && LATER.is_match(t));
    let spans = main.into_iter().chain(at_span.filter(|_| !alone)).collect();
    Some(Read { sense, spans })
}

/// 때를 뗀 나머지 글.
fn strip(t: &str, spans: &[Range<usize>]) -> String {
    let mut spans = spans.to_vec();
    spans.sort_by_key(|s| std::cmp::Reverse(s.start));
    let mut out = t.to_string();
    for s in spans {
        // 두 자리가 겹치면("this evening" 안의 "evening") 이미 뗀 곳은 건너뛴다
        let end = s.end.min(out.len());
        if s.start < end && out.is_char_boundary(end) {
            out.replace_range(s.start..end, " ");
        }
    }
    let out = LOOSE.replace_all(&one_line(&out), "$1").into_owned();
    SET_UP.replace(&out, "").trim_matches([' ', ',', '.', ';', ':', '-']).to_string()
}

fn turn(sense: Sense, now: f64) -> Option<When> {
    match sense {
        Sense::Repeat(rule) => rule.next(now).map(|next| When { rule: *rule, next }),
        Sense::Once(wall) => Some(When { rule: Rule::once(), next: Zone::Here.epoch(wall) }),
    }
}

/// 영어로 읽어 볼 글인가.
pub fn fits(text: &str) -> bool {
    static LATIN: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Za-z]{3}").unwrap());
    static HANGUL: LazyLock<Regex> = LazyLock::new(|| Regex::new("[가-힣]").unwrap());
    LATIN.is_match(text) && !HANGUL.is_match(text)
}

pub fn find(text: &str, now: f64) -> Option<Found> {
    let t = one_line(text);
    let len = t.chars().count();
    if !(4..=2000).contains(&len) {
        return None;
    }
    let got = resolve(&t, Zone::Here.wall(now))?;
    let cue = CUE.is_match(&t);
    let lead = got.spans.iter().map(|s| s.start).min()? <= 2;
    let tail = t.trim_end_matches([' ', '.', '!', '?']).len() <= got.spans.iter().map(|s| s.end).max()? + 2;
    let sure = match got.sense {
        Sense::Once(_) => lead && (LEAD_IN.is_match(&t) || LEAD_COMMA.is_match(&t)),
        // 글 가운데 "every day"는 꾸미는 말일 수 있다("people read news every day and …")
        Sense::Repeat(_) => lead || tail,
    };
    if !cue && (!sure || len > 300) {
        return None;
    }
    let rest = strip(&t, &got.spans);
    if rest.chars().count() < 2 || AGO.is_match(&t) {
        return None;
    }
    Some(Found { when: turn(got.sense, now)?, rest, lenient: cue })
}

pub fn read(phrase: &str, now: f64) -> Option<When> {
    let t = one_line(phrase);
    let got = resolve(&t, Zone::Here.wall(now))?;
    if strip(&t, &got.spans).chars().count() > 3 {
        return None;
    }
    turn(got.sense, now)
}

/// 할 일의 때("by Friday", "tomorrow at 3pm").
pub fn due(text: &str, now: f64) -> Option<Due> {
    let t = one_line(text);
    if !(3..=300).contains(&t.chars().count()) || REPEATS.is_match(&t) {
        return None;
    }
    let wall = Zone::Here.wall(now);
    if let Some(c) = BY.captures(&t) {
        let (word, today) = (c[1].to_lowercase(), i64::from(weekday(wall.date())));
        let ahead = match word.as_str() {
            "today" | "tonight" => 0,
            "tomorrow" => 1,
            w if w.starts_with("end of") => {
                if w.contains("day") {
                    0
                } else {
                    (4 - today).rem_euclid(7)
                }
            }
            w => match (i64::from(day_index(w)?) - today).rem_euclid(7) {
                0 => 7,
                n => n,
            },
        };
        let rest = one_line(&format!("{} {}", &t[..span(&c).start], &t[span(&c).end..]));
        let day = (wall + Duration::days(ahead)).date().to_string();
        return Some(Due { day, time: None, phrase: c[0].into(), rest: rest.trim_matches([' ', ',', '.']).into() });
    }
    let got = resolve(&t, wall)?;
    let Sense::Once(at) = got.sense else { return None };
    let timed = time_in(&t).is_some() || LATER.is_match(&t);
    let mut spans = got.spans.clone();
    spans.sort_by_key(|s| s.start);
    Some(Due {
        day: at.date().to_string(),
        time: timed.then(|| at.format("%H:%M").to_string()),
        phrase: spans.into_iter().map(|s| t[s].trim().to_string()).collect::<Vec<_>>().join(" "),
        rest: strip(&t, &got.spans),
    })
}

fn clock((h, m): (u32, u32)) -> String {
    match (h, m) {
        (12, 0) => "noon".into(),
        (0, 0) => "midnight".into(),
        _ => {
            let minute = if m > 0 { format!(":{m:02}") } else { String::new() };
            format!("{}{minute} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
        }
    }
}

pub fn say_day(d: NaiveDate, today: NaiveDate) -> String {
    let mut full = d.format("%a, %b %-d").to_string();
    if d.year() != today.year() {
        full += &format!(", {}", d.year());
    }
    match (d - today).num_days() {
        0 => "today".into(),
        1 => format!("tomorrow ({full})"),
        _ => full,
    }
}

pub fn say_time(at: NaiveDateTime, now: NaiveDateTime) -> String {
    format!("{} at {}", say_day(at.date(), now.date()), clock((at.hour(), at.minute())))
}

pub fn say_rule(r: &Rule) -> String {
    let at = clock(r.clock());
    let mut days = r.days.clone().unwrap_or_default();
    days.sort_unstable();
    match r.kind {
        Kind::Once => String::new(),
        Kind::Every => match r.min.unwrap_or(60) {
            60 => "every hour".into(),
            n if n % 60 == 0 => format!("every {} hours", n / 60),
            n => format!("every {n} minutes"),
        },
        Kind::Daily => format!("every day at {at}"),
        Kind::Weekly => match days[..] {
            [0, 1, 2, 3, 4] => format!("weekdays at {at}"),
            [5, 6] => format!("weekends at {at}"),
            _ => {
                let names: Vec<String> = days.iter().filter_map(|d| DAYS.get(*d as usize)).map(|d| format!("{}{}", d[..1].to_uppercase(), &d[1..3])).collect();
                format!("every {} at {at}", names.join(", "))
            }
        },
        Kind::Monthly => match r.day {
            Some(-1) => format!("on the last day of every month at {at}"),
            Some(d) => format!("on the {d}{} of every month at {at}", ordinal(d)),
            None => format!("every month at {at}"),
        },
    }
}

fn ordinal(d: i64) -> &'static str {
    match (d % 100, d % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

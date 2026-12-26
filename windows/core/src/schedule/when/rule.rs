//! 되풀이 규칙과 다음 차례. 저장하는 꼴은 Mac 판의 sched.rule 과 같다.
//!   {"type": "once"} · {"type": "daily", "at": "08:00"} · {"type": "weekly", "days": [0..6, 월=0], "at"} · {"type": "every", "min": 30}
//!   {"type": "monthly", "day": 1..31 또는 -1(말일), "at"} · {"type": "monthly", "nth": 3, "wd": 4, "at"}(셋째 주 금요일)
//! 덧칸: every·anchor(격주), win·days(시간 구간), tz·tz_say(다른 나라 시각), event(일정)
use super::zone::Zone;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Once,
    Daily,
    Weekly,
    Monthly,
    Every,
}

/// 사람이 몸으로 가는 약속. 알릴 때와 따로, 달력에 보일 날과 시각.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub title: String,
    /// YYYY-MM-DD
    pub day: String,
    /// HH:MM. 날만 적은 약속이면 없다
    pub time: Option<String>,
    /// 약속이 아니라 그 시각에 알려 달라고 한 것
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nth: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wd: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub win: Option<[String; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tz_say: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
}

/// "08:30" → (8, 30)
pub fn hm(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.get(..2).unwrap_or(m).parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

pub fn hm_text((h, m): (u32, u32)) -> String {
    format!("{h:02}:{m:02}")
}

pub fn put_clock(t: NaiveDateTime, (h, m): (u32, u32)) -> NaiveDateTime {
    t.date().and_time(NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default())
}

pub fn last_day(y: i32, m: u32) -> u32 {
    let (y, m) = next_month(y, m);
    NaiveDate::from_ymd_opt(y, m, 1).and_then(|d| d.pred_opt()).map_or(28, |d| d.day())
}

pub fn next_month(y: i32, m: u32) -> (i32, u32) {
    if m == 12 {
        (y + 1, 1)
    } else {
        (y, m + 1)
    }
}

pub fn weekday(d: NaiveDate) -> u32 {
    d.weekday().num_days_from_monday()
}

fn minute(t: NaiveDateTime) -> NaiveDateTime {
    put_clock(t, (t.hour(), t.minute()))
}

impl Rule {
    pub fn once() -> Rule {
        Rule::default()
    }

    pub fn daily(at: (u32, u32)) -> Rule {
        Rule { kind: Kind::Daily, at: Some(hm_text(at)), ..Rule::default() }
    }

    /// 저장된 글에서. 못 읽으면 한 번짜리로 본다(되풀이로 잘못 읽어 거듭 돌지 않게).
    pub fn read(text: &str) -> Rule {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"type":"once"}"#.into())
    }

    pub fn repeats(&self) -> bool {
        self.kind != Kind::Once
    }

    pub fn clock(&self) -> (u32, u32) {
        self.at.as_deref().and_then(hm).unwrap_or((8, 0))
    }

    pub fn zone(&self) -> Option<Zone> {
        match &self.tz {
            Some(id) => Zone::named(id),
            None => Some(Zone::Here),
        }
    }

    /// now 뒤의 첫 차례. 한 번짜리이거나 규칙이 틀리면 None.
    pub fn next(&self, now: f64) -> Option<f64> {
        self.next_past(now, None, self.zone()?)
    }

    /// done(방금 한 차례의 때)의 벽시각도 지난 뒤의 첫 차례. 서머타임이 끝나거나 시계를 뒤로 돌려 같은 벽시각이 또 와도 한 번만 한다.
    pub fn next_done(&self, now: f64, done: f64) -> Option<f64> {
        self.next_past(now, Some(done), self.zone()?)
    }

    fn next_past(&self, now: f64, done: Option<f64>, zone: Zone) -> Option<f64> {
        if self.kind == Kind::Every {
            let step = self.min.filter(|n| *n >= 1)?;
            let at = ((now + step as f64 * 60.0) / 60.0).floor() * 60.0;
            return if self.win.is_some() || self.days.is_some() { self.in_window(zone.wall(at)).map(|w| zone.epoch(w)) } else { Some(at) };
        }
        let mut after = zone.wall(now);
        // 시계가 아주 멀리 갔다 온 것이면 그 기록은 믿지 않는다
        if let Some(d) = done.filter(|d| *d - now < 86400.0) {
            after = after.max(zone.wall(d));
        }
        for _ in 0..4 {
            let wall = self.next_wall(after)?;
            if let Some(t) = zone.epochs(wall).into_iter().find(|t| *t > now) {
                return Some(t);
            }
            after = wall;
        }
        None
    }

    /// 벽시각으로만 센 다음 차례.
    fn next_wall(&self, after: NaiveDateTime) -> Option<NaiveDateTime> {
        let base = put_clock(after, self.clock());
        match self.kind {
            Kind::Once | Kind::Every => None,
            Kind::Daily => Some(if base > after { base } else { base + Duration::days(1) }),
            Kind::Weekly => self.next_week(base, after),
            Kind::Monthly => {
                let (mut y, mut m) = (after.year(), after.month());
                for _ in 0..14 {
                    let day = self.day_in(y, m).and_then(|d| NaiveDate::from_ymd_opt(y, m, d));
                    if let Some(at) = day.map(|d| put_clock(d.and_time(NaiveTime::MIN), self.clock())).filter(|at| *at > after) {
                        return Some(at);
                    }
                    (y, m) = next_month(y, m);
                }
                None
            }
        }
    }

    /// 기준 주(anchor)와의 간격으로 할 주를 정하고, 그 주에서 가장 이른 요일을 고른다.
    fn next_week(&self, base: NaiveDateTime, after: NaiveDateTime) -> Option<NaiveDateTime> {
        let days: Vec<i64> = self.days.iter().flatten().filter(|d| **d <= 6).map(|d| i64::from(*d)).collect();
        let first = *days.iter().min()?;
        let anchor = self.anchor.as_deref().and_then(|a| a.parse::<NaiveDate>().ok());
        let (every, ahead) = match (self.every.filter(|n| *n > 1), anchor) {
            (Some(n), Some(a)) => (n, (-weeks_between(base.date(), a)).rem_euclid(n)),
            _ => (1, 0),
        };
        let today = i64::from(weekday(base.date()));
        let mut weeks = ahead;
        if weeks == 0 {
            let from = if base > after { today } else { today + 1 };
            if let Some(d) = days.iter().filter(|d| **d >= from).min() {
                return Some(base + Duration::days(d - today));
            }
            weeks = every;
        }
        Some(base + Duration::days(7 * weeks + first - today))
    }

    /// 그 달에 할 날. 31일을 골랐는데 30일까지인 달은 말일에 한다.
    fn day_in(&self, y: i32, m: u32) -> Option<u32> {
        let last = last_day(y, m);
        if let (Some(nth), Some(wd)) = (self.nth, self.wd) {
            let ahead = |d: u32| (7 + weekday(NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default()) - wd % 7) % 7;
            if nth == -1 {
                return Some(last - ahead(last));
            }
            let d = 1 + i64::from((7 - ahead(1)) % 7) + 7 * (nth - 1);
            return u32::try_from(d).ok().filter(|d| (1..=last).contains(d));
        }
        match self.day? {
            -1 => Some(last),
            d => u32::try_from(d).ok().filter(|d| *d > 0).map(|d| d.min(last)),
        }
    }

    /// 시간 구간과 요일 안의 첫 때(c 부터).
    fn in_window(&self, c: NaiveDateTime) -> Option<NaiveDateTime> {
        let (a, b) = match &self.win {
            Some([a, b]) => (hm(a)?, hm(b)?),
            None => ((0, 0), (23, 59)),
        };
        let days = self.days.as_deref().unwrap_or(&[]);
        let mut c = minute(c);
        for _ in 0..9 {
            if days.is_empty() || days.contains(&weekday(c.date())) {
                let (lo, hi) = (put_clock(c, a), put_clock(c, b));
                if c <= hi {
                    return Some(c.max(lo));
                }
            }
            c = put_clock(c + Duration::days(1), a);
        }
        None
    }
}

/// 두 날이 든 주 사이의 간격(월요일부터 한 주).
fn weeks_between(d: NaiveDate, from: NaiveDate) -> i64 {
    let monday = |d: NaiveDate| d - Duration::days(i64::from(weekday(d)));
    (monday(d) - monday(from)).num_days() / 7
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(z: Zone, y: i32, m: u32, d: u32, h: u32, mi: u32) -> f64 {
        z.epoch(NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap())
    }

    fn rule(text: &str) -> Rule {
        Rule::read(text)
    }

    #[test]
    fn a_repeated_hour_runs_once_when_summer_time_ends() {
        let ny = Zone::named("America/New_York").unwrap();
        let r = rule(r#"{"type":"daily","at":"01:30"}"#);
        let first = at(ny, 2026, 11, 1, 1, 30);
        let tomorrow = at(ny, 2026, 11, 2, 1, 30);
        assert_eq!(r.next_past(first + 5.0, Some(first), ny), Some(tomorrow));
        // 잠들었다 깨어 두 번째 1시대에 늦게 했어도 그날 또 하지 않는다
        assert_eq!(r.next_past(first + 2400.0, Some(first), ny), Some(tomorrow));
        // 두 번째 1시대에 새로 만든 것은 지난 1시 반이 아니라 올 1시 반에 한다
        assert_eq!(r.next_past(first + 2400.0, None, ny), Some(first + 3600.0));
    }

    #[test]
    fn a_missing_hour_still_runs_when_summer_time_starts() {
        let ny = Zone::named("America/New_York").unwrap();
        let r = rule(r#"{"type":"daily","at":"02:30"}"#);
        let next = r.next_past(at(ny, 2026, 3, 8, 0, 0), None, ny).unwrap();
        assert_eq!(ny.wall(next).to_string(), "2026-03-08 03:30:00");
        assert_eq!(ny.wall(r.next_past(next + 1.0, Some(next), ny).unwrap()).to_string(), "2026-03-09 02:30:00");
    }

    #[test]
    fn minutes_are_counted_in_real_time() {
        let ny = Zone::named("America/New_York").unwrap();
        let r = rule(r#"{"type":"every","min":30}"#);
        let t = at(ny, 2026, 11, 1, 1, 45);
        assert_eq!(r.next_past(t, Some(t), ny), Some(t + 1800.0));
    }

    #[test]
    fn a_clock_put_back_does_not_repeat_the_turn() {
        let r = rule(r#"{"type":"daily","at":"08:00"}"#);
        let seoul = Zone::named("Asia/Seoul").unwrap();
        let done = at(seoul, 2026, 12, 24, 8, 0);
        assert_eq!(r.next_past(done - 600.0, Some(done), seoul), Some(done + 86400.0));
        // 달력이 한 해 뒤로 갔다 온 기록은 믿지 않는다
        assert_eq!(r.next_past(done - 600.0, Some(done + 366.0 * 86400.0), seoul), Some(done));
    }

    #[test]
    fn other_places_keep_their_own_morning() {
        let r = rule(r#"{"type":"daily","at":"09:00","tz":"America/New_York","tz_say":"뉴욕"}"#);
        let ny = r.zone().unwrap();
        assert_eq!(r.next(at(ny, 2026, 7, 1, 10, 0)), Some(at(ny, 2026, 7, 2, 9, 0)));
        assert!(rule(r#"{"type":"daily","at":"09:00","tz":"Mars/Base"}"#).next(0.0).is_none());
    }

    #[test]
    fn a_broken_rule_never_repeats() {
        assert_eq!(rule("깨진 글"), Rule::once());
        assert!(!rule(r#"{"type":"yearly"}"#).repeats());
        assert_eq!(rule(r#"{"type":"weekly","days":[],"at":"08:00"}"#).next(1.0), None);
    }
}

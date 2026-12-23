//! 벽시계와 초를 오간다. 이 PC 가 있는 곳(Here)과, 말로 부를 수 있는 곳("뉴욕 시간 매일 9시").
//!
//! 서머타임이 있는 곳에서는 같은 벽시각이 두 번 오거나 아예 없는 날이 있다. 그 하루를 여기서만 다룬다.
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Offset, TimeZone};

/// 서머타임을 언제 하나.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Summer {
    Never,
    /// 3월 둘째 일요일 ~ 11월 첫 일요일
    America,
    /// 3월 마지막 일요일 ~ 10월 마지막 일요일(세계 표준시 1시)
    Europe,
    /// 10월 첫 일요일 ~ 4월 첫 일요일
    Sydney,
}

#[derive(Debug, PartialEq)]
pub struct Place {
    /// 저장하는 이름. Mac 판과 같다
    pub id: &'static str,
    /// 서머타임이 아닐 때 세계 표준시와의 차이(시간)
    hours: i64,
    summer: Summer,
}

const fn place(id: &'static str, hours: i64, summer: Summer) -> Place {
    Place { id, hours, summer }
}

/// 말로 부를 수 있는 곳은 이 표에 있는 것뿐이라, 온 세계의 시간대 자료를 싣지 않는다.
static PLACES: [Place; 13] = [
    place("Asia/Seoul", 9, Summer::Never),
    place("Asia/Tokyo", 9, Summer::Never),
    place("Asia/Shanghai", 8, Summer::Never),
    place("Asia/Hong_Kong", 8, Summer::Never),
    place("Asia/Singapore", 8, Summer::Never),
    place("Australia/Sydney", 10, Summer::Sydney),
    place("Europe/London", 0, Summer::Europe),
    place("Europe/Paris", 1, Summer::Europe),
    place("Europe/Berlin", 1, Summer::Europe),
    place("America/New_York", -5, Summer::America),
    place("America/Chicago", -6, Summer::America),
    place("America/Los_Angeles", -8, Summer::America),
    place("UTC", 0, Summer::Never),
];

/// 부르는 말 → 저장하는 이름.
pub const NAMES: [(&str, &str); 26] = [
    ("서울", "Asia/Seoul"),
    ("한국", "Asia/Seoul"),
    ("도쿄", "Asia/Tokyo"),
    ("일본", "Asia/Tokyo"),
    ("베이징", "Asia/Shanghai"),
    ("중국", "Asia/Shanghai"),
    ("상하이", "Asia/Shanghai"),
    ("홍콩", "Asia/Hong_Kong"),
    ("싱가포르", "Asia/Singapore"),
    ("시드니", "Australia/Sydney"),
    ("런던", "Europe/London"),
    ("영국", "Europe/London"),
    ("파리", "Europe/Paris"),
    ("베를린", "Europe/Berlin"),
    ("독일", "Europe/Berlin"),
    ("뉴욕", "America/New_York"),
    ("미국 동부", "America/New_York"),
    ("시카고", "America/Chicago"),
    ("LA", "America/Los_Angeles"),
    ("로스앤젤레스", "America/Los_Angeles"),
    ("샌프란시스코", "America/Los_Angeles"),
    ("시애틀", "America/Los_Angeles"),
    ("미국 서부", "America/Los_Angeles"),
    ("UTC", "UTC"),
    ("GMT", "UTC"),
    ("세계 표준시", "UTC"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    /// 이 PC 가 맞춰 둔 시간대
    Here,
    Place(&'static Place),
}

impl Zone {
    /// 저장된 이름으로 찾는다. 모르는 이름이면 None.
    pub fn named(id: &str) -> Option<Zone> {
        PLACES.iter().find(|p| p.id == id).map(Zone::Place)
    }

    /// 그 순간의 벽시각.
    pub fn wall(self, at: f64) -> NaiveDateTime {
        match self {
            Zone::Here => Local.timestamp_opt(at.floor() as i64, 0).earliest().map(|t| t.naive_local()).unwrap_or_default(),
            Zone::Place(p) => {
                let utc = utc(at);
                utc + Duration::hours(p.offset(utc))
            }
        }
    }

    /// 그 벽시각의 순간들. 서머타임이 끝나는 날에는 둘(앞의 것부터)이고, 없는 시각이면 바뀌기 전 시계로 센 하나다.
    pub fn epochs(self, wall: NaiveDateTime) -> Vec<f64> {
        let secs = |utc: NaiveDateTime| utc.and_utc().timestamp() as f64;
        match self {
            Zone::Here => match Local.from_local_datetime(&wall) {
                chrono::LocalResult::Single(t) => vec![t.timestamp() as f64],
                chrono::LocalResult::Ambiguous(a, b) => vec![a.timestamp().min(b.timestamp()) as f64, a.timestamp().max(b.timestamp()) as f64],
                chrono::LocalResult::None => {
                    let before = Local.from_local_datetime(&(wall - Duration::hours(3))).earliest();
                    before.map(|b| secs(wall) - f64::from(b.offset().fix().local_minus_utc())).into_iter().collect()
                }
            },
            Zone::Place(p) => {
                let real = [p.hours + 1, p.hours].into_iter().filter(|h| p.offset(wall - Duration::hours(*h)) == *h);
                let real: Vec<f64> = real.map(|h| secs(wall - Duration::hours(h))).collect();
                if real.is_empty() {
                    vec![secs(wall - Duration::hours(p.hours))]
                } else {
                    real
                }
            }
        }
    }

    /// 그 벽시각의 순간(두 번 오면 앞의 것).
    pub fn epoch(self, wall: NaiveDateTime) -> f64 {
        self.epochs(wall).first().copied().unwrap_or_else(|| wall.and_utc().timestamp() as f64)
    }
}

fn utc(at: f64) -> NaiveDateTime {
    chrono::DateTime::from_timestamp(at.floor() as i64, 0).map(|t| t.naive_utc()).unwrap_or_default()
}

/// 그 달의 n 째(뒤에서는 -1) 일요일.
fn sunday(y: i32, month: u32, n: i64) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(y, month, 1).unwrap_or_default();
    let ahead = (7 - i64::from(first.weekday().num_days_from_sunday())) % 7;
    if n > 0 {
        return first + Duration::days(ahead + 7 * (n - 1));
    }
    let next = NaiveDate::from_ymd_opt(y + i32::from(month == 12), month % 12 + 1, 1).unwrap_or_default();
    let last = next - Duration::days(1);
    last - Duration::days(i64::from(last.weekday().num_days_from_sunday()))
}

impl Place {
    fn offset(&self, utc: NaiveDateTime) -> i64 {
        let y = utc.year();
        // 표준시로 본 벽시각에서 견준다. 바뀌는 때가 저마다 그 곳의 새벽이라 이쪽이 읽기 쉽다
        let std = utc + Duration::hours(self.hours);
        let at = |d: NaiveDate, h: i64| d.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::hours(h);
        let on = match self.summer {
            Summer::Never => false,
            Summer::America => at(sunday(y, 3, 2), 2) <= std && std < at(sunday(y, 11, 1), 1),
            Summer::Europe => at(sunday(y, 3, -1), 1) <= utc && utc < at(sunday(y, 10, -1), 1),
            Summer::Sydney => std >= at(sunday(y, 10, 1), 2) || std < at(sunday(y, 4, 1), 2),
        };
        self.hours + i64::from(on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap()
    }

    #[test]
    fn a_wall_time_may_come_twice_or_not_at_all() {
        let ny = Zone::named("America/New_York").unwrap();
        let twice = ny.epochs(wall(2026, 11, 1, 1, 30));
        assert_eq!((twice.len(), twice[1] - twice[0]), (2, 3600.0));
        let gone = ny.epochs(wall(2026, 3, 8, 2, 30));
        assert_eq!((gone.len(), ny.wall(gone[0])), (1, wall(2026, 3, 8, 3, 30)));
        assert_eq!(ny.wall(ny.epoch(wall(2026, 7, 1, 9, 0))), wall(2026, 7, 1, 9, 0));
    }

    #[test]
    fn summer_time_follows_each_place() {
        let hour = |id: &str, y, m, d| Zone::named(id).unwrap().wall(wall(y, m, d, 0, 0).and_utc().timestamp() as f64);
        assert_eq!(hour("Europe/London", 2026, 7, 1), wall(2026, 7, 1, 1, 0));
        assert_eq!(hour("Europe/Paris", 2026, 12, 1), wall(2026, 12, 1, 1, 0));
        assert_eq!(hour("Australia/Sydney", 2026, 12, 1), wall(2026, 12, 1, 11, 0));
        assert_eq!(hour("Australia/Sydney", 2026, 6, 1), wall(2026, 6, 1, 10, 0));
        assert_eq!(hour("America/Los_Angeles", 2026, 1, 1), wall(2025, 12, 31, 16, 0));
        assert_eq!(hour("Asia/Seoul", 2026, 1, 1), wall(2026, 1, 1, 9, 0));
    }

    #[test]
    fn every_name_leads_to_a_place() {
        assert!(NAMES.iter().all(|(_, id)| Zone::named(id).is_some()));
        assert!(Zone::named("Mars/Base").is_none());
    }
}

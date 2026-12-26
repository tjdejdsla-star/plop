//! 바탕 읽기가 모르는 말(격주, 셋째 주, 시간 구간, 다른 나라 시각)을 아는 말로 바꿔 두고, 읽은 규칙에 나중에 더한다.
use super::rule::{hm_text, Kind, Rule};
use super::scan::{count, day_list, DAY_ROW, NUMBERS};
use super::zone::{Zone, NAMES};
use crate::util::one_line;
use chrono::NaiveDateTime;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// 앞의 것이 더 긴 말이다("첫째"를 "첫"으로 읽지 않게)
const NTH: [(&str, i64); 10] =
    [("첫째", 1), ("둘째", 2), ("두째", 2), ("셋째", 3), ("세째", 3), ("넷째", 4), ("네째", 4), ("다섯째", 5), ("마지막", -1), ("첫", 1)];

const TIME: &str = r"(?:(오전|오후|아침|낮|저녁|밤)\s*)?(\d{1,2})\s*(?:시(?:\s*(\d{1,2})\s*분|\s*(반))?|:(\d{2}))";

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&$pat).unwrap());)* };
}

rx! {
    PLACE = {
        let mut names: Vec<&str> = NAMES.iter().map(|(n, _)| *n).collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
        format!(r"(?i)({})\s*(?:시간|시각|기준|표준시)(?:\s*(?:기준으로|기준|으로|로))?\s*", names.join("|"))
    };
    NTH_DAY = format!(r"(?:(?:매달|매월|달마다)\s*)?({})\s*주\s*([월화수목금토일])요일", NTH.map(|(n, _)| n).join("|"));
    WEEKS = r"격주(?:로)?|(\d|두|세|네)\s*주\s*(?:마다|에\s*한\s*번(?:씩)?)";
    EVERY = format!(r"(?:(\d{{1,3}})\s*(분|시간)\s*마다|({NUMBERS})\s*시간\s*마다|매\s*시간(?:마다)?)");
    RANGE = format!(r"{TIME}\s*(?:부터|~|-|에서)\s*{TIME}\s*(?:까지|사이)?(?:에는|에|엔)?\s*");
    ON_DAYS = format!(r"(?:(평일|주중|주말)|매주\s*({DAY_ROW}))(?:에는|에|엔|마다)?\s*");
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    /// 저장하는 이름과 부른 말
    place: Option<(&'static str, &'static str)>,
    /// 매달 몇째 주(마지막은 -1) 무슨 요일
    nth: Option<(i64, u32)>,
    /// 몇 주마다
    weeks: Option<i64>,
    /// "N분마다"를 하는 시간 구간과 요일
    window: Option<[(u32, u32); 2]>,
    days: Option<Vec<u32>>,
}

/// 찾은 자리를 다른 말로 바꾼다.
fn swap(t: &str, c: &Captures, to: &str) -> String {
    let (a, b) = c.get(0).map_or((0, 0), |m| (m.start(), m.end()));
    format!("{}{to}{}", &t[..a], &t[b..])
}

fn clock(c: &Captures, from: usize) -> (u32, u32) {
    let n = |i: usize| c.get(from + i).and_then(|m| m.as_str().parse::<u32>().ok());
    let (h, m) = (n(1).unwrap_or(0), n(4).or(n(2)).unwrap_or(0) + if c.get(from + 3).is_some() { 30 } else { 0 });
    let late = matches!(c.get(from).map(|m| m.as_str()), Some("오후" | "저녁" | "밤"));
    (if late && h < 12 { h + 12 } else { h }, m)
}

/// "9시부터 18시까지". 오후를 빼고 말한 끝("9시부터 6시까지")은 오후로 본다.
fn range(c: &Captures) -> Option<[(u32, u32); 2]> {
    let (a, mut b) = (clock(c, 1), clock(c, 6));
    if c.get(6).is_none() && b <= a && b.0 < 12 {
        b.0 += 12;
    }
    (a < b && b.0 < 24 && a.1 < 60 && b.1 < 60).then_some([a, b])
}

/// 아는 말로 바꾼 글과, 바꾼 것.
pub fn take(text: &str) -> (String, Extra) {
    let (mut t, mut ex) = (text.to_string(), Extra::default());
    if let Some(c) = PLACE.captures(&t) {
        if let Some((name, id)) = NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(&c[1])) {
            ex.place = Some((id, name));
            t = swap(&t, &c, "").trim().to_string();
        }
    }
    if let Some(c) = NTH_DAY.captures(&t) {
        let nth = NTH.iter().find(|(n, _)| *n == &c[1]).map_or(1, |(_, n)| *n);
        ex.nth = day_list(&c[2]).first().map(|d| (nth, *d));
        t = swap(&t, &c, &format!("매주 {}요일", &c[2]));
    } else if let Some(c) = WEEKS.captures(&t) {
        let n = c.get(1).map_or(Some(2), |m| count(m.as_str())).filter(|n| (2..=8).contains(n));
        if n.is_some() {
            ex.weeks = n;
            t = swap(&t, &c, "매주");
        }
    }
    if let Some((a, b)) = EVERY.find(&t).map(|m| (m.start(), m.end())) {
        // "9시부터 6시 30분마다"의 30분은 간격이라, 간격을 뺀 앞뒤에서만 구간을 찾는다
        let (mut before, mut after) = (t[..a].to_string(), t[b..].to_string());
        for part in [&mut before, &mut after] {
            ex.hours(part);
        }
        t = format!("{before}{}{after}", &t[a..b]);
    }
    (one_line(&t), ex)
}

impl Extra {
    /// "N분마다"를 하는 시간 구간과 요일을 읽고 뗀다.
    fn hours(&mut self, t: &mut String) {
        if let Some((c, w)) = RANGE.captures(t).and_then(|c| range(&c).map(|w| (c, w))).filter(|_| self.window.is_none()) {
            self.window = Some(w);
            *t = swap(t, &c, "");
        }
        if let Some(c) = ON_DAYS.captures(t).filter(|_| self.days.is_none()) {
            self.days = Some(match (c.get(1).map(|m| m.as_str()), c.get(2)) {
                (_, Some(row)) => day_list(row.as_str()),
                (Some("주말"), _) => vec![5, 6],
                _ => vec![0, 1, 2, 3, 4],
            });
            *t = swap(t, &c, "");
        }
    }

    /// 읽은 규칙에 더해 다음 차례까지 정한다. 서로 맞지 않는 말이면 None.
    pub fn apply(&self, mut rule: Rule, once: Option<NaiveDateTime>, now: f64) -> Option<(Rule, f64)> {
        if let Some((nth, wd)) = self.nth {
            if rule.kind != Kind::Weekly {
                return None;
            }
            rule = Rule { kind: Kind::Monthly, nth: Some(nth), wd: Some(wd), at: rule.at, ..Rule::default() };
        }
        if let Some(n) = self.weeks {
            if rule.kind != Kind::Weekly {
                return None;
            }
            let first = rule.next(now).unwrap_or(now);
            (rule.every, rule.anchor) = (Some(n), Some(Zone::Here.wall(first).date().to_string()));
        }
        if self.window.is_some() || self.days.is_some() {
            if rule.kind != Kind::Every {
                return None;
            }
            rule.win = self.window.map(|w| w.map(hm_text));
            rule.days = self.days.clone();
        }
        if let Some((id, name)) = self.place {
            (rule.tz, rule.tz_say) = (Some(id.into()), Some(name.into()));
        }
        let next = match once {
            Some(wall) => Some(rule.zone()?.epoch(wall)).filter(|t| *t > now),
            None => rule.next(now),
        }?;
        Some((rule, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_words_become_known_ones() {
        let (t, ex) = take("평일 9시부터 6시까지 30분마다 확인해 줘");
        assert_eq!((t.as_str(), ex.window, ex.days), ("30분마다 확인해 줘", Some([(9, 0), (18, 0)]), Some(vec![0, 1, 2, 3, 4])));
        let (t, ex) = take("매달 마지막 주 금요일 오후 5시에 회고 정리해 줘");
        assert_eq!((t.as_str(), ex.nth), ("매주 금요일 오후 5시에 회고 정리해 줘", Some((-1, 4))));
        assert_eq!(take("뉴욕 시간 매일 9시에 요약해 줘").0, "매일 9시에 요약해 줘");
        assert_eq!(take("내일 9시에 요약해 줘").1, Extra::default());
    }
}

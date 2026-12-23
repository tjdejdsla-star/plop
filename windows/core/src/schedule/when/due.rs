//! 할 일과 일정에 붙은 때(server/rules.py 의 due). "3시에 책 반납" → 오늘(지났으면 내일) 15:00, "금요일까지 서류 제출" → 금요일, 시각 없음.
//! 되풀이("매일 8시")는 할 일의 때가 아니라 예약 몫이라 None.
use super::ko::{past_year, resolve, starts, Sense};
use super::scan::{scan, Close};
use super::zone::Zone;
use super::{en, rule};
use crate::util::one_line;
use chrono::{Duration, NaiveTime};
use fancy_regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Due {
    /// YYYY-MM-DD
    pub day: String,
    /// HH:MM
    pub time: Option<String>,
    /// 때로 읽은 말
    pub phrase: String,
    /// 때를 뗀 글
    pub rest: String,
}

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    // 숫자로만 적은 날짜("12/24", "12.24.", "12/24(목)"). 버전(2.0.1)·분수·단위가 붙은 수(1.5배)는 건드리지 않는다
    NUM_DATE = concat!(
        r"(?i)(?<![\w./])(1[0-2]|0?[1-9])\s?([/.])\s?(3[01]|[12]\d|0?[1-9])\.?(?![\d./%])(\s?[(（][월화수목금토일][)）])?",
        r"(?!\s*(?:조각|정도|쯤|만큼|이상|이하|컵|스푼|큰술|작은술|배|개|명|번|점|퍼|프로|버전|판|kg|g|cm|mm|km|m|ml|l|gb|mb|인치|원|만|억|천|달러|시간|분|초|년|월|주|회|쪽|장|권|차|도)\b)"
    );
    DATE_CUE = r"^\s*(일|날|에|까지|부터|[월화수목금토일]요일|오전|오후|아침|점심|저녁|밤|낮|새벽|\d{1,2}\s*시)";
    YEAR_BEFORE = r"20\d\d\s?[./]\s?$";
    LAST = r"(저번|지난|전)\s*주?\s*$";
    BARE = r"\d+\s*일|\d\s?[-./]\s?\d|[월화수목금토일]요일";
    RELATIVE = r"오늘|금일|내일|낼|모레|글피|어제|뒤|후|이따|주|달|해";
    JOSA_HEAD = r"^(은|는|에는|엔|에)\s+";
}

const FRACTIONS: [(u32, u32); 5] = [(1, 2), (1, 3), (2, 3), (1, 4), (3, 4)];

fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

/// "12/24"를 "12월 24일"로.
pub fn dates_in_words(t: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    for c in NUM_DATE.captures_iter(t).flatten() {
        let Some(m) = c.get(0) else { continue };
        let (month, day) = (c[1].parse().unwrap_or(0), c[3].parse().unwrap_or(0));
        let cue = c.get(4).is_some() || has(&DATE_CUE, &t[m.end()..]);
        let edge = m.start() == 0 || m.end() == t.len();
        let skip = day > rule::last_day(2024, month) // 2월은 29일까지로 본다
            || has(&YEAR_BEFORE, &t[..m.start()])
            || (&c[2] == "." && !cue && !edge)
            || (&c[2] == "/" && !cue && FRACTIONS.contains(&(month, day)));
        if !skip {
            out += &t[from..m.start()];
            out += &format!("{month}월 {day}일");
            from = m.end();
        }
    }
    out + &t[from..]
}

fn ko(text: &str, now: f64) -> Option<Due> {
    let t = one_line(text);
    if !(3..=300).contains(&t.chars().count()) {
        return None;
    }
    let t = dates_in_words(&t);
    let wall = Zone::Here.wall(now);
    let mut best: Option<(usize, Due)> = None;
    for a in starts(&t) {
        if has(&LAST, &t[..a]) {
            continue; // "저번주 금요일"은 지난 때
        }
        let Some((s, b)) = scan(&t, a) else { continue };
        if s.rep.is_some() || s.close == Some(Close::Each) {
            return None;
        }
        if s.close == Some(Close::From) || (s.rel.is_some() && s.soft && s.day.is_none()) {
            continue;
        }
        let said = &t[a..b];
        let timed = s.hm.is_some() || s.part.is_some() || s.rel.is_some();
        // 날짜나 요일만 적은 때는 그날이 끝나기 전에는 지난 때가 아니다
        let all_day = !timed && has(&BARE, said) && !has(&RELATIVE, said);
        let from = if all_day { wall.date().and_time(NaiveTime::MIN) - Duration::seconds(1) } else { wall };
        let Some(Sense::Once(next)) = resolve(&s, from, true) else {
            if past_year(&s, wall) {
                return None;
            }
            continue;
        };
        let span = said.chars().count();
        if best.as_ref().is_none_or(|(n, _)| span > *n) {
            let rest = one_line(&format!("{} {}", &t[..a], &t[b..]));
            let rest = JOSA_HEAD.replacen(rest.trim_matches([' ', ',', '·']), 1, "").into_owned();
            let time = timed.then(|| next.format("%H:%M").to_string());
            best = Some((span, Due { day: next.date().to_string(), time, phrase: said.trim().into(), rest }));
        }
    }
    best.map(|(_, d)| d)
}

pub fn due(text: &str, now: f64) -> Option<Due> {
    ko(text, now).or_else(|| if en::fits(text) { en::due(text, now) } else { None })
}

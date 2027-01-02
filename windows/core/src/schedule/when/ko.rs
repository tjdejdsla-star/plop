//! 한국어 때 읽기(server/when.py). 확실할 때만 때로 본다: 때가 내용을 꾸미는 말일 수 있으면("내일 9시 회의 자료", "3시에 있는 회의",
//! "8시까지 써 줘") 예약이 아니다. 글에 "예약해 줘"가 있으면 너그럽게 읽는다.
use super::extra::{self, Extra};
use super::rule::{next_month, put_clock, weekday, Kind, Rule};
use super::scan::{scan, Close, Day, Repeat, Slots, START};
use super::zone::Zone;
use super::{Found, When};
use crate::util::one_line;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use fancy_regex::Regex;
use std::sync::LazyLock;

/// "N분마다"의 가장 짧은 간격(분). 이보다 잦으면 한도를 빨리 쓴다
const MIN_EVERY: i64 = 30;
/// 때 없이 날만 말했을 때의 시각
const MORNING: (u32, u32) = (8, 0);
const PART_AT: [(&str, (u32, u32)); 8] =
    [("새벽", (6, 0)), ("아침", (8, 0)), ("오전", (9, 0)), ("점심", (12, 0)), ("낮", (13, 0)), ("오후", (14, 0)), ("저녁", (18, 0)), ("밤", (21, 0))];

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    // 때 바로 뒤에 이런 말이 오면 때가 내용을 꾸민다("3시에 있는 회의", "내일 8시에 할 발표")
    CLAUSE = concat!(
        r"^\s*\S*(있는|있을|있던|있었던|없는|하는|할|한|했던|되는|될|된|열리는|열릴|시작하는|끝나는|끝날|가는|갈|오는|올|보는|볼|본|쓰는|쓸|먹는|먹을|읽는|읽을|입을|마실|",
        r"만나는|만날|내는|낼|보낼|드릴|줄|배울|들을|잡힌|예정된|예정인)(?=\s|$)"
    );
    // 지난 일을 묻는 말("오늘 3시에 뭐 했어?")
    PAST = r"(었|았|였|했|됐|왔|갔)(어|지|나|니|는지|던가|더라|습니까|어요|나요|을까)?[?？.!~\s]*$";
    CUE_HEAD = r"^\s*예약\s*[:：]\s*";
    CUE_TAIL = r"\s*(?:으로|로|에)?\s*예약\s*(?:해|해서|걸어|잡아)?\s*(?:줘|주세요|줄래|놔|놔\s*줘|둬|둬\s*줘)[.!~\s]*$";
    PUNCT_END = r"^[\s.!?？~,]*$";
    JOSA_HEAD = r"^(은|는|에는|엔)\s+";
}

fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

fn part_at(p: &str) -> Option<(u32, u32)> {
    PART_AT.iter().find(|(k, _)| *k == p).map(|(_, at)| *at)
}

/// 읽은 시각을 (시, 분)으로. 오전·오후를 말하지 않았으면 가까운 쪽으로 어림한다. 틀리면 None.
fn clock(s: &Slots, today: bool, now: NaiveDateTime) -> Option<(u32, u32)> {
    let part = s.part.as_deref();
    let Some(said) = s.hm else { return part.and_then(part_at) };
    let (h, m) = (said.hour, said.min);
    if h > 24 || m > 59 || (h == 24 && m > 0) {
        return None;
    }
    if (said.exact && part.is_none()) || h > 12 {
        return Some((h % 24, m));
    }
    let hour = match part {
        Some("오전" | "아침" | "새벽") => h % 12,
        Some("오후" | "저녁") if h < 12 => h + 12,
        Some("밤") if h == 12 => 0,
        Some("밤") if h >= 6 => h + 12,
        Some("낮" | "점심") if h <= 6 => h + 12,
        Some(_) => h,
        None if h == 12 => 12,
        None if h <= 6 => h + 12,
        // 7~11시: 보통은 오전. 오늘인데 오전이 이미 지났고 오후가 남았으면 오후로 본다
        None if today && (now.hour(), now.minute()) >= (h, m) && (now.hour(), now.minute()) < (h + 12, m) => h + 12,
        None => h,
    };
    Some((hour, m))
}

/// 읽은 날. 없는 날짜면 None.
fn day(d: Day, now: NaiveDateTime) -> Option<NaiveDate> {
    let today = now.date();
    let monday = today - Duration::days(i64::from(weekday(today)));
    let next = next_month(today.year(), today.month());
    match d {
        Day::Ahead(n) => Some(today + Duration::days(n)),
        Day::Week(wd, Some(1)) => Some(monday + Duration::days(7 + i64::from(wd))),
        Day::Week(wd, Some(_)) => Some(monday + Duration::days(i64::from(wd))).map(|d| if d >= today { d } else { d + Duration::days(7) }),
        Day::Week(wd, None) => Some(today + Duration::days(i64::from((7 + wd - weekday(today)) % 7))),
        Day::NextMonth(d) => NaiveDate::from_ymd_opt(next.0, next.1, d),
        Day::Date { year: Some(y), month, day } => NaiveDate::from_ymd_opt(y, month?, day).filter(|d| *d >= today),
        Day::Date { year: None, month, day } => {
            let hit = NaiveDate::from_ymd_opt(today.year(), month?, day)?;
            if hit >= today {
                Some(hit)
            } else {
                NaiveDate::from_ymd_opt(today.year() + 1, month?, day)
            }
        }
        Day::Num(d) if d >= today.day() => NaiveDate::from_ymd_opt(today.year(), today.month(), d),
        Day::Num(d) => NaiveDate::from_ymd_opt(next.0, next.1, d),
    }
}

/// 해까지 적은 지난 날인가. "2025년 12월 26일 3시"에서 해를 떼고 올해의 그날로 읽지 않게 한다.
pub(super) fn past_year(s: &Slots, now: NaiveDateTime) -> bool {
    matches!(s.day, Some(d @ Day::Date { year: Some(_), .. }) if day(d, now).is_none())
}

/// 읽은 것의 뜻: 되풀이 규칙, 또는 한 번짜리의 벽시각. 뜻이 안 서면 None.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Sense {
    Repeat(Box<Rule>),
    Once(NaiveDateTime),
}

pub(super) fn resolve(s: &Slots, now: NaiveDateTime, lenient: bool) -> Option<Sense> {
    if let Some(rep) = &s.rep {
        return repeat(rep, s, now, lenient).map(|r| Sense::Repeat(r.into()));
    }
    let bare = s.day.is_none() && s.rel.is_none();
    if s.close == Some(Close::Each) && bare {
        // "아침마다", "아침 8시마다"
        return clock(s, false, now).map(|at| Sense::Repeat(Rule::daily(at).into()));
    }
    if let Some(mins) = s.rel {
        return later(mins, s, now).map(Sense::Once);
    }
    let on = match s.day {
        Some(d) => Some(day(d, now)?),
        None => None,
    };
    let today = on.is_none_or(|d| d == now.date());
    let at = clock(s, today, now);
    if at.is_none() && (s.hm.is_some() || s.part.is_some() || !lenient || on.is_none()) {
        return None;
    }
    let mut next = put_clock(on.unwrap_or(now.date()).and_time(chrono::NaiveTime::MIN), at.unwrap_or(MORNING));
    if s.part.as_deref() == Some("밤") && s.hm.is_some_and(|h| h.hour == 12) {
        next += Duration::days(1); // "오늘 밤 12시"는 다음 날 0시
    }
    if next <= now {
        next += match s.day {
            None => Duration::days(1),                     // 오늘 3시가 지났으면 내일
            Some(Day::Week(_, None)) => Duration::days(7), // 금요일 저녁에 말한 "금요일 3시"는 다음 주
            Some(_) => return None,                        // 이미 지난 때는 예약할 수 없다
        };
    }
    Some(Sense::Once(next))
}

fn repeat(rep: &Repeat, s: &Slots, now: NaiveDateTime, lenient: bool) -> Option<Rule> {
    if let Repeat::Every(n) = rep {
        return (MIN_EVERY..=24 * 60).contains(n).then(|| Rule { kind: Kind::Every, min: Some(*n), ..Rule::default() });
    }
    let at = match clock(s, false, now) {
        Some(at) => at,
        // "매일 일기 쓰는 법"처럼 때가 없으면 되풀이로 보지 않는다
        None if s.close != Some(Close::Each) && !lenient => return None,
        None => MORNING,
    };
    let mut rule = Rule::daily(at);
    match rep {
        Repeat::Weekly(days) => {
            rule.kind = Kind::Weekly;
            rule.days = Some(days.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| vec![weekday(now.date())]));
        }
        Repeat::Monthly(d) => {
            rule.kind = Kind::Monthly;
            rule.day = Some(d.unwrap_or(i64::from(now.day()))).filter(|d| *d == -1 || (1..=31).contains(d));
            rule.day?;
        }
        _ => {}
    }
    Some(rule)
}

/// "30분 뒤", "사흘 뒤 아침 9시"의 그 '뒤'.
fn later(mins: i64, s: &Slots, now: NaiveDateTime) -> Option<NaiveDateTime> {
    if s.day.is_some() {
        return None;
    }
    let mut at = now + Duration::minutes(mins);
    if s.hm.is_some() || s.part.is_some() {
        if mins < 1440 {
            return None;
        }
        at = put_clock(at, clock(s, false, now)?);
    }
    let at = put_clock(at, (at.hour(), at.minute()));
    (at > now).then_some(at)
}

/// 이 때 표현이 '언제 할지'를 말한 것이 확실한가(내용을 꾸미는 말이 아닌가).
fn sure(s: &Slots, at_start: bool, at_end: bool, after: &str) -> bool {
    if matches!(s.close, Some(Close::Until | Close::From)) || has(&CLAUSE, after) {
        return false; // 마감("8시까지")이나 내용("3시부터 5시까지 회의", "내일 아침에 먹을 것")
    }
    if s.rep.is_some() || s.close == Some(Close::Each) {
        return true;
    }
    let (said, part, day) = (s.hm.is_some(), s.part.is_some(), s.day.is_some());
    let to = s.close == Some(Close::At);
    if s.rel.is_some() {
        return to || !s.soft || at_end;
    }
    if at_start {
        return to && (said || (day && part));
    }
    at_end && (said || (part && (day || to)))
}

fn turn(sense: Sense, ex: &Extra, now: f64) -> Option<(Rule, f64)> {
    let (rule, next) = match sense {
        Sense::Repeat(rule) => (*rule, None),
        Sense::Once(wall) => (Rule::once(), Some(wall)),
    };
    ex.apply(rule, next, now)
}

/// 글에서 때를 찾는다. 확실할 때만.
pub(super) fn find(text: &str, now: f64, booking: bool) -> Option<Found> {
    let mut t = one_line(text);
    if !(4..=2000).contains(&t.chars().count()) {
        return None;
    }
    let mut lenient = false;
    for cue in [&CUE_HEAD, &CUE_TAIL] {
        let new = cue.replacen(&t, 1, "").trim().to_string();
        if new != t {
            (t, lenient) = (new, true);
        }
    }
    let (t, ex) = extra::take(&t);
    let wall = Zone::Here.wall(now);
    let mut best: Option<(usize, Sense, String)> = None;
    for a in starts(&t) {
        let Some((s, b)) = scan(&t, a) else { continue };
        // 예약 칸에서 맨 앞에 반복 주기와 시각을 명시해도 “실패한”을 뒤의 명사를 꾸미는 말로만 읽으면 시각을 놓친다.
        let scheduled = booking && a == 0 && s.rep.is_some() && s.hm.is_some() && s.close == Some(Close::At);
        if !(lenient || scheduled || sure(&s, a == 0, has(&PUNCT_END, &t[b..]), &t[b..])) {
            continue;
        }
        let Some(sense) = resolve(&s, wall, lenient) else {
            if past_year(&s, wall) {
                return None;
            }
            continue;
        };
        let rest = format!("{} {}", &t[..a], &t[b..]);
        let rest = one_line(rest.trim_matches([' ', ',', '·']));
        let rest = JOSA_HEAD.replacen(&rest, 1, "").into_owned();
        if rest.chars().count() < 2 || has(&PAST, &rest) {
            continue;
        }
        let span = t[a..b].chars().count();
        if best.as_ref().is_none_or(|(n, ..)| span > *n) {
            best = Some((span, sense, rest));
        }
    }
    let (_, sense, rest) = best?;
    let (rule, next) = turn(sense, &ex, now)?;
    Some(Found { when: When { rule, next }, rest, lenient })
}

/// 때 표현이 시작할 수 있는 자리들. 낱말 가운데는 뺀다.
pub(super) fn starts(t: &str) -> Vec<usize> {
    START.find_iter(t).map(|m| m.start()).filter(|a| *a == 0 || t[..*a].ends_with([' ', ',', '('])).collect()
}

/// 글 전체가 때 표현일 때 읽는다("저녁 9시", "매주 월요일 8시").
pub fn read(phrase: &str, now: f64) -> Option<When> {
    let (t, ex) = extra::take(&one_line(phrase));
    let (s, b) = scan(&t, 0)?;
    if !has(&PUNCT_END, &t[b..]) || matches!(s.close, Some(Close::Until | Close::From)) {
        return None;
    }
    let (rule, next) = turn(resolve(&s, Zone::Here.wall(now), true)?, &ex, now)?;
    Some(When { rule, next })
}

//! 대화 AI 가 쓴 `[예약]` 한 줄과, 있는 예약을 바꾸는 일(server/schedule.py book, change).
use super::command::{act, Act};
use super::line::{self, actionable, asks_time, extras, find, has, phrase};
use super::row::{self, Booked, From, New, DAILY, REMIND, RUN};
use super::when::{self, say, Event, When};
use super::{event, words};
use crate::prelude::*;
use fancy_regex::Regex;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&$pat.replace("{N}", NUMBER)).unwrap());)* };
}

const NUMBER: &str = r"^(?:예약\s*|일정\s*)?(\d{1,6})\s*번\s*(?:예약|일정)?\s*";

rx! {
    DO = r"{N}(취소|삭제|지우기|멈추기|멈춤|끄기|다시\s*켜기|켜기|지금\s*하기)[\s.]*$";
    EDIT = r"{N}\|\s*(.+)$";
    TELL = r"^알림\s*[:：]\s*(.+)$";
    ASK = r"(?:줘|줘요|주세요)[\s.!]*$";
    SAME = r"^(?:그대로|같은\s*(?:때|시각|시간)|기존(?:\s*(?:때|시각|시간))?|-)$";
    DAY = r"\d\s*일|\d[-/]\d|요일|오늘|내일|모레|글피|다음|이번";
}

/// 예약에 바꿀 것. 빈 칸은 그대로 둔다.
#[derive(Clone, Copy, Debug, Default)]
pub struct Change<'a> {
    pub at: &'a str,
    pub text: &'a str,
    pub kind: Option<&'static str>,
}

/// 한 줄을 처리하고 답할 글. 알아듣지 못하면 None(부르는 쪽이 일로 맡긴다).
/// "언제 | 할 일", "언제 | 알림: 알릴 말", "3번 취소"(멈추기·다시 켜기·지금 하기), "3번 | 새 때 | 새 할 일"(할 일은 바뀔 때만).
/// said: 이 예약 하나만 부탁한 말이면 그 말. AI 가 적은 때를 못 읽으면 여기서 다시 찾는다.
pub fn book(app: &A, text: &str, said: &str, from: From) -> Option<String> {
    let (s, text, now) = (&app.store, one_line(text), now());
    let number = |c: &fancy_regex::Captures<str>| c[1].parse::<i64>().unwrap_or(0);
    if let Some(c) = find(&DO, &text) {
        let id = number(&c);
        return Some(act(app, id, Act::read(&c[2])?).unwrap_or_else(|| format!("{id}번 예약은 없어요.\n{}", words::list(s))));
    }
    if let Some(c) = find(&EDIT, &text) {
        let b = row::one(s, number(&c)).filter(Booked::live)?;
        return match change_line(s, &b, &c[2], now) {
            Ok(b) => Some(format!("예약을 바꿨어요. {}", words::line(&b, ""))),
            Err(_) => None,
        };
    }
    let mut new = match text.split_once('|') {
        Some((at, what)) if !what.trim().is_empty() => {
            split(s, at.trim(), what.trim(), now).or_else(|| line::read(s, &format!("{}에 {}", at.trim(), what.trim()), true, now))
        }
        _ => line::read(s, &text, true, now),
    };
    if new.is_none() && !said.is_empty() {
        new = line::read(s, said, true, now);
    }
    Some(row::add(s, &new?, from).map_or_else(|e| e, |b| words::made(&b)))
}

/// "매일 오전 8시 | 날씨 알려 줘"의 두 칸.
fn split(s: &Store, at: &str, what: &str, now: f64) -> Option<New> {
    let (bare, mut more) = extras(s, &phrase(at), now);
    let when = when::read(&bare, now)?;
    if !when.rule.repeats() {
        more = line::Extras::default(); // 한 번짜리에 '언제까지·몇 번'은 뜻이 없다
    }
    let (_, inner) = extras(s, what, now);
    let tell = find(&TELL, what).map(|c| c[1].to_string());
    let kind = if tell.is_some() { REMIND } else { RUN };
    Some(New { more: more.more, quiet: inner.quiet, checks: inner.checks, project: inner.project, ..New::of(tell.as_deref().unwrap_or(what), when, kind) })
}

/// "3번 | …"의 뒤쪽: 두 칸이면 때와 할 일, 한 칸이면 어느 쪽인지 읽어 가른다.
fn change_line(s: &Store, b: &Booked, cells: &str, now: f64) -> Result<Booked, String> {
    let (at, what) = match cells.split_once('|') {
        None => one_cell(b, cells.trim(), now),
        Some((at, what)) if has(&SAME, at.trim()) => (String::new(), what.trim().to_string()),
        Some((at, what)) => (at.trim().to_string(), what.trim().to_string()),
    };
    let tell = find(&TELL, &what).map(|c| c[1].to_string());
    let kind = match &tell {
        Some(_) => Some(REMIND),
        None => (b.kind == REMIND && b.event().is_none() && has(&ASK, &what)).then_some(RUN),
    };
    change(s, b, Change { at: &at, text: tell.as_deref().unwrap_or(&what), kind }, now)
}

/// "매일 오전 7시"면 때, "부산 날씨 알려 줘"면 할 일, "매일 오전 7시 부산 날씨 알려 줘"면 둘 다 → (때, 할 일).
fn one_cell(b: &Booked, cell: &str, now: f64) -> (String, String) {
    let at = phrase(cell);
    let (time, text) = (|| (at.clone(), String::new()), || (String::new(), cell.to_string()));
    if has(&TELL, cell) {
        return text();
    }
    if b.event().is_some() {
        return if event::read(&at, now).is_some() || asks_time(cell) { time() } else { text() };
    }
    if when::read(&at, now).is_some() {
        return time();
    }
    if let Some(rest) = when::find(&at, now).map(|f| f.rest).filter(|r| *r != at && actionable(r)) {
        if let Some(front) = at.strip_suffix(rest.as_str()) {
            return (front.trim().to_string(), rest);
        }
    }
    if actionable(cell) || !asks_time(cell) {
        text()
    } else {
        time()
    }
}

/// 때와 할 일을 바꾼다. 못 바꾸면 사람에게 할 말.
pub fn change(s: &Store, b: &Booked, c: Change, now: f64) -> Result<Booked, String> {
    if let Some(e) = b.event() {
        return change_event(s, b, e, c, now);
    }
    if !c.at.is_empty() {
        let mut when = when::read(&phrase(c.at), now).ok_or("언제인지(when) 알아듣지 못했어요.")?;
        keep_place(&b.rule, &mut when, now);
        row::set_when(s, b.id, &when, &say::when(&when.rule, when.next, now));
    }
    let kind = c.kind.filter(|_| b.kind != DAILY).unwrap_or(&b.kind);
    let text = if c.text.chars().count() >= 2 && b.kind != DAILY { c.text } else { &b.text };
    if text != b.text || kind != b.kind {
        row::set_text(s, b.id, text, kind);
    }
    row::one(s, b.id).ok_or_else(|| "그 예약은 없어요.".into())
}

/// 다른 나라 시각으로 하던 예약의 시각만 바꾸면 그 나라 시각으로 바꾼 것이다.
fn keep_place(old: &when::Rule, new: &mut When, now: f64) {
    if new.rule.tz.is_some() || old.tz.is_none() || !new.rule.repeats() {
        return;
    }
    let rule = when::Rule { tz: old.tz.clone(), tz_say: old.tz_say.clone(), ..new.rule.clone() };
    if let Some(next) = rule.next(now) {
        *new = When { rule, next };
    }
}

/// 일정은 날·시각·이름이 함께 바뀐다. "오후 3시"면 날은 그대로, "28일"이면 시각은 그대로.
fn change_event(s: &Store, b: &Booked, e: &Event, c: Change, now: f64) -> Result<Booked, String> {
    let mut e = e.clone();
    if c.text.chars().count() >= 2 {
        e.title = head(c.text, 80);
    }
    let mut next = b.next;
    if !c.at.is_empty() {
        let at = phrase(c.at);
        let moment = event::read(&at, now);
        if let Some(m) = &moment {
            if has(&DAY, &at) {
                e.day = m.day.clone();
            }
            e.time = m.time.clone().or(e.time);
        }
        next = moment.and_then(|_| event::remind_at(&e, now));
        if next.is_none() {
            return Err("언제인지(when) 알아듣지 못했거나 지난 때예요.".into());
        }
    }
    let (text, said) = (event::text(&e, now), event::say(&e, now));
    let when = When { rule: when::Rule { event: Some(e), ..b.rule.clone() }, next: next.unwrap_or(now) };
    row::set_when(s, b.id, &when, &said);
    row::set_text(s, b.id, &text, &b.kind);
    row::one(s, b.id).ok_or_else(|| "그 예약은 없어요.".into())
}

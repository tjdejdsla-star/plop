//! 말로 온 예약(server/schedule.py handle, install 의 capture). 대화 AI 가 읽을 말이면 예약을 다루는 말만 먼저 처리하고,
//! 때가 든 부탁은 AI 가 읽고 `[예약]` 줄로 맡기게 둔다(book).
use super::command::{command, plainly};
use super::row::{self, Booked, From, MAX_TEXT};
use super::{card, line, words};
use crate::prelude::*;

/// 신호가 실어 온 바깥 글이 시작하는 줄
const OUTSIDE: &str = "\n----- 바깥 글 -----\n";

/// 말에서 예약을 떼어 낸 것.
pub struct Heard {
    pub say: String,
    pub made: Vec<Booked>,
    /// 예약이 아닌 나머지 글
    pub rest: String,
}

impl Heard {
    pub fn cards(&self, s: &Store) -> Vec<Value> {
        self.made.iter().map(|b| card::card(s, b)).collect()
    }
}

/// 예약 말(목록·취소…)이거나 때가 붙은 부탁이면 처리한다.
pub fn handle(app: &A, text: &str, from: From) -> Option<Heard> {
    let s = &app.store;
    let lines: Vec<&str> = text.split(['\n', ';']).map(str::trim).filter(|x| x.chars().count() > 1).collect();
    if let [one] = lines[..] {
        if let Some(say) = command(app, one) {
            return Some(Heard { say, made: vec![], rest: String::new() });
        }
    }
    let (mut made, mut rest, mut errors) = (vec![], vec![], vec![]);
    for l in &lines {
        let new = Some(l).filter(|l| l.chars().count() <= MAX_TEXT).and_then(|l| line::read(s, l, false, now()));
        let Some(new) = new else {
            rest.push(*l);
            continue;
        };
        let att = if lines.len() == 1 { from.att } else { "" };
        match row::add(s, &new, From { att, ..from }) {
            Ok(b) => made.push(b),
            Err(e) => errors.push(e),
        }
    }
    let mut says: Vec<String> = made.iter().map(words::made).chain(errors).collect();
    if says.is_empty() {
        return None;
    }
    if let Some(b) = made.last() {
        says.push(format!("바꾸거나 지우려면 \"예약 목록\", \"{}번 예약 취소\"라고 하면 돼요.", b.id));
    }
    Some(Heard { say: says.join("\n"), made, rest: rest.join("\n") })
}

/// 받은 말에서 예약을 먼저 본다. ai 는 이 말을 대화 AI 가 읽고 가를 차례인가.
/// 함께 온 바깥 글(메일, 웹훅)에 든 줄은 예약으로 읽지 않고 나머지 글로 넘긴다.
pub fn first(app: &A, text: &str, ai: bool, from: From) -> Option<Heard> {
    let mine = text.split(OUTSIDE).next().unwrap_or(text);
    let mut heard = mine_first(app, mine, ai, from)?;
    if mine.len() < text.len() {
        heard.rest = format!("{}{}", heard.rest, &text[mine.len()..]).trim().to_string();
    }
    Some(heard)
}

fn mine_first(app: &A, text: &str, ai: bool, from: From) -> Option<Heard> {
    if super::by_itself(from.src) {
        return None;
    }
    if !ai {
        return handle(app, text, from);
    }
    let one = Some(text.trim()).filter(|t| !t.is_empty() && !t.contains('\n') && plainly(&app.store, t))?;
    command(app, one).map(|say| Heard { say, made: vec![], rest: String::new() })
}

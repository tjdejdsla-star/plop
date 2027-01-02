//! 예약을 다루는 말과 그 처리(server/schedule.py command, _do). AI 를 쓰지 않는다.
//! 줄 전체가 맞을 때만 알아듣는다. "식당 예약 취소 방법 알려 줘" 같은 부탁을 가로채지 않게.
use super::line::{find, has, END};
use super::row::{self, Booked, DAILY};
use super::when::say;
use super::words::{is, list};
use super::{history, run};
use crate::prelude::*;
use fancy_regex::Regex;
use std::sync::LazyLock;

/// 방금 만든 예약으로 보는 시간. "예약 취소해 줘"가 어느 것인지 고를 때 쓴다
const FRESH: f64 = 600.0;
/// "예약 다 취소"를 한 번 더 말해야 하는 시간
const SURE: f64 = 180.0;
const ALL_KEY: &str = "sched_cancel_all";

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(&$pat.replace("{N}", r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?").replace("{DROP}", DROP).replace("{END}", END)).unwrap()
        });)*
    };
}

const DROP: &str = r"(?:취소|지워|삭제|없애|빼)\s*(?:해|해서)?\s*(?:줘|주세요|줄래)?";

rx! {
    LIST = r"^예약(한|된)?\s*(거|것|일|목록|현황)?\s*(이|은|는|들)?\s*((뭐|뭐가|뭐뭐|어떤\s*게)\s*)?(있어|있지|있나|있니|보여\s*줘|보여\s*주세요|알려\s*줘|알려\s*주세요|확인|목록)?{END}";
    CANCEL_NUMBER = r"{N}(?:은|는|을|를)?\s*{DROP}{END}|^예약\s*(\d{1,6})\s*번?\s*(?:은|는|을|를)?\s*{DROP}{END}";
    CANCEL_ALL = r"^예약\s*(다|모두|전부|싹)\s*{DROP}{END}";
    CANCEL = r"^(방금\s*)?예약\s*(한\s*(거|것)\s*)?{DROP}{END}";
    PAUSE = r"{N}(?:은|는|을|를)?\s*(잠깐\s*)?(멈춰|쉬어|꺼|중지해|일시\s*정지해?)\s*(줘|주세요|둬|놔)?{END}";
    RESUME = r"{N}(?:은|는|을|를)?\s*(다시\s*)?(켜|시작해|이어|이어서\s*해|살려)\s*(줘|주세요|둬|놔)?{END}";
    RUN = r"{N}(?:은|는|을|를)?\s*지금\s*(바로\s*)?(해|돌려|실행해|시작해)\s*(줘|주세요)?{END}";
    WHY = r"{N}(?:은|는|이|가)?\s*왜\s*(?:안\s*(?:돌아|돌았|해|했|돼|됐|되|와)|멈췄|건너뛰었|건너뛰)";
    ABOUT_PLANS = r"예약|하루\s*정리|^(?:오늘\s*|새\s*)?제안";
    TOLD_PLANS = r"^(?:예약|일정에 (?:적었|추가했)어요|\d+번 예약)";
}

/// 예약 하나에 하는 것.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Cancel,
    Pause,
    Resume,
    Run,
}

impl Act {
    pub fn read(s: &str) -> Option<Act> {
        match s.split_whitespace().collect::<String>().as_str() {
            "cancel" | "취소" | "삭제" | "지우기" => Some(Act::Cancel),
            "pause" | "멈추기" | "멈춤" | "끄기" => Some(Act::Pause),
            "resume" | "켜기" | "다시켜기" => Some(Act::Resume),
            "run" | "지금하기" => Some(Act::Run),
            _ => None,
        }
    }

    /// 이 예약에 할 수 있나. 지운 것은 다시 켤 수만 있다.
    fn fits(self, b: &Booked) -> bool {
        matches!(b.status.as_str(), "on" | "paused" | "missed") || (self == Act::Resume && b.status == "cancelled")
    }
}

/// 번호로 고른 예약에 한 가지를 하고 답할 말. 그런 예약이 없으면 None.
pub fn act(app: &A, id: i64, what: Act) -> Option<String> {
    let s = &app.store;
    let b = row::one(s, id).filter(|b| what.fits(b))?;
    let name = format!("{id}번 예약({})", b.title());
    Some(match what {
        Act::Cancel => {
            row::set_status(s, &b, "cancelled", None);
            match b.event() {
                Some(e) => format!("일정({})을 지웠어요.", e.title), // 사람이 가는 약속은 예약이 아니라 일정이라고 부른다
                None => format!("{name}을 지웠어요."),
            }
        }
        Act::Pause => {
            row::set_status(s, &b, "paused", None);
            format!("{name}을 멈춰 뒀어요. \"{id}번 예약 다시 켜 줘\"라고 하면 이어 가요.")
        }
        Act::Resume => {
            row::set_status(s, &b, "on", None);
            let next = row::one(s, id).and_then(|b| b.next).map(|t| format!(" 다음은 {}.", is(&say::time(t, now()))));
            format!("{name}을 다시 켰어요.{}", next.unwrap_or_default())
        }
        Act::Run => {
            run::fire(app, &b, 0.0, true);
            if !b.rule.repeats() {
                row::finish(s, id, None); // 지금 했으니 제때에 또 하지 않는다
            }
            format!("{name}을 지금 시작했어요.")
        }
    })
}

fn done(app: &A, id: i64, what: Act) -> String {
    act(app, id, what).unwrap_or_else(|| format!("{id}번 예약은 없어요.\n{}", list(&app.store)))
}

/// 예약을 다루는 말이면 하고 답할 글.
pub fn command(app: &A, line: &str) -> Option<String> {
    let (s, t) = (&app.store, one_line(line));
    let number = |re: &Regex| find(re, &t).and_then(|c| c.get(1).or(c.get(2)).and_then(|m| m.as_str().parse::<i64>().ok()));
    if let Some(say) = crate::daily::command(app, &t) {
        return Some(say);
    }
    if let Some(id) = number(&WHY) {
        return Some(history::why(s, id).0.join(" "));
    }
    if has(&LIST, &t) {
        return Some(list(s));
    }
    if has(&CANCEL_ALL, &t) {
        return Some(cancel_all(s));
    }
    for (re, what) in [(&CANCEL_NUMBER, Act::Cancel), (&RUN, Act::Run), (&PAUSE, Act::Pause), (&RESUME, Act::Resume)] {
        if let Some(id) = number(re) {
            return Some(done(app, id, what));
        }
    }
    has(&CANCEL, &t).then(|| cancel_one(app))
}

/// 모두 지우는 것은 한 번 더 말해야 한다. 일정과 하루 정리는 둔다.
fn cancel_all(s: &Store) -> String {
    let rows: Vec<Booked> = row::live(s).into_iter().filter(|b| b.kind != DAILY && b.event().is_none()).collect();
    if rows.is_empty() {
        return "지울 예약이 없어요.".into();
    }
    let mut ids: Vec<i64> = rows.iter().map(|b| b.id).collect();
    ids.sort_unstable();
    let asked = s.get(ALL_KEY);
    if asked["ids"] != json!(ids) || now() - num(&asked["at"]) > SURE {
        s.set(ALL_KEY, json!({"ids": ids, "at": now()}));
        let names: Vec<String> = ids.iter().take(8).map(|i| format!("{i}번")).collect();
        let more = if ids.len() > 8 { " 등" } else { "" };
        return format!(
            "예약 {}개({}{more})를 모두 지울까요? 맞으면 \"예약 다 취소\"를 한 번 더 말해 주세요. 일정은 그대로 둬요.",
            ids.len(),
            names.join(", ")
        );
    }
    s.del(ALL_KEY);
    for b in &rows {
        row::set_status(s, b, "cancelled", None);
    }
    format!("예약 {}개를 모두 지웠어요. 하나를 살리려면 \"{}번 예약 다시 켜 줘\"라고 해 주세요.", ids.len(), ids[0])
}

fn cancel_one(app: &A) -> String {
    let rows: Vec<Booked> = row::live(&app.store).into_iter().filter(|b| b.kind != DAILY).collect();
    let fresh: Vec<&Booked> = rows.iter().filter(|b| now() - b.created < FRESH).collect();
    match (rows.as_slice(), fresh.as_slice()) {
        ([], _) => "지울 예약이 없어요.".into(),
        ([b], _) => done(app, b.id, Act::Cancel),
        (_, [b]) => done(app, b.id, Act::Cancel),
        _ => format!("어느 예약을 지울까요? \"3번 예약 취소\"처럼 번호로 말해 주세요.\n{}", list(&app.store)),
    }
}

/// 앞뒤를 보지 않아도 예약을 다루는 말인가. "2번 빼 줘"나 "예약 취소해 줘"는 바로 앞에서 예약 얘기를 했을 때만 그렇다.
pub fn plainly(s: &Store, line: &str) -> bool {
    let t = one_line(line);
    if has(&ABOUT_PLANS, &t) && !has(&CANCEL, &t) {
        return true;
    }
    s.one("SELECT text FROM talk WHERE role='hub' ORDER BY id DESC LIMIT 1", []).is_some_and(|r| has(&TOLD_PLANS, r.s("text")))
}

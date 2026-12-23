//! 달력에 보이는 일정(server/days.py). 붙인 에이전트가 보낸 일정과 같은 꼴이라 화면은 따로 다루지 않는다.
use super::when::Rule;
use crate::prelude::*;
use chrono::{Duration, NaiveDate};

const MOST: i64 = 62;

/// 그날의 일정. 알림이 울린 뒤에도 그날 달력에는 남는다.
fn events(s: &Store, day: &str) -> Vec<Value> {
    let mut out: Vec<(String, Value)> = s
        .q("SELECT id, rule, status FROM sched WHERE status!='cancelled' AND rule LIKE '%\"event\"%'", [])
        .iter()
        .filter_map(|r| {
            let e = Rule::read(r.s("rule")).event.filter(|e| e.day == day && !e.title.is_empty())?;
            // live: 아직 고치거나 지울 수 있는 일정
            let mut v = json!({"title": e.title, "sched": r.i("id"), "live": matches!(r.s("status"), "on" | "paused")});
            if let Some(t) = &e.time {
                v["time"] = json!(t);
            }
            Some((e.time.unwrap_or_default(), v))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, v)| v).collect()
}

/// 하루 자료(state.today)에 일정을 더한다.
pub fn dress(s: &Store, today: &mut Value) {
    let events = events(s, st(&today["day"]));
    if let Some(agents) = today["agents"].as_array_mut().filter(|_| !events.is_empty()) {
        agents.push(json!({"agent": "plop", "label": "일정", "events": events}));
    }
}

/// 여러 날 보기: GET /days?from=YYYY-MM-DD&to=YYYY-MM-DD
pub fn days(app: &A, rq: &Rq) -> Res {
    let (from, to) = (rq.q("from").unwrap_or(""), rq.q("to").unwrap_or(""));
    if [from, to].iter().any(|d| d.len() != 10 || !d.bytes().all(|b| b.is_ascii_digit() || b == b'-')) {
        return bad(400, "from 과 to 는 YYYY-MM-DD 로 적어 주세요.");
    }
    let (Ok(a), Ok(b)) = (from.parse::<NaiveDate>(), to.parse::<NaiveDate>()) else {
        return bad(400, "없는 날짜예요.");
    };
    let span = (b - a).num_days();
    if !(0..MOST).contains(&span) {
        return bad(400, format!("기간은 {MOST}일까지예요."));
    }
    let one = |n: i64| {
        let mut day = app.store.today_get(Some(&(a + Duration::days(n)).to_string()));
        dress(&app.store, &mut day);
        day
    };
    Ok(json!({"from": from, "to": to, "days": (0..=span).map(one).collect::<Vec<_>>(), "filling": false}).into())
}

//! 지금 속도면 한도에 언제 닿는지(server/pace.py). 창마다 받은 비율을 시각과 함께 이틀치 적어 두고,
//! 같은 창 안에서 최근 몇 시간 오른 빠르기로 셈한다. 다시 채워지는 때가 먼저 오면 닿지 않는 것으로 친다.
use crate::app::A;
use crate::util::*;
use chrono::{Datelike, Local, TimeZone, Timelike};
use serde_json::{json, Value};

const KEEP: f64 = 48.0 * 3600.0;
/// 이보다 짧은 기록으로는 셈하지 않는다.
const LEAST: f64 = 30.0 * 60.0;
const LOOK: f64 = 6.0 * 3600.0;

/// 닿는 때를 쉬운 한 줄로.
fn say_when(hit: f64, t: f64) -> String {
    let left = hit - t;
    if left < 3600.0 {
        return format!("이대로면 {}분 뒤에 다 써요", (left / 60.0).max(1.0) as i64);
    }
    if left < 4.0 * 3600.0 {
        return format!("이대로면 {}시간쯤 뒤에 다 써요", (left / 3600.0).round());
    }
    let at = |x: f64| Local.timestamp_opt(x as i64, 0).earliest().unwrap_or_else(Local::now);
    let (a, b) = (at(t), at(hit));
    let day = match (b.date_naive() - a.date_naive()).num_days() {
        0 => "오늘".to_string(),
        1 => "내일".to_string(),
        2 => "모레".to_string(),
        _ => format!("{}요일", ["월", "화", "수", "목", "금", "토", "일"][b.weekday().num_days_from_monday() as usize]),
    };
    let part = match b.hour() {
        0..=5 => "새벽",
        6..=10 => "아침",
        11..=16 => "낮",
        17..=20 => "저녁",
        _ => "밤",
    };
    format!("이대로면 {day} {part}에 다 써요")
}

/// 적어 둔 [때, 비율, 새로 시작하는 때] 로 100% 에 닿는 때를 셈한다.
fn eta(rows: &[Value], t: f64, pct: f64, reset: Option<f64>) -> Option<f64> {
    if pct >= 100.0 {
        return None;
    }
    let first = rows.iter().find(|r| t - num(&r[0]) <= LOOK && (reset.is_none() || r[2].is_null() || r[2].as_f64() == reset))?;
    let (t0, p0) = (num(&first[0]), num(&first[1]));
    if t - t0 < LEAST || pct <= p0 {
        return None;
    }
    let hit = t + (100.0 - pct) / ((pct - p0) / (t - t0));
    (reset.is_none_or(|r| hit < r)).then_some(hit)
}

/// 새 값을 적는다. 같은 값은 한 시간에 한 번만, 창이 새로 시작했으면 처음부터.
fn note(app: &A, key: &str, t: f64, pct: f64, reset: Option<f64>) -> Vec<Value> {
    let mut rows: Vec<Value> = app.store.get(key).as_array().into_iter().flatten().filter(|r| t - num(&r[0]) <= KEEP).cloned().collect();
    if let Some(last) = rows.last() {
        if num(&last[1]) == pct && last[2].as_f64() == reset && t - num(&last[0]) < 3600.0 {
            return rows;
        }
        if last[2].is_number() && reset.is_some() && last[2].as_f64() != reset {
            rows.clear();
        }
    }
    rows.push(json!([t, pct, reset]));
    app.store.set(key, json!(rows));
    rows
}

/// 창마다 hit(닿는 때)와 hitSay 를, AI 마다 say(가장 먼저 닿는 창)를 붙이고, 모두 가운데 가장 먼저 닿는 것을 준다.
pub fn decorate(app: &A, plans: &mut [Value]) -> Value {
    let t = now();
    let mut first: Option<(f64, Value)> = None;
    for d in plans {
        let (ai, name) = (d["ai"].clone(), d["name"].clone());
        let mut best: Option<(f64, String)> = None;
        for w in d["windows"].as_array_mut().into_iter().flatten() {
            let (pct, reset) = (num(&w["pct"]), w["reset"].as_str().and_then(from_iso));
            let key = format!("pace:{}:{}:{}", st(&ai), st(&w["name"]), st(&w["group"]));
            let rows = note(app, &key, t, pct, reset);
            let Some(hit) = eta(&rows, t, pct, reset) else { continue };
            let say = say_when(hit, t);
            w["hit"] = json!(iso(hit));
            w["hitSay"] = json!(say);
            if first.as_ref().is_none_or(|(at, _)| hit < *at) {
                first = Some((hit, json!({"ai": ai, "name": name, "window": w["name"], "at": iso(hit), "say": say})));
            }
            if best.as_ref().is_none_or(|(at, _)| hit < *at) {
                best = Some((hit, say));
            }
        }
        if let Some((_, say)) = best {
            d["say"] = json!(say);
        }
    }
    first.map(|(_, v)| v).unwrap_or_default()
}

/// 화면에 주는 때: 2026-12-08T15:29+09:00
pub fn iso(at: f64) -> String {
    fmt("%Y-%m-%dT%H:%M%:z", at)
}

fn from_iso(s: &str) -> Option<f64> {
    chrono::DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M%:z").ok().map(|t| t.timestamp() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pace_tells_when_it_runs_out() {
        let t = 1_000_000.0;
        let rows = [json!([t - 3600.0, 40, null]), json!([t, 60, null])];
        assert_eq!(eta(&rows, t, 60.0, None), Some(t + 7200.0));
        assert_eq!(eta(&rows, t, 60.0, Some(t + 3600.0)), None);
        assert_eq!(eta(&rows[1..], t, 60.0, None), None);
        assert_eq!(say_when(t + 7200.0, t), "이대로면 2시간쯤 뒤에 다 써요");
    }

    #[test]
    fn a_time_goes_out_and_comes_back() {
        let at = (now() / 60.0).floor() * 60.0;
        assert_eq!(from_iso(&iso(at)), Some(at));
    }
}

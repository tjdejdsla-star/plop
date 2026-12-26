//! 결과 하나가 나오기까지 쓴 시간과 양(server/cardinfo.py). 같은 일에 이어 시키면 결과가 여러 번 나오므로 그 차례의 몫만 센다.
use crate::engines::{self, Auth};
use crate::store::{Row, Store};
use crate::threads::rounds::{family_runs, spent_sec};
use crate::threads::text::duration;
use crate::usage::limits;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::HashMap;

/// 이 결과(until)와 앞 결과(since) 사이에 그 일과 딸린 미션이 쓴 것. 돌린 기록이 없으면 None.
pub fn between(s: &Store, job: i64, since: f64, until: f64) -> Option<Value> {
    let runs = family_runs(s, job, since, until);
    if runs.is_empty() {
        return None;
    }
    let mut cost: Vec<(&str, f64)> = vec![];
    for r in &runs {
        let name = r.os("engine").unwrap_or("claude");
        match cost.iter_mut().find(|c| c.0 == name) {
            Some(c) => c.1 += r.f("cost"),
            None => cost.push((name, r.f("cost"))),
        }
    }
    Some(say(s, spent_sec(&runs), &cost))
}

/// 하는 중인 일이 이번에 시작한 뒤로 지금까지 쓴 것. 양은 끝나야 알 수 있어 시간만 말한다.
pub fn so_far(s: &Store, j: &Row) -> Option<Value> {
    let started = j.of("started").filter(|_| j.s("status") == "running")?;
    let mut out = say(s, now() - started, &[(j.os("engine").unwrap_or("claude"), 0.0)]);
    out["so_far"] = json!(true);
    out["text"] = json!(format!("지금까지 {}", st(&out["text"])));
    Some(out)
}

/// 구독 AI 의 cost 는 실제로 내는 돈이 아니라서, 종량제 열쇠로 낸 것만 돈으로 말한다.
fn say(s: &Store, sec: f64, by: &[(&str, f64)]) -> Value {
    let time = duration(sec);
    let (mut who, mut money, mut held) = (vec![], 0.0, 0.0);
    for (name, cost) in by {
        let e = engines::get(name);
        let label = e.as_ref().map_or(name.to_string(), |e| e.label());
        if !who.contains(&label) {
            who.push(label);
        }
        match e.map(|e| e.auth()) {
            Some(Auth::Key) => money += cost,
            Some(Auth::Subscription) if *name == "claude" => held += cost,
            _ => {}
        }
    }
    let cost: f64 = by.iter().map(|b| b.1).sum();
    let mut out = json!({"sec": sec as i64, "time": time, "cost": cents(cost), "who": who});
    let mut text = vec![time];
    for kind in ["five", "week"] {
        if let Some(pct) = limits::share(s, kind, held) {
            out[kind] = json!(pct);
        }
    }
    if let Some(pct) = out["five"].as_f64() {
        text.push(format!("5시간 한도 {}", if pct < 1.0 { "1% 안쪽".into() } else { format!("약 {}%", pct.round()) }));
    }
    if money > 0.0 {
        out["money"] = json!(cents(money));
        text.push(format!("종량제 {}", if money < 0.01 { "$0.01 안쪽".into() } else { format!("${money:.2}") }));
    }
    out["text"] = json!(text.join(" · "));
    out
}

fn cents(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

/// 일마다 결과가 나온 때(새것부터).
pub fn ends(s: &Store, ids: &str) -> HashMap<i64, Vec<f64>> {
    let mut out: HashMap<i64, Vec<f64>> = HashMap::new();
    for r in s.q(&format!("SELECT job_id, at FROM done WHERE job_id IN ({ids}) ORDER BY at DESC, id DESC"), []) {
        out.entry(r.i("job_id")).or_default().push(r.f("at"));
    }
    out
}

/// n 번째 결과(0 이 새것)가 나온 차례의 처음과 끝.
pub fn window(ends: &[f64], n: usize) -> Option<(f64, f64)> {
    Some((ends.get(n + 1).copied().unwrap_or(0.0), *ends.get(n)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn each_result_counts_only_its_own_round() {
        let s = memory_store();
        let run = |job: i64, end: f64, ms: i64, cost: f64| {
            s.x("INSERT INTO runs(job_id,kind,engine,started,finished,duration_ms,cost) VALUES(?,'work','claude',0,?,?,?)", (job, end, ms, cost));
        };
        s.x("INSERT INTO jobs(id,title,status) VALUES(1,'큰일','done')", []);
        s.x("INSERT INTO jobs(id,parent,title,status) VALUES(2,1,'미션','done')", []);
        run(1, 100.0, 90_000, 0.1);
        run(2, 150.0, 90_000, 0.2);
        run(1, 300.0, 20_000, 0.3);
        for at in [200.0, 310.0] {
            s.x("INSERT INTO done(job_id,title,at) VALUES(1,'큰일',?)", [at]);
        }
        let ends = ends(&s, "1").remove(&1).unwrap();
        let (since, until) = window(&ends, 1).unwrap();
        let first = between(&s, 1, since, until).unwrap();
        assert_eq!((&first["sec"], &first["time"], &first["cost"]), (&json!(180), &json!("3분"), &json!(0.3)));
        let (since, until) = window(&ends, 0).unwrap();
        assert_eq!(between(&s, 1, since, until).unwrap()["text"], "1분 안쪽");
        assert!(between(&s, 9, 0.0, 999.0).is_none() && window(&ends, 2).is_none());
    }

    #[test]
    fn a_running_job_says_how_long_so_far() {
        let (s, mut j) = (memory_store(), Row::default());
        j.set("status", "running");
        assert!(so_far(&s, &j).is_none());
        j.set("started", now() - 300.0);
        assert_eq!(so_far(&s, &j).unwrap()["text"], "지금까지 5분");
    }
}

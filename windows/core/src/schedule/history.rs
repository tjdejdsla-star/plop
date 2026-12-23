//! 차례마다 한 일과, 예약이 왜 안 도는지(server/schedule.py runs, cost_of, why_not).
use super::row::{self, Booked, Follow};
use super::when::say;
use super::words::is;
use crate::prelude::*;
use rusqlite::params_from_iter;

/// 예약마다 남기는 차례 수
const KEEP: usize = 50;

pub fn key(id: i64) -> String {
    format!("sched_runs:{id}")
}

/// 한 차례를 기록한다. made 는 그 차례에 생긴 것. 건너뛴 차례면 skipped.
pub fn log(s: &Store, id: i64, note: &str, made: &Value, manual: bool, skipped: bool) {
    let mut items: Vec<Value> = s.get(&key(id)).as_array().cloned().unwrap_or_default();
    let mut it = json!({"at": now() as i64, "jobs": row::jobs(made), "note": note, "manual": manual});
    if let Some(reply) = made["talk"].as_i64() {
        it["talk"] = json!(reply);
    }
    if skipped {
        it["skipped"] = json!(true);
    }
    items.push(it);
    let from = items.len().saturating_sub(KEEP);
    s.set(&key(id), json!(items[from..]));
}

/// 대화가 뒤늦게 맡긴 일을 그 차례에 적는다.
pub fn tie(s: &Store, id: i64, reply: i64, jobs: &[i64]) {
    let mut items: Vec<Value> = s.get(&key(id)).as_array().cloned().unwrap_or_default();
    items.iter_mut().filter(|it| it["talk"] == reply).for_each(|it| it["jobs"] = json!(jobs));
    s.set(&key(id), json!(items));
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

fn jobs_of(it: &Value) -> Vec<i64> {
    if it["skipped"] == true {
        return vec![];
    }
    row::jobs(it)
}

fn jobs(s: &Store, ids: &[i64]) -> Vec<Value> {
    let sql = format!("SELECT id, status, title FROM jobs WHERE id IN ({}) ORDER BY id", marks(ids.len()));
    s.q(&sql, params_from_iter(ids)).iter().map(|r| json!({"id": r.i("id"), "status": r.s("status"), "title": r.s("title")})).collect()
}

fn stopped(j: &Value) -> bool {
    matches!(st(&j["status"]), "failed" | "canceled")
}

/// 차례마다 한 일(최근 것 먼저). 화면이 눌러서 열 수 있게 그 일의 스레드도 싣는다.
pub fn list(s: &Store, b: &Booked) -> Value {
    let items: Vec<Value> = s.get(&key(b.id)).as_array().cloned().unwrap_or_default();
    let runs: Vec<Value> = items
        .iter()
        .rev()
        .map(|it| {
            let js = jobs(s, &jobs_of(it));
            let mut d = it.clone();
            d["ok"] = json!(!js.is_empty() && js.iter().all(|j| j["status"] == "done"));
            d["failed"] = json!(js.iter().any(stopped));
            if let Some(first) = js.first() {
                d["title"] = first["title"].clone();
                d["thread"] = json!(crate::threads::of(s, "job", int(&first["id"])));
            }
            d
        })
        .collect();
    let mut out = json!({"id": b.id, "runs": runs, "count": runs.len()});
    more(b, &mut out);
    out
}

/// 덧칸을 답에 싣는다.
pub fn more(b: &Booked, out: &mut Value) {
    if let Some(n) = b.more.max_runs {
        out["max_runs"] = json!(n);
        out["left"] = json!((n - b.runs).max(0));
    }
    if let Some(t) = b.more.until {
        out["until"] = json!(fmt("%Y-%m-%dT%H:%M:%S", t));
    }
    if let Some(f) = b.more.follow {
        out["thread"] = json!(b.more.thread());
        out["thread_mode"] = json!(if matches!(f, Follow::First(_)) { "first" } else { "fixed" });
    }
}

/// 잘 되고 있나와 한 번에 드는 양(최근 다섯 차례의 평균).
pub fn health(s: &Store, id: i64) -> Map<String, Value> {
    let mut out = Map::new();
    let items: Vec<Value> = s.get(&key(id)).as_array().cloned().unwrap_or_default();
    let Some(last) = items.last() else { return out };
    let ids = jobs_of(last);
    if last["skipped"] == true {
        out.insert("health".into(), json!("skipped"));
    } else if !ids.is_empty() {
        let js = jobs(s, &ids);
        let how = match () {
            _ if js.iter().any(stopped) => "failed",
            _ if !js.is_empty() && js.iter().all(|j| j["status"] == "done") => "ok",
            _ => "running",
        };
        out.insert("health".into(), json!(how));
    }
    let ran: Vec<Vec<i64>> = items.iter().map(jobs_of).filter(|j| !j.is_empty()).collect();
    let spent: Vec<i64> = ran.iter().rev().take(5).map(|ids| tokens(s, ids)).filter(|t| *t > 0).collect();
    if !spent.is_empty() {
        let mean = spent.iter().sum::<i64>() / spent.len() as i64;
        out.insert("cost".into(), json!({"tokens": mean, "runs": spent.len(), "say": format!("한 번에 약 {} 토큰 써요", amount(mean))}));
    }
    out
}

fn tokens(s: &Store, ids: &[i64]) -> i64 {
    let m = marks(ids.len());
    let sql = format!(
        "SELECT COALESCE(SUM(input_tokens+output_tokens),0) t FROM runs WHERE job_id IN ({m}) OR job_id IN (SELECT id FROM jobs WHERE parent IN ({m}))"
    );
    s.one(&sql, params_from_iter(ids.iter().chain(ids))).map_or(0, |r| r.i("t"))
}

/// 12345 → "1.2만"
fn amount(n: i64) -> String {
    if n < 10_000 {
        return n.to_string();
    }
    let t = format!("{:.1}만", n as f64 / 10_000.0);
    t.replace(".0만", "만")
}

/// 앞 차례의 일이 아직 안 끝났나.
pub fn running(s: &Store, b: &Booked) -> bool {
    let ids = b.jobs();
    let sql = format!("SELECT COUNT(*) FROM jobs WHERE id IN ({}) AND status IN ('planning','queued','running')", marks(ids.len()));
    !ids.is_empty() && s.n(&sql, params_from_iter(&ids)) > 0
}

fn asking(s: &Store, b: &Booked) -> bool {
    let ids = b.jobs();
    let m = marks(ids.len());
    let sql = format!("SELECT COUNT(*) FROM asks a JOIN jobs j ON j.id=a.job_id WHERE a.status='pending' AND (a.job_id IN ({m}) OR j.parent IN ({m}))");
    !ids.is_empty() && s.n(&sql, params_from_iter(ids.iter().chain(&ids))) > 0
}

/// 이 예약이 왜 안 도는지, 또는 잘 도는지 → (까닭들, 그 예약).
pub fn why(s: &Store, id: i64) -> (Vec<String>, Option<Booked>) {
    let Some(b) = row::one(s, id) else { return (vec![format!("{id}번 예약은 없어요.")], None) };
    let at = now();
    let mut out: Vec<String> = vec![];
    match b.status.as_str() {
        "paused" => out.push("멈춰 둔 예약이에요. 다시 켜면 이어 가요.".into()),
        "cancelled" => out.push("지운 예약이에요.".into()),
        "missed" => out.push(pc!("PC 가 꺼져 있어 때를 놓쳐서 '지금 할까요?'라고 물어 둔 채예요.").into()),
        "done" => out.push(match (b.more.max_runs, b.more.until) {
            (Some(n), _) if b.runs >= n => format!("정한 {n}번을 다 해서 끝났어요."),
            (_, Some(t)) if at > t => "정한 때가 지나 끝났어요.".into(),
            _ if b.rule.repeats() => "끝난 예약이에요.".into(),
            _ => "한 번짜리라 이미 했어요.".into(),
        }),
        _ => {}
    }
    if truthy(&s.get("paused")) {
        out.push("plop 일꾼이 멈춰 있어 일이 시작되지 않아요.".into());
    }
    if running(s, &b) {
        out.push("앞 차례의 일이 아직 안 끝났어요.".into());
        if asking(s, &b) {
            out.push("그 일이 물음에 답을 기다리고 있어요.".into());
        }
    }
    if ["건너", "알리지 않음"].iter().any(|w| b.note.contains(w)) {
        out.push(format!("지난 차례: {}.", b.note));
    }
    if let Some(next) = b.next.filter(|_| b.status == "on") {
        let fine = if out.is_empty() { "잘 켜져 있어요. " } else { "" };
        out.push(format!("{fine}다음 차례는 {}.", is(&say::time(next, at))));
    }
    (out, Some(b))
}

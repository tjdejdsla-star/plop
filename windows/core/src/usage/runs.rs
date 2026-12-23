//! plop 이 시킨 실행의 셈(runs 표): 오늘과 이번 주에 AI 마다 얼마나 썼는지, 자세한 기록 화면.
use crate::app::A;
use crate::util::*;
use serde_json::{json, Map, Value};

const DAY: f64 = 86400.0;
const TOTALS: &str = "COUNT(*) runs,
    COALESCE(SUM(input_tokens),0) input_tokens, COALESCE(SUM(output_tokens),0) output_tokens,
    COALESCE(SUM(cache_read),0) cache_read_tokens, COALESCE(SUM(cache_write),0) cache_write_tokens,
    COALESCE(SUM(duration_ms),0) duration_ms, ROUND(COALESCE(SUM(cost),0),4) cost_usd_equiv, COALESCE(SUM(gemini),0) gemini";

/// 그때부터 AI 마다 쓴 몫: {이름: {runs, tokens}}
pub fn by_engine(app: &A, since: f64) -> Map<String, Value> {
    let sql = "SELECT engine, COUNT(*) n, COALESCE(SUM(input_tokens+output_tokens),0) t FROM runs WHERE started>=? AND engine IS NOT NULL GROUP BY engine";
    app.store.q(sql, [since]).iter().map(|r| (r.s("engine").to_string(), json!({"runs": r.i("n"), "tokens": r.i("t")}))).collect()
}

/// Claude 말고 다른 AI 가 대신 한 몫.
pub fn saved(by: &Map<String, Value>) -> Value {
    let sum = |k: &str| -> i64 { by.iter().filter(|(n, _)| *n != "claude").map(|(_, v)| int(&v[k])).sum() };
    json!({"runs": sum("runs"), "tokens": sum("tokens")})
}

/// 그때부터 한 AI 가 쓴 (토큰, 금액).
pub fn spent(app: &A, engine: &str, since: f64) -> (i64, f64) {
    let sql = "SELECT COALESCE(SUM(input_tokens+output_tokens),0) t, COALESCE(SUM(cost),0) c FROM runs WHERE engine=? AND started>=?";
    app.store.one(sql, rusqlite::params![engine, since]).map(|r| (r.i("t"), r.f("c"))).unwrap_or_default()
}

pub fn gemini_calls(app: &A, since: f64) -> i64 {
    app.store.n("SELECT COALESCE(SUM(gemini),0) FROM runs WHERE started>=?", [since])
}

/// 이번 주 맡긴 일 수와 AI 가 일한 시간. 나눠 돈 하위 일, 대화의 답, 취소한 일은 세지 않는다.
pub fn mine(app: &A, since: f64) -> Value {
    let jobs = app.store.n("SELECT COUNT(*) FROM jobs WHERE created>=? AND parent IS NULL AND status!='canceled' AND COALESCE(kind,'')!='quick'", [since]);
    let took = "SELECT CAST(COALESCE(SUM(CASE WHEN duration_ms>0 THEN duration_ms/1000.0
                WHEN finished>started THEN MIN(finished-started, 21600) ELSE 0 END),0) AS INTEGER) FROM runs WHERE started>=?";
    let secs = app.store.n(took, [since]);
    if jobs == 0 && secs == 0 {
        return json!({"jobs": 0, "secs": 0, "say": "이번 주 맡긴 일은 아직 없어요"});
    }
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    let took = if h > 0 { format!("{h}시간 {m}분") } else { format!("{}분", m.max(1)) };
    json!({"jobs": jobs, "secs": secs, "say": format!("이번 주 맡긴 일 {jobs}개 · AI 가 일한 시간 {took}")})
}

/// 그동안 쓴 양을 날마다, 모델마다, 프로젝트마다 더한 것(GET /usage/report, server/aiops.py). 나눠 돈 일은 나누기 앞의 일 하나로 센다.
pub fn report(app: &A, days: i64) -> Value {
    let since = now() - DAY * days as f64;
    let sums =
        "COUNT(*) runs, COALESCE(SUM(COALESCE(r.input_tokens,0)+COALESCE(r.output_tokens,0)+COALESCE(r.cache_read,0)+COALESCE(r.cache_write,0)),0) tokens, \
                ROUND(COALESCE(SUM(r.cost),0),4) cost";
    let by = |more: &str, from: &str, order: &str| -> Vec<Value> {
        let sql = format!("SELECT {sums}{more} FROM runs r {from} WHERE r.started>=? {order}");
        app.store.q(&sql, [since]).into_iter().map(|r| Value::Object(r.0)).collect()
    };
    let project = "LEFT JOIN jobs j ON j.id=r.job_id LEFT JOIN thread_items i ON i.kind='job' AND i.ref=COALESCE(j.parent, r.job_id) LEFT JOIN threads t ON t.id=i.thread";
    json!({
        "days": days, "total": by("", "", "").pop(),
        "by_day": by(", strftime('%Y-%m-%d', r.started, 'unixepoch', 'localtime') day", "", "GROUP BY day ORDER BY day"),
        "by_model": by(", COALESCE(NULLIF(r.engine,''),'?') engine, COALESCE(NULLIF(r.model,''),'(기본)') model", "", "GROUP BY 4,5 ORDER BY tokens DESC"),
        "by_project": by(
            ", COALESCE(NULLIF(t.project,''),'(프로젝트 없음)') project, COUNT(DISTINCT COALESCE(j.parent, r.job_id)) jobs",
            project,
            "GROUP BY 4 ORDER BY tokens DESC",
        ),
    })
}

/// 날마다, 일마다, AI 마다의 기록(GET /usage/detail). 비어 있는 날도 한 줄을 준다.
pub fn detail(app: &A, days: i64) -> Value {
    let start = midnight(now()) - DAY * (days - 1) as f64;
    let rows = |sql: String, since: f64| -> Vec<Value> { app.store.q(&sql, [since]).into_iter().map(|r| Value::Object(r.0)).collect() };
    let daily = app.store.q(
        &format!("SELECT CAST((started - ?1) / 86400 AS INTEGER) day_index, {TOTALS} FROM runs WHERE started >= ?1 AND started < ?2 GROUP BY day_index"),
        [start, start + DAY * days as f64],
    );
    let days: Vec<Value> = (0..days)
        .map(|i| {
            let mut d = match daily.iter().find(|r| r.i("day_index") == i) {
                Some(r) => Value::Object(r.0.iter().filter(|(k, _)| *k != "day_index").map(|(k, v)| (k.clone(), v.clone())).collect()),
                None => json!({"runs": 0, "input_tokens": 0, "output_tokens": 0, "cache_read_tokens": 0, "cache_write_tokens": 0,
                               "duration_ms": 0, "cost_usd_equiv": 0.0, "gemini": 0}),
            };
            d["date"] = json!(day(start + DAY * i as f64 + DAY / 2.0));
            d
        })
        .collect();
    let top = "SELECT r.job_id, j.title, COALESCE(SUM(r.output_tokens),0) output_tokens, COALESCE(SUM(r.input_tokens),0) input_tokens,
        ROUND(COALESCE(SUM(r.cost),0),4) cost_usd_equiv, COALESCE(SUM(r.duration_ms),0) duration_ms
        FROM runs r LEFT JOIN jobs j ON j.id=r.job_id WHERE r.started>=? AND r.job_id IS NOT NULL GROUP BY r.job_id ORDER BY output_tokens DESC LIMIT 20";
    let by = format!("SELECT COALESCE(engine,'claude') engine, COALESCE(model,'') model, kind, {TOTALS} FROM runs WHERE started>=? GROUP BY 1,2,3 ORDER BY output_tokens DESC");
    json!({
        "days": days, "totals": rows(format!("SELECT {TOTALS} FROM runs WHERE started>=?"), start).pop(), "top_jobs": rows(top.into(), start),
        "by_engine": rows(by, start), "limit_last_seen": app.store.get("limit_raw"),
    })
}

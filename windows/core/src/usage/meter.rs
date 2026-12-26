//! 일 하나와 하루에 쓴 양(server/otel.py). plop 이 시킨 실행(runs 표)과 허락 카드(asks 표)에서 센다.
//! AI 마다의 실행이 이미 적혀 있으므로 따로 받아 적는 것이 없다.
use crate::prelude::*;

/// 여러 일을 볼 때 많이 쓴 일을 이만큼 보인다.
const TOP: usize = 8;

pub(super) fn routes(r: &mut Router) {
    r.get("/jobs/{n}/meter", |app, rq| {
        let Some(j) = app.store.job(rq.n(0)) else { return bad(404, "그 일을 찾지 못했어요.") };
        Ok(json!({"job": j.i("id"), "meter": job(&app.store, j.i("id")), "collector": {"on": true}}).into())
    });
    r.get("/usage/meter", window);
}

/// 일 하나가 쓴 양. 나눠 돈 하위 일의 몫까지 센다. 아직 돈 적이 없으면 None.
pub fn job(s: &Store, id: i64) -> Option<Value> {
    let ids: Vec<String> = std::iter::once(id).chain(s.children(id).iter().map(|k| k.i("id"))).map(|i| i.to_string()).collect();
    let of = format!("job_id IN ({})", ids.join(","));
    count(s, &of, &of)
}

fn window(app: &A, rq: &Rq) -> Res {
    let hours = match rq.q("hours").or(rq.q("h")).map(str::parse::<f64>) {
        None => 24.0,
        Some(Ok(h)) if h.is_finite() => h.clamp(1.0, 720.0),
        Some(_) => return bad(400, "hours 는 숫자여야 해요."),
    };
    let since = now() - hours * 3600.0;
    let mut m = since_when(&app.store, since).unwrap_or_else(|| json!({"cost": 0.0, "calls": 0, "lines": [], "say": ""}));
    let top = "SELECT r.job_id id, ROUND(COALESCE(SUM(r.cost),0),4) cost, SUM(MAX(COALESCE(r.turns,0),1)) calls, COALESCE(j.title,'') title
               FROM runs r LEFT JOIN jobs j ON j.id=r.job_id WHERE r.started>=? AND r.job_id IS NOT NULL GROUP BY r.job_id ORDER BY cost DESC, calls DESC";
    let jobs = app.store.q(top, [since]);
    let part = json!({"hours": hours, "since": since, "jobs": jobs.len(), "collector": {"on": true},
                      "top": jobs.into_iter().take(TOP).map(|r| Value::Object(r.0)).collect::<Vec<_>>()});
    for (k, v) in part.as_object().into_iter().flatten() {
        m[k] = v.clone();
    }
    Ok(json!({"meter": m}).into())
}

/// 오늘 쓴 양 한 줄(state.usage.meter). 오늘 돈 것이 없으면 None.
pub(super) fn today(s: &Store) -> Option<Value> {
    let since = midnight(now());
    let m = since_when(s, since)?;
    let jobs = s.n("SELECT COUNT(DISTINCT job_id) FROM runs WHERE started>=?", [since]);
    let calls = format!("요청 {}번", m["calls"]);
    let sub = if jobs > 0 { format!("일 {jobs}개 · {calls}") } else { calls };
    let asked = int(&m["asks"]["plop"]) + int(&m["asks"]["denied"]);
    Some(
        json!({"cost": m["cost"], "calls": m["calls"], "jobs": jobs, "asked": asked, "denied": m["asks"]["denied"], "errors": m["errors"], "since": since, "sub": sub}),
    )
}

fn since_when(s: &Store, since: f64) -> Option<Value> {
    // 답한 때는 물은 때보다 늦다. 색인(status, decided)으로 요즘 것만 본다. 카드가 몇만 장 쌓인다
    count(s, &format!("started>={since}"), &format!("created>={since} AND decided>={since}"))
}

/// 고른 실행(runs)과 고른 허락 카드(asks)를 센다. 두 조건에는 수만 들어온다. 사람이 멈춘 것은 오류가 아니다.
fn count(s: &Store, runs: &str, asks: &str) -> Option<Value> {
    let sums = "SUM(MAX(COALESCE(turns,0),1)) calls, ROUND(COALESCE(SUM(cost),0),4) cost";
    let all = s.one(
        &format!(
            "SELECT COUNT(*) n, {sums}, COALESCE(SUM(input_tokens),0) tin, COALESCE(SUM(output_tokens),0) tout, COALESCE(SUM(cache_read),0) tcr,
             COALESCE(SUM(cache_write),0) tcw, COALESCE(SUM(duration_ms),0) ms, SUM(ok=0 AND fail IS NOT 'stopped') errors, MIN(started) first, MAX(finished) last FROM runs WHERE {runs}"
        ),
        [],
    )?;
    if all.i("n") == 0 {
        return None;
    }
    let by = |name: &str, what: &str| -> Vec<Value> {
        let sql = format!("SELECT {what} {name}, {sums} FROM runs WHERE {runs} GROUP BY 1 ORDER BY cost DESC, calls DESC");
        s.q(&sql, []).into_iter().map(|r| Value::Object(r.0)).collect()
    };
    let cards = |status: &str| s.n(&format!("SELECT COUNT(*) FROM asks WHERE {asks} AND status=?"), [status]);
    let mut m = json!({
        "cost": all.f("cost"), "calls": all.i("calls"), "api_ms": all.i("ms"), "errors": all.i("errors"),
        "tokens": {"in": all.i("tin"), "out": all.i("tout"), "cache_read": all.i("tcr"), "cache_write": all.i("tcw")},
        "models": by("model", "COALESCE(NULLIF(model,''), engine, '?')"), "roles": by("role", "COALESCE(kind,'?')"),
        "asks": {"plop": cards("allowed"), "denied": cards("denied")}, "first": all.v("first"), "last": all.v("last"),
    });
    let lines = lines(&m);
    m["say"] = json!(lines[0]);
    m["lines"] = json!(lines);
    Some(m)
}

/// 화면에 그대로 보일 짧은 줄.
fn lines(m: &Value) -> Vec<String> {
    let t = |k: &str| int(&m["tokens"][k]);
    let total = t("in") + t("out") + t("cache_read") + t("cache_write");
    let mut out = vec![format!("${:.2}어치 · 요청 {}번 · 토큰 {}", num(&m["cost"]), m["calls"], tokens(total))];
    if total > 0 {
        out.push(format!("새로 읽음 {} · 다시 읽음 {} · 씀 {}", tokens(t("in") + t("cache_write")), tokens(t("cache_read")), tokens(t("out"))));
    }
    let models = m["models"].as_array().into_iter().flatten().take(3);
    let models: Vec<String> = models.map(|x| format!("{} {}번 ${:.2}", model(st(&x["model"])), x["calls"], num(&x["cost"]))).collect();
    out.push(format!("모델 {}", models.join(", ")));
    let (yes, no) = (int(&m["asks"]["plop"]), int(&m["asks"]["denied"]));
    if yes + no > 0 {
        out.push(format!("물어본 허락 {}번 · 거절 {no}번", yes + no));
    }
    let took = format!("AI 응답 {}", took(int(&m["api_ms"])));
    out.push(match int(&m["errors"]) {
        0 => took,
        n => format!("오류 {n}번 · {took}"),
    });
    out
}

/// 12000 → 1.2만, 9500 → 9,500
fn tokens(n: i64) -> String {
    if n >= 10_000 {
        return format!("{}만", (n as f64 / 1000.0).round() / 10.0);
    }
    if n >= 1000 {
        return format!("{},{:03}", n / 1000, n % 1000);
    }
    n.to_string()
}

fn took(ms: i64) -> String {
    let s = ms as f64 / 1000.0;
    match s {
        s if s >= 60.0 => format!("{}분 {}초", ms / 60_000, ms % 60_000 / 1000),
        s if s < 10.0 => format!("{s:.1}초"),
        s => format!("{s:.0}초"),
    }
}

/// claude-opus-4-1 → Opus. 모르는 것은 받은 이름 그대로.
fn model(name: &str) -> String {
    let low = name.to_lowercase();
    let known = ["Fable", "Opus", "Sonnet", "Haiku"].into_iter().find(|k| low.contains(&k.to_lowercase()));
    known.map_or_else(|| name.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::{Fail, Outcome};
    use crate::store::{NewAsk, NewJob};
    use crate::testing::{without_english, Plop};

    fn plop() -> (Plop, i64) {
        let p = Plop::new();
        let s = p.store();
        let id = s.add_job(NewJob { title: "표 만들기".into(), raw: "표".into(), ..Default::default() });
        let kid = s.add_job(NewJob { title: "표 세기".into(), raw: "표".into(), parent: Some(id), ..Default::default() });
        let run = |job: Option<i64>, model: &str, turns: i64, cost: f64, ok: bool| {
            let used = json!({"input_tokens": 1200, "output_tokens": 300, "cache_read": 9000, "cache_write": 0, "cost": cost, "duration_ms": 4200, "turns": turns, "ok": ok});
            s.add_run(job, if job.is_some() { "exec" } else { "talk" }, now() - 5.0, &used, Some("claude"), Some(model));
        };
        run(Some(id), "claude-opus-5-6", 3, 0.5, true);
        run(Some(kid), "claude-haiku-5-5", 0, 0.01, false);
        run(None, "gpt-x", 1, 0.0, true);
        let ask = s.add_ask(NewAsk { job: Some(id), title: "해도 될까요?".into(), ..Default::default() });
        s.decide(ask, true, None);
        (p, id)
    }

    #[test]
    fn a_job_counts_what_its_parts_used() {
        let (p, id) = plop();
        let m = &p.call("GET", &format!("/jobs/{id}/meter"), Value::Null).unwrap()["meter"];
        assert_eq!((&m["cost"], &m["calls"], &m["errors"], &m["asks"]["plop"]), (&json!(0.51), &json!(4), &json!(1), &json!(1)));
        assert_eq!(
            m["lines"],
            json!([
                "$0.51어치 · 요청 4번 · 토큰 2.1만",
                "새로 읽음 2,400 · 다시 읽음 1.8만 · 씀 600",
                "모델 Opus 3번 $0.50, Haiku 1번 $0.01",
                "물어본 허락 1번 · 거절 0번",
                "오류 1번 · AI 응답 8.4초"
            ])
        );
        assert_eq!(p.call("GET", &format!("/jobs/{id}"), Value::Null).unwrap()["job"]["meter"]["say"], m["say"]);
        assert_eq!(p.call("GET", "/jobs/999/meter", Value::Null), Err(404));
    }

    #[test]
    fn a_run_stopped_by_the_person_is_not_an_error() {
        let (p, id) = plop();
        for why in [Fail::Stopped, Fail::Limit] {
            let used = Outcome::failed(why, "").spent(now());
            p.store().add_run(Some(id), "work", now(), &used, Some("claude"), None);
        }
        assert_eq!(job(p.store(), id).unwrap()["errors"], 2, "하나는 앞서 틀린 것, 하나는 한도");
    }

    #[test]
    fn today_and_any_window_are_summed() {
        let (p, id) = plop();
        let day = today(p.store()).unwrap();
        assert_eq!((&day["sub"], &day["calls"], &day["asked"]), (&json!("일 2개 · 요청 5번"), &json!(5), &json!(1)));
        let m = &p.call("GET", "/usage/meter?hours=2", Value::Null).unwrap()["meter"];
        assert_eq!((&m["jobs"], &m["top"][0]["id"], &m["top"][0]["title"], &m["hours"]), (&json!(2), &json!(id), &json!("표 만들기"), &json!(2.0)));
        assert_eq!(p.call("GET", "/usage/meter?hours=두", Value::Null), Err(400));
        let empty = Plop::new();
        assert!(today(empty.store()).is_none());
        assert_eq!(empty.call("GET", "/usage/meter", Value::Null).unwrap()["meter"]["calls"], 0);
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!([999, 9500, 12_000, 1_234_567].map(tokens), ["999", "9,500", "1.2만", "123.5만"]);
        assert_eq!([900, 42_000, 125_000].map(took), ["0.9초", "42초", "2분 5초"]);
    }

    #[test]
    fn what_people_see_has_english() {
        let (p, id) = plop();
        let said = job(p.store(), id).unwrap()["lines"].as_array().unwrap().iter().map(|l| st(l).to_string()).collect::<Vec<_>>();
        let day = st(&today(p.store()).unwrap()["sub"]).to_string();
        assert_eq!(without_english(said.into_iter().chain([day, "요청 1번".into(), "AI 응답 2분 5초".into(), "hours 는 숫자여야 해요.".into()])), [""; 0]);
    }
}

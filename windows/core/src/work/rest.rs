//! 한도에 닿은 AI 와 그 일을 풀릴 때까지 쉬게 한다(server/worker.py 의 _cool·_rest, engines/base.py 의 한도 글 읽기).
//! 다시 켜도 잊지 않게 kv 에 적는다: engine_cool{AI: 풀리는 때}, limit_rest{일: {until, want, followup}}.
use crate::app::A;
use crate::store::{Row, Store};
use crate::util::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

/// 풀리는 때를 모를 때 쉬는 시간과, 충전 잔액이 없을 때 쉬는 시간(초)
const UNKNOWN: f64 = 15.0 * 60.0;
const NO_CREDIT: f64 = 6.0 * 3600.0;
/// 풀리는 때에 바로 부르면 아직 막혀 있기도 해서 조금 더 둔다
const EXTRA: f64 = 60.0;
const COOL: &str = "engine_cool";
const REST: &str = "limit_rest";

static BILLING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)credit balance is too low|insufficient (?:credit|balance|funds)|purchase (?:more )?credits|add (?:more )?credits|payment required|billing (?:issue|error|problem)|\b402\b",
    )
    .unwrap()
});
static RESET_IN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:resets?|try again|retry|available)(?: again)? in ((?:\s*\d+\s*(?:days?|hours?|hrs?|minutes?|mins?|seconds?|secs?|[dhms])\b,?(?: and)?)+|(?:\d+[dhms])+)")
        .unwrap()
});
static SPAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s*([a-zA-Z])").unwrap());

/// 종량제 열쇠의 충전 잔액이 바닥난 글인가.
pub fn billing(text: &str) -> bool {
    BILLING.is_match(text)
}

/// 한도 글에 적힌 "풀릴 때까지"를 초로: "Resets in 1h13m29s" → 4409.
fn reset_in(text: &str) -> Option<f64> {
    let span = RESET_IN.captures(text)?.get(1)?.as_str().to_lowercase();
    let sec: f64 = SPAN
        .captures_iter(&span)
        .map(|c| {
            let unit = match &c[2] {
                "d" => 86400.0,
                "h" => 3600.0,
                "m" => 60.0,
                _ => 1.0,
            };
            c[1].parse::<f64>().unwrap_or(0.0) * unit
        })
        .sum();
    (sec > 0.0 && sec <= 8.0 * 86400.0).then_some(sec)
}

/// AI 가 준 한도 안내에서 막혔다고 한 창이 풀리는 때. 막힌 것이 아니면 None.
pub fn rejected_until(limit: &Value) -> Option<f64> {
    let info = [&limit["rate_limit_info"], &limit["rateLimitInfo"], limit].into_iter().find(|v| v.is_object())?;
    if st(&info["status"]) != "rejected" {
        return None;
    }
    let at = [&info["resetsAt"], &info["resets_at"]].into_iter().map(num).find(|t| *t > 0.0)?;
    let at = if at > 1e11 { at / 1000.0 } else { at };
    (at > now()).then_some(at)
}

/// 이 AI 를 풀릴 때까지 쉬게 한다. said 는 AI 가 낸 글, known 은 한도 안내에 적힌 풀리는 때.
pub fn cool(app: &A, engine: &str, said: &str, known: Option<f64>) -> f64 {
    let t = now();
    let until = match (billing(said), known, reset_in(said)) {
        (true, ..) => t + NO_CREDIT,
        (_, Some(at), _) => at + EXTRA,
        (_, _, Some(sec)) => t + sec + EXTRA,
        // 풀리는 때를 모르는 안내가 앞서 알아 둔 더 긴 쉼을 짧게 덮지 않게
        _ => (t + UNKNOWN).max(cooled(&app.store, engine).unwrap_or(0.0)),
    };
    let mut all = cooling(&app.store);
    all.insert(engine.into(), json!(until));
    app.store.set(COOL, all);
    until
}

/// 지금 쉬는 AI 와 풀리는 때.
fn cooling(s: &Store) -> Map<String, Value> {
    let mut all = s.get(COOL).as_object().cloned().unwrap_or_default();
    all.retain(|_, v| num(v) > now());
    all
}

/// 이 AI 가 쉬는 중이면 풀리는 때.
pub fn cooled(s: &Store, engine: &str) -> Option<f64> {
    cooling(s).get(engine).map(num)
}

/// 지금 쉬는 AI 이름. 다른 곳(대화)이 AI 를 고를 때 빼는 데 쓴다.
pub fn resting(s: &Store) -> Vec<String> {
    cooling(s).keys().cloned().collect()
}

/// 가장 먼저 풀리는 AI 와 그 때.
pub fn soonest(s: &Store) -> Option<(String, f64)> {
    cooling(s).iter().map(|(k, v)| (k.clone(), num(v))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// 이 일을 그때까지 쉬게 한다.
pub fn rest_job(s: &Store, jid: i64, until: f64) {
    let _g = s.lock();
    let j = s.job(jid).unwrap_or_default();
    let mut all = s.get(REST).as_object().cloned().unwrap_or_default();
    all.insert(jid.to_string(), json!({"until": until, "want": j.v("want"), "followup": j.v("followup")}));
    s.set(REST, all);
}

/// 이 일이 더 쉬어야 하면 풀리는 때. 그사이 AI 를 바꾸거나 말을 보탠 일은 쉬지 않는다.
pub fn rested(s: &Store, j: &Row) -> Option<f64> {
    let r = s.get(REST)[j.i("id").to_string()].take();
    (num(&r["until"]) > now() && r["want"] == *j.v("want") && r["followup"] == *j.v("followup")).then(|| num(&r["until"]))
}

/// 이제 줄에 없는 일의 쉼을 지운다.
pub fn sweep(s: &Store, queued: &[i64]) {
    let Value::Object(all) = s.get(REST) else { return };
    let kept: Map<String, Value> = all.iter().filter(|(k, _)| queued.iter().any(|q| q.to_string() == **k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if kept.len() != all.len() {
        s.set(REST, kept);
    }
}

/// 쉼을 모두 푼다(계속 누르기).
pub fn clear(s: &Store) {
    s.del(COOL);
    s.del(REST);
}

/// AI 하나의 쉼을 푼다. 다시 로그인했거나 한도가 풀린 것을 알았을 때.
pub fn wake(s: &Store, engine: &str) {
    let mut all = cooling(s);
    if all.shift_remove(engine).is_some() {
        s.set(COOL, all);
        s.del(REST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_times_are_read_from_words() {
        assert_eq!(reset_in("Quota reached. Resets in 1h13m29s."), Some(4409.0));
        assert_eq!(reset_in("try again in 2 hours and 5 minutes"), Some(7500.0));
        assert_eq!(reset_in("available again in 30 seconds"), Some(30.0));
        assert_eq!(reset_in("한도에 닿았어요"), None);
        assert_eq!(reset_in("resets in 90 days"), None, "너무 먼 때는 믿지 않는다");
    }

    #[test]
    fn a_rejected_window_tells_when_it_opens() {
        let at = (now() + 600.0).round();
        let v = json!({"rate_limit_info": {"status": "rejected", "resetsAt": at}});
        assert_eq!(rejected_until(&v), Some(at));
        assert_eq!(rejected_until(&json!({"rateLimitInfo": {"status": "rejected", "resetsAt": at * 1000.0}})), Some(at));
        assert_eq!(rejected_until(&json!({"rate_limit_info": {"status": "allowed", "resetsAt": at}})), None);
    }

    #[test]
    fn an_empty_balance_is_not_a_plain_limit() {
        assert!(billing("Credit balance is too low"));
        assert!(!billing("You've hit your limit"));
    }

    #[test]
    fn a_changed_job_does_not_wait_for_the_old_limit() {
        let s = crate::store::memory_store();
        let id = s.add_job(crate::store::NewJob { title: "일".into(), status: "queued".into(), ..Default::default() });
        rest_job(&s, id, now() + 60.0);
        assert!(rested(&s, &s.job(id).unwrap()).is_some());
        s.update_job(id, json!({"want": "codex"}));
        assert!(rested(&s, &s.job(id).unwrap()).is_none());
        sweep(&s, &[]);
        assert_eq!(s.get(REST), json!({}));
    }
}

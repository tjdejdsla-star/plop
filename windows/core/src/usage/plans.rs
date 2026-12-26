//! 화면의 state.usage: AI 마다 요금제에 맞는 사용량(server/usage.py 의 build, server/aiusage.py 의 public).
//!   sub    구독: 5시간·이번 주 한도를 몇 % 썼고 언제 새로 시작하는지
//!   key    쓴 만큼 내기: 이번 달 쓴 토큰과 금액
//!   local  내 PC: 한도가 없으니 이번 주 쓴 토큰만
//! 값은 그 AI 가 스스로 알려 준 것만 쓴다. 모르는 값은 지어내지 않고 뺀다.
use super::pace::{self, iso};
use super::{ask, limits, meter, runs};
use crate::app::A;
use crate::engines::{self, Auth, E};
use crate::util::*;
use chrono::Datelike;
use serde_json::{json, Map, Value};

/// 이보다 오래된 값은 어림(est)으로 표시한다.
const STALE_LIMIT: f64 = 600.0;
const STALE_PLAN: f64 = 1800.0;

/// 이번 달 1일 0시.
pub fn month_start() -> f64 {
    midnight(now() - (local_now().day() - 1) as f64 * 86400.0)
}

pub fn build(app: &A) -> Value {
    let t = now();
    let (today, week) = (midnight(t), midnight(t) - 6.0 * 86400.0);
    let mut out = json!({"week": null, "five": null});
    let mut est = false;
    for kind in ["five", "week"] {
        let rec = limits::limit(app, kind, "claude");
        let reset = num(&rec["reset"]);
        if reset > t {
            out[format!("{kind}Reset")] = json!(iso(reset));
        }
        if limits::live(&rec) {
            out[kind] = rec["pct"].clone();
            est |= t - num(&rec["seen"]) > STALE_LIMIT;
        }
    }
    let active = |m: Map<String, Value>| -> Map<String, Value> { m.into_iter().filter(|(n, _)| engines::get(n).is_some()).collect() };
    let (by_day, by_week) = (runs::by_engine(app, today), runs::by_engine(app, week));
    out["gemini"] = json!(runs::gemini_calls(app, today));
    out["days"] = json!(app.store.done_days(7));
    out["saved"] = json!({"today": runs::saved(&by_day), "week": runs::saved(&by_week), "est": true});
    out["engines"] = Value::Object(active(by_day));
    out["enginesWeek"] = Value::Object(active(by_week));
    out["mine"] = runs::mine(app, week);
    if let Some(m) = meter::today(&app.store) {
        out["meter"] = m;
    }
    if est {
        out["est"] = json!(true);
    }
    if ask::off(app) {
        out["read_off"] = json!(true);
    }
    let mut plans: Vec<Value> = engines::all().iter().filter_map(|e| plan(app, e, &out, week)).collect();
    out["reach"] = pace::decorate(app, &mut plans);
    out["plans"] = json!(plans);
    out
}

/// AI 하나의 한 줄. 보일 것이 없으면 None.
fn plan(app: &A, e: &E, usage: &Value, week: f64) -> Option<Value> {
    let told = ask::told(app, e.name());
    let (kind, word) = match e.auth() {
        Auth::Subscription => ("sub", "구독"),
        Auth::Key => ("key", "쓴 만큼 내기"),
        Auth::Local => ("local", pc!("내 PC")),
    };
    let mut d = json!({"ai": e.name(), "name": e.label(), "kind": kind, "state": "ok", "windows": [], "plan": word});
    if let Some(until) = engines::resting(app, e.name()) {
        d["cool"] = json!(iso(until)); // 한도에 닿아 쉰다
    }
    if kind != "sub" {
        let (tokens, cost) = runs::spent(app, e.name(), if kind == "key" { month_start() } else { week });
        if tokens == 0 && usage["enginesWeek"][e.name()].is_null() {
            return None; // 쓰지 않은 것은 보이지 않는다
        }
        d["tokens"] = json!(tokens);
        if kind == "key" && cost > 0.0 {
            d["cost"] = json!((cost * 100.0).round() / 100.0);
        }
        return Some(d);
    }
    if !e.available() {
        d["state"] = json!("off");
        d["plan"] = json!("");
        return Some(d);
    }
    if let Some(name) = plan_name(st(&told["plan"])) {
        d["plan"] = json!(name);
    }
    if let Some(who) = told["account"].as_str().filter(|a| !a.is_empty()) {
        d["account"] = json!(who);
        d["plan"] = json!(who.split('@').next().unwrap_or(who));
    }
    let (windows, seen) = if e.kind() == "claude_code" { limits::windows(app, e.name()) } else { ask::windows(&told) };
    if seen > 0.0 {
        d["at"] = json!(iso(seen));
        if now() - seen > STALE_PLAN {
            d["est"] = json!(true);
        }
    }
    if windows.is_empty() {
        d["state"] = json!("wait"); // 아직 모른다
    }
    d["windows"] = json!(windows);
    Some(d)
}

/// max_20x → Max 20x
fn plan_name(raw: &str) -> Option<String> {
    let s = raw.replace('_', " ").trim().to_lowercase();
    let first = s.chars().next()?;
    Some(format!("{}{}", first.to_uppercase(), &s[first.len_utf8()..]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_plan_name_reads_well() {
        assert_eq!(super::plan_name("max_20x").as_deref(), Some("Max 20x"));
        assert_eq!(super::plan_name(""), None);
    }
}

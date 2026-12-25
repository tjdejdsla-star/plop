//! AI 가 알려 준 한도를 적어 두고, 지금 꽉 찼는지 본다.
//! 저장소의 `limit_five`, `limit_week`, `limit_week_<모델>`(다른 계정은 뒤에 `:이름`)에 {"pct", "reset", "status", "seen"}.
use super::ask;
use super::pace::iso;
use crate::app::A;
use crate::engines::{codex_windows, Engine, Window};
use crate::store::Store;
use crate::util::*;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 다시 읽은 옛 안내와 새 안내의 풀리는 때가 이만큼 안에 있으면 같은 창이다.
const SAME: f64 = 300.0;
/// 공식 글로 확인하지 못한 "꽉 참"을 믿는 동안. 정말 꽉 찼으면 다음에 쓸 때 다시 거절되며 새로 적힌다
const FULL_KEEP: f64 = 3600.0;
/// 비율이 바뀐 기록을 두는 동안
const LOG_KEEP: f64 = 60.0 * 86400.0;

/// 안내에 적힌 창 이름 → 적어 두는 종류.
fn kind(name: &str) -> Option<String> {
    Some(match name {
        "five_hour" | "5h" | "session" => "five".into(),
        "seven_day" | "weekly" | "7d" => "week".into(),
        _ => format!("week_{}", name.strip_prefix("seven_day_").filter(|m| ["opus", "sonnet", "fable"].contains(m))?),
    })
}

fn key(kind: &str, engine: &str) -> String {
    match engine {
        "" | "claude" => format!("limit_{kind}"),
        e => format!("limit_{kind}:{e}"),
    }
}

/// 적어 둔 한도 한 줄(없으면 Null). kind: five, week, week_<모델>
pub fn limit(app: &A, kind: &str, engine: &str) -> Value {
    app.store.get(&key(kind, engine))
}

fn pick<'a>(v: &'a Value, names: &[&str]) -> &'a Value {
    names.iter().map(|n| &v[*n]).find(|x| !x.is_null()).unwrap_or(&Value::Null)
}

/// AI 가 일하는 동안 준 한도 안내(Event::Limit)를 적는다.
pub fn heard(app: &A, engine: &str, raw: &Value) {
    if raw["rateLimits"].is_object() {
        return ask::heard(app, engine, &codex_windows(&raw["rateLimits"]));
    }
    app.store.set("limit_raw", json!({"at": now(), "event": raw, "engine": engine}));
    let info = match pick(raw, &["rate_limit_info", "rateLimitInfo"]) {
        Value::Null => raw,
        i => i,
    };
    match pick(info, &["unifiedWindows", "unified_windows"]).as_object() {
        Some(windows) if !windows.is_empty() => {
            for (k, w) in windows.iter().filter_map(|(n, w)| Some((kind(n)?, w))) {
                note(app, &k, engine, w, false);
            }
        }
        _ => {
            if let Some(k) = kind(st(pick(info, &["rateLimitType", "rate_limit_type", "type"]))) {
                note(app, &k, engine, info, false);
            }
        }
    }
}

/// 창 하나를 적는다. sure 는 그 AI 의 공식 사용량 화면에서 읽은 값이라 낮아져도 믿는다.
pub fn note(app: &A, kind: &str, engine: &str, w: &Value, sure: bool) {
    let t = now();
    let key = key(kind, engine);
    let mut rec = app.store.get(&key);
    if !rec.is_object() {
        rec = json!({});
    }
    let reset = pick(w, &["resetsAt", "resets_at"]).as_f64().map(|r| if r > 1e11 { r / 1000.0 } else { r });
    let was = num(&rec["reset"]);
    let rejected = w["status"] == "rejected";
    if let Some(r) = reset.filter(|_| !sure) {
        // 이미 끝난 창의 안내(다시 읽은 옛 출력)가 지금 값을 덮지 않게
        if r <= t || (!rejected && was > 0.0 && r < was - SAME) {
            return;
        }
    }
    if let Some(u) = pick(w, &["utilization", "used_percentage", "usedPercentage"]).as_f64() {
        let pct = (if u <= 1.0 { u * 100.0 } else { u }).round().clamp(0.0, 100.0);
        // 한 창 안에서 쓴 양은 줄지 않는다: 낮은 값은 늦게 온 옛 안내다
        let same = reset.is_some_and(|r| was > t && (r - was).abs() < SAME);
        if !sure && same && rec["pct"].as_f64().is_some_and(|p| pct < p) {
            return;
        }
        rec["pct"] = json!(pct as i64);
        rec["seen"] = json!(t);
    }
    if rejected {
        rec["seen"] = json!(t); // 비율 없이 오는 거절도 본 것이다
    }
    if let Some(r) = reset {
        rec["reset"] = json!(r);
    }
    rec["status"] = w["status"].clone();
    if ["", "claude"].contains(&engine) && ["five", "week"].contains(&kind) {
        log(&app.store, kind, &rec);
    }
    app.store.set(&key, rec);
}

/// 요즘 얼마나 빨리 쓰는지 잴 수 있게 비율이 바뀐 때를 적는다(route/learn.rs 가 읽는다). 그대로면 5분에 한 번만.
fn log(s: &Store, kind: &str, rec: &Value) {
    let (Some(pct), reset, t) = (rec["pct"].as_f64(), num(&rec["reset"]), now()) else { return };
    let last = s.one("SELECT at, pct, reset FROM limit_log WHERE kind=? ORDER BY id DESC LIMIT 1", [kind]);
    if last.is_some_and(|l| l.f("pct") == pct && (l.f("reset") - reset).abs() < 120.0 && t - l.f("at") < 300.0) {
        return;
    }
    s.x("INSERT INTO limit_log(at,kind,pct,reset) VALUES(?,?,?,?)", (t, kind, pct, reset));
    s.x("DELETE FROM limit_log WHERE at<?", [t - LOG_KEEP]);
    s.set(&per_cost(kind), measured(s, kind));
}

fn per_cost(kind: &str) -> String {
    format!("limit_per_cost:{kind}")
}

/// Claude 가 알려 준 셈 값(runs.cost)이 한도의 몇 % 였나. 잰 적이 없으면 None.
pub fn share(s: &Store, kind: &str, cost: f64) -> Option<f64> {
    s.get(&per_cost(kind)).as_f64().filter(|_| cost > 0.0).map(|k| (cost * k * 100.0).round() / 100.0)
}

/// 셈 값 1 이 한도의 몇 % 인지 잰다: 두 안내 사이에 오른 몫을 그 사이에 쓴 값으로 나눈다(server/estimate.py).
/// 다른 곳에서도 Claude 를 쓴 사이는 값이 커지므로 작은 쪽을 믿는다.
fn measured(s: &Store, kind: &str) -> Option<f64> {
    let span = if kind == "five" { 5.0 * 3600.0 } else { 48.0 * 3600.0 };
    let mut logs = s.q("SELECT at, pct, reset FROM limit_log WHERE kind=? ORDER BY id DESC LIMIT 300", [kind]);
    logs.reverse();
    let sql = "SELECT started, finished, cost FROM runs WHERE cost>0 AND finished>? AND IFNULL(engine,'claude')='claude' ORDER BY finished";
    let runs = s.q(sql, [logs.first()?.f("at")]);
    let mut found = vec![];
    for (i, a) in logs.iter().enumerate() {
        let from = a.f("at");
        let (mut next, mut cost) = (runs.partition_point(|r| r.f("finished") < from), 0.0);
        for b in logs[i + 1..].iter().take_while(|b| b.f("at") - from <= span) {
            if (a.f("reset") - b.f("reset")).abs() > 120.0 || b.f("pct") < a.f("pct") {
                continue;
            }
            while let Some(r) = runs.get(next).filter(|r| r.f("finished") <= b.f("at")) {
                cost += if r.f("started") >= from - 60.0 { r.f("cost") } else { 0.0 };
                next += 1;
            }
            if cost >= 0.3 {
                found.push((b.f("pct") - a.f("pct") + 1.0) / cost); // 안내는 반올림한 정수라 하나를 더한다
            }
        }
    }
    found.sort_by(f64::total_cmp);
    found.get(found.len() / 10).copied().filter(|_| found.len() >= 3)
}

/// 지금 화면에 보여도 되는 값인가: 비율을 알고, 그 창이 아직 끝나지 않았다.
pub fn live(rec: &Value) -> bool {
    let reset = num(&rec["reset"]);
    rec["pct"].is_number() && num(&rec["seen"]) > 0.0 && (reset == 0.0 || reset > now())
}

/// 이 계정에서 본 모델별 주간 한도의 이름(week_opus …).
fn model_kinds(app: &A, engine: &str) -> Vec<String> {
    let mut kinds: Vec<String> = ["week_opus", "week_sonnet", "week_fable"].map(String::from).to_vec();
    for k in app.store.get(&named("usage_cmd_kinds", engine)).as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !kinds.iter().any(|x| x == k) {
            kinds.push(k.into());
        }
    }
    kinds
}

fn named(base: &str, engine: &str) -> String {
    if engine == "claude" {
        base.into()
    } else {
        format!("{base}:{engine}")
    }
}

/// 창의 비율만 모르는 것으로 되돌린다. 거절 표시가 남으면 풀린 뒤에도 쉬게 되므로 함께 지운다.
fn forget(app: &A, kind: &str, engine: &str) {
    let mut rec = limit(app, kind, engine);
    if !rec["pct"].is_null() || !rec["status"].is_null() {
        rec["pct"] = Value::Null;
        rec["status"] = Value::Null;
        app.store.set(&key(kind, engine), rec);
    }
}

/// 지금 꽉 찬 창들. five 와 week 는 AI 전체, week_<모델> 은 그 모델만의 한도.
pub fn full_kinds(app: &A, engine: &str) -> Vec<String> {
    let all = model_kinds(app, engine).into_iter().chain(["five", "week"].map(String::from));
    all.filter(|k| is_full(&limit(app, k, engine))).collect()
}

/// 공식 사용량 화면에서 읽은 창들을 적는다. 거기 없는 창은 지금 그 한도가 없는 것이라 옛값을 지운다.
pub fn official(app: &A, engine: &str, windows: &[Window]) {
    for w in windows {
        // 비율은 늘 0~1 로 넘긴다: 1% 가 100% 로 읽히지 않게
        note(app, &w.kind, engine, &json!({"utilization": w.pct / 100.0, "resetsAt": w.reset}), true);
    }
    if !windows.iter().any(|w| w.kind == "week") {
        // 글의 모양이 바뀌어 못 읽은 것일 수 있다: 옛값을 두되, 오래된 "꽉 참"은 버린다. 한도가 일찍 풀려도 며칠씩 쉬게 된다
        for kind in full_kinds(app, engine).iter().filter(|k| !windows.iter().any(|w| w.kind == **k)) {
            if now() - num(&limit(app, kind, engine)["seen"]) > FULL_KEEP {
                forget(app, kind, engine);
            }
        }
        return;
    }
    let kinds: Vec<&String> = windows.iter().map(|w| &w.kind).filter(|k| k.starts_with("week_")).collect();
    for old in model_kinds(app, engine).into_iter().chain(["five".to_string()]).filter(|k| !windows.iter().any(|w| w.kind == *k)) {
        forget(app, &old, engine);
    }
    app.store.set(&named("usage_cmd_kinds", engine), json!(kinds));
    app.store.set(&named("usage_cmd_at", engine), json!(now()));
}

/// 화면에 보일 Claude 의 한도 창과, 마지막으로 받은 때.
pub fn windows(app: &A, engine: &str) -> (Vec<Value>, f64) {
    let one = |kind: &str, name: &str, group: &str| {
        let rec = limit(app, kind, engine);
        let reset = num(&rec["reset"]);
        live(&rec).then(|| {
            let mut w = json!({"name": name, "pct": rec["pct"]});
            if reset > 0.0 {
                w["reset"] = json!(iso(reset));
            }
            if !group.is_empty() {
                w["group"] = json!(group);
            }
            w
        })
    };
    let models = model_kinds(app, engine);
    let title = |k: &str| {
        let name = k.trim_start_matches("week_").replace('_', " ");
        name.split(' ').map(|w| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>()).collect::<Vec<_>>().join(" ")
    };
    let list = [one("five", "5시간", ""), one("week", "이번 주", "")].into_iter().chain(models.iter().map(|k| one(k, "이번 주", &title(k))));
    let seen = num(&app.store.get(&named("usage_cmd_at", engine))).max(num(&limit(app, "week", engine)["seen"]));
    (list.flatten().collect(), seen)
}

/// 이 창이 지금 꽉 차 있나(거절됐거나 100%, 아직 새로 시작하지 않음).
pub fn is_full(rec: &Value) -> bool {
    num(&rec["reset"]) > now() && (rec["status"] == "rejected" || num(&rec["pct"]) >= 100.0)
}

/// 이 AI 전체의 한도가 꽉 찼으면 풀리는 때. 둘 다 찼으면 먼저 풀리는 때에 한 번 해 본다(틀린 기록으로 며칠씩 쉬지 않게).
pub fn full_until(app: &A, engine: &str) -> Option<f64> {
    ["five", "week"].iter().map(|k| limit(app, k, engine)).filter(is_full).map(|r| num(&r["reset"])).reduce(f64::min)
}

/// 방금 멈춘 까닭이 "이 모델만의 한도"(Fable 주간 한도 등)였으면 (모델, 풀리는 때. 모르면 0).
pub fn model_limit(app: &A, e: &dyn Engine, model: &str, why: &str) -> Option<(String, f64)> {
    static HIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)hit your (\w+) limit").unwrap());
    if e.kind() != "claude_code" {
        return None;
    }
    let raw = app.store.get("limit_raw");
    let fresh = now() - num(&raw["at"]) < 120.0 && raw["engine"] == e.name();
    let info = if fresh { pick(&raw["event"], &["rate_limit_info", "rateLimitInfo"]).clone() } else { Value::Null };
    let named = HIT.captures(why).map(|c| c[1].to_lowercase()).filter(|n| e.models().contains(n));
    let other = info["status"] == "rejected" && !["", "five_hour", "seven_day"].contains(&st(&info["rateLimitType"]));
    let name = named.or_else(|| Some(model.to_lowercase()).filter(|m| other && !m.is_empty()))?;
    let reset = num(&info["resetsAt"]);
    Some((name, if reset > 1e11 { reset / 1000.0 } else { reset }))
}

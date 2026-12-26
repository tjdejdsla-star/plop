//! AI 마다 남은 한도를 묻는다(server/aiusage.py). 모델을 부르지 않으니 한도를 쓰지 않고, 열쇠 파일도 읽지 않는다.
//! 답은 저장소의 "ai_usage" 에 {이름: {"at", "plan", "account", "windows"}} 로 둔다. 못 받으면 옛값을 둔다.
use super::limits;
use super::pace::iso;
use crate::app::{App, A};
use crate::engines::{self, Auth, Quota, Window, E};
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// 화면을 보고 있는 동안 이만큼마다 다시 묻는다. 묻는 데 프로그램을 하나씩 켜야 해서 너무 자주 묻지 않는다.
const EVERY: Duration = Duration::from_secs(300);
/// 풀렸다는데도 다시 거절되는 AI 를 되풀이해 깨우지 않게, 한 AI 는 이 시간에 한 번만 깨운다.
const LIFT: f64 = 3600.0;

#[derive(Default)]
struct Asking {
    busy: AtomicBool,
    last: Mutex<Option<Instant>>,
}

/// 사용량 읽기를 꺼 두었나.
pub fn off(app: &A) -> bool {
    truthy(&app.store.get("usage_read")["off"])
}

/// 이 AI 가 마지막으로 알려 준 것.
pub fn told(app: &A, name: &str) -> Value {
    app.store.get("ai_usage")[name].clone()
}

/// 알려 준 한도 창(새로 시작한 창의 옛값은 뺀다)과 받은 때.
pub fn windows(told: &Value) -> (Vec<Value>, f64) {
    let live = told["windows"].as_array().into_iter().flatten().filter(|w| w["reset"].is_null() || num(&w["reset"]) > now());
    let shown = live
        .map(|w| {
            let mut w = w.clone();
            if w["reset"].is_number() {
                w["reset"] = json!(iso(num(&w["reset"])));
            }
            w
        })
        .collect();
    (shown, num(&told["at"]))
}

/// 뒤에서 다시 묻는다. 이미 묻는 중이면 그대로 둔다.
pub fn look_again(app: &A) {
    let app = app.clone();
    App::thread("사용량 묻기", move || {
        refresh(&app);
    });
}

/// 화면을 보고 있고 오래됐을 때만 묻는다.
pub fn tick(app: &A) {
    let asking = app.of::<Asking>();
    let old = asking.last.lock().is_none_or(|t| t.elapsed() >= EVERY);
    if old && app.bus.watching() > 0 {
        look_again(app);
    }
}

/// 구독 AI 모두에게 한 번씩 묻는다. 몇 초 걸린다. 다른 곳에서 묻는 중이면 바로 false.
pub fn refresh(app: &A) -> bool {
    let asking = app.of::<Asking>();
    if off(app) || asking.busy.swap(true, Ordering::SeqCst) {
        return false;
    }
    *asking.last.lock() = Some(Instant::now());
    let list: Vec<E> = engines::all().into_iter().filter(|e| e.auth() == Auth::Subscription && e.available()).collect();
    let asks: Vec<_> = list.into_iter().map(|e| std::thread::spawn(move || (e.quota(), e))).collect();
    for (quota, e) in asks.into_iter().filter_map(|t| t.join().ok()) {
        if let Some(q) = quota {
            keep(app, &e, &q);
        }
    }
    asking.busy.store(false, Ordering::SeqCst);
    app.store.changed();
    true
}

/// 창 하나를 적어 두는 꼴로.
fn row(w: &Window) -> Value {
    let mut d = json!({"name": w.name, "pct": w.pct.round().clamp(0.0, 100.0) as i64});
    if let Some(r) = w.reset {
        d["reset"] = json!(r);
    }
    if !w.group.is_empty() {
        d["group"] = json!(w.group);
    }
    d
}

fn write(app: &A, name: &str, rec: Value) {
    let mut all = app.store.get("ai_usage");
    if !all.is_object() {
        all = json!({});
    }
    all[name] = rec;
    app.store.set("ai_usage", all);
}

/// 일하는 동안 바뀐 창만 알려 오는 AI(Codex)의 안내를 적어 둔 것에 덮어쓴다.
pub fn heard(app: &A, name: &str, windows: &[Window]) {
    let mut rec = told(app, name);
    if windows.is_empty() {
        return;
    }
    let mut rows: Vec<Value> = rec["windows"].as_array().cloned().unwrap_or_default();
    for w in windows.iter().map(row) {
        match rows.iter_mut().find(|r| r["name"] == w["name"] && r["group"] == w["group"]) {
            Some(r) => *r = w,
            None => rows.push(w),
        }
    }
    if !rec.is_object() {
        rec = json!({"plan": "", "account": ""});
    }
    rec["at"] = json!(now());
    rec["windows"] = json!(rows);
    write(app, name, rec);
}

fn keep(app: &A, e: &E, q: &Quota) {
    let was = full(app, e);
    let windows: Vec<Value> = q.windows.iter().map(row).collect();
    write(app, e.name(), json!({"at": now(), "plan": q.plan, "account": q.account, "windows": windows}));
    if e.kind() == "claude_code" {
        limits::official(app, e.name(), &q.windows);
    }
    lift(app, e.name(), &was, &full(app, e));
}

/// 지금 꽉 찬 한도 창들. 한 모델만의 한도는 (이름, true).
fn full(app: &A, e: &E) -> Vec<(String, bool)> {
    if e.kind() == "claude_code" {
        return limits::full_kinds(app, e.name()).into_iter().map(|k| (k.clone(), k.starts_with("week_"))).collect();
    }
    let told = told(app, e.name());
    let is_full = |w: &&Value| num(&w["pct"]) >= 100.0 && num(&w["reset"]) > now();
    let one = |w: &Value| (format!("{} {}", st(&w["group"]), st(&w["name"])), !w["group"].is_null());
    told["windows"].as_array().into_iter().flatten().filter(is_full).map(one).collect()
}

/// 꽉 찼던 한도가 예정보다 일찍 풀렸으면 그 때문에 쉬던 AI 를 바로 깨운다. 얼마 전에 깨웠으면 적어 두었다가 다음에 깨운다.
fn lift(app: &A, name: &str, before: &[(String, bool)], after: &[(String, bool)]) {
    let mut seen = app.store.get("limit_lift");
    let was = seen[name].clone();
    let shut = after.iter().any(|(_, model)| !model); // AI 전체의 한도가 아직 꽉 차 있다
    let due = !shut && (was["due"] == true || before.iter().any(|w| !after.contains(w)));
    let wake = due && now() - num(&was["at"]) >= LIFT;
    let rec = json!({"at": if wake { now() } else { num(&was["at"]) }, "due": due && !wake});
    if due || was["due"] == true {
        if !seen.is_object() {
            seen = json!({});
        }
        seen[name] = rec;
        app.store.set("limit_lift", seen);
    }
    if wake {
        engines::wake(app, Some(name));
    }
}

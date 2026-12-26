//! 한도에 걸린 AI 와 모델을 풀릴 때까지 쉬게 한다(server/worker.py 의 _cool, _model_limit). 다시 켜도 잊지 않게 저장소에 둔다.
use super::{fault, Engine, Outcome};
use crate::app::A;
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};

/// 풀리는 때를 모를 때 쉬는 시간.
const UNKNOWN: f64 = 15.0 * 60.0;
/// 충전 잔액이 없을 때. 그사이 채웠을 수 있어 한 번씩 다시 해 본다.
const UNPAID: f64 = 6.0 * 3600.0;

/// {이름: 풀리는 때} 에서 아직 쉬는 것만.
fn alive(v: &Value) -> Map<String, Value> {
    let t = now();
    v.as_object().into_iter().flatten().filter(|(_, until)| num(until) > t).map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn models(app: &A) -> Map<String, Value> {
    alive(&app.store.get("model_cool")["until"])
}

/// 적어 둔 쉼(AI, 모델)을 고친다. 두 AI 의 일이 함께 끝나도 서로 적은 것을 지우지 않게 하나씩 한다.
fn change(app: &A, edit: impl FnOnce(&mut Map<String, Value>, &mut Map<String, Value>)) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let (mut whole, mut each) = (alive(&app.store.get("engine_cool")), models(app));
    edit(&mut whole, &mut each);
    app.store.set("engine_cool", Value::Object(whole));
    app.store.set("model_cool", json!({"until": each}));
    app.store.changed();
}

/// 이 AI 를 그때까지 쉬게 한다.
pub fn rest(app: &A, name: &str, until: f64, why: &str) {
    crate::note!("{name} 는 {} 까지 쉬어요: {}", fmt("%m-%d %H:%M", until), head(&one_line(why), 160));
    change(app, |all, _| {
        all.insert(name.into(), json!(until));
    });
}

/// 쉬는 중이면 풀리는 때.
pub fn resting(app: &A, name: &str) -> Option<f64> {
    alive(&app.store.get("engine_cool")).get(name).map(num)
}

/// 이 모델만 쉬게 한다(Fable 한도처럼 모델마다 따로인 한도).
pub fn rest_model(app: &A, name: &str, model: &str, until: f64) {
    crate::note!("{name} 의 {model} 은 {} 까지 쉬어요", fmt("%m-%d %H:%M", until));
    change(app, |_, all| {
        all.insert(format!("{name}:{model}"), json!(until));
    });
}

/// 이 AI 의 모델 가운데 쉬는 것과 풀리는 때.
pub fn resting_models(app: &A, name: &str) -> Vec<(String, f64)> {
    let mine = |k: &String| k.split_once(':').filter(|(n, _)| *n == name).map(|(_, m)| m.to_string());
    models(app).iter().filter_map(|(k, v)| Some((mine(k)?, num(v)))).collect()
}

/// 쉬는 것(모델만 쉬는 것까지) 모두의 AI 이름과 풀리는 때. 이제 쓰지 않는 AI 의 것도 남아 있을 수 있다.
pub fn waits(app: &A) -> Vec<(String, f64)> {
    let all = alive(&app.store.get("engine_cool")).into_iter().chain(models(app));
    all.map(|(k, v)| (k.split(':').next().unwrap_or(&k).to_string(), num(&v))).collect()
}

/// 쉬는 줄 알았던 AI 가 답했다: 한도가 풀렸다. 모델마다 따로 걸린 쉼은 그대로 둔다.
pub fn answered(app: &A, name: &str) {
    if resting(app, name).is_some() {
        change(app, |all, _| {
            all.shift_remove(name);
        });
    }
}

/// 쉬게 둔 것을 푼다. name 이 없으면 모두.
pub fn wake(app: &A, name: Option<&str>) {
    let keep = |k: &String, _: &mut Value| name.is_some_and(|n| k != n && !k.starts_with(&format!("{n}:")));
    change(app, |whole, each| {
        whole.retain(keep);
        each.retain(keep);
    });
}

/// 한도로 멈춘 뒤에 부른다: 모델만의 한도면 그 모델만, 아니면 이 AI 를 쉬게 하고 풀리는 때를 준다.
/// 그 뒤 chain 을 다시 부르면 쉬는 것이 빠진 차례가 온다.
pub fn limited(app: &A, e: &dyn Engine, model: &str, out: &Outcome) -> f64 {
    let t = now();
    if let Some((only, until)) = crate::usage::model_limit(app, e, model, &out.why) {
        let until = if until > t { until + 60.0 } else { t + UNKNOWN };
        rest_model(app, e.name(), &only, until);
        return until;
    }
    let told = fault::reset_in(&out.why);
    let until = match crate::usage::full_until(app, e.name()) {
        _ if fault::billing(&out.why) => t + UNPAID,
        Some(at) => at + 60.0,
        // 풀리는 때를 모르는 안내가, 앞서 알아 둔 더 긴 쉼을 덮지 않게
        None => told.map(|s| t + s + 60.0).unwrap_or_else(|| (t + UNKNOWN).max(resting(app, e.name()).unwrap_or(0.0))),
    };
    rest(app, e.name(), until, &out.why);
    until
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_written_at_the_same_time_are_all_kept() {
        let app = &crate::engines::own_app();
        let names: Vec<String> = (0..8).map(|n| format!("ai-{n}")).collect();
        std::thread::scope(|s| {
            for n in &names {
                s.spawn(move || rest(app, n, now() + 900.0, "usage limit reached"));
            }
        });
        assert!(names.iter().all(|n| resting(app, n).is_some()));
    }
}

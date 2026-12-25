//! 조각마다 하루에 불린 횟수를 세어, 네 주 동안 한 번도 쓰이지 않은 기능을 가려낸다.
use crate::prelude::*;
use std::collections::BTreeSet;

const KEY: &str = "calls:";
const DAYS: i64 = 28;
/// 이만큼은 모여야 말한다
const ENOUGH: usize = 14;

pub fn keep(app: &A) {
    if !super::on() {
        return;
    }
    let s = &app.store;
    let key = format!("{KEY}{}", today());
    let mut sums = s.get(&key).as_object().cloned().unwrap_or_default();
    for (name, n) in app.router.calls().into_iter().filter(|(_, n)| *n > 0) {
        let sum = sums.get(name).map_or(0, int) + n as i64;
        sums.insert(name.into(), sum.into());
    }
    s.set(&key, Value::Object(sums));
    s.x("DELETE FROM kv WHERE k LIKE ? AND k<?", (format!("{KEY}%"), format!("{KEY}{}", day(now() - DAYS as f64 * super::DAY))));
}

/// 정기 점검이 읽는 꼴 [{area, level, text, suggest, detail}].
pub fn items(app: &A) -> Vec<Value> {
    keep(app);
    let days = app.store.q("SELECT v FROM kv WHERE k LIKE ?", [format!("{KEY}%")]);
    let used: BTreeSet<String> = days.iter().filter_map(|r| r.json("v").as_object().map(|m| m.keys().cloned().collect::<Vec<_>>())).flatten().collect();
    let idle: Vec<&str> = app.router.owners().into_iter().filter(|p| !used.contains(*p)).collect();
    let item = |level: &str, text: String, suggest: &str, detail: &[&str]| json!({"area": "안 쓰는 기능", "level": level, "text": text, "suggest": suggest, "detail": detail});
    let mut out = vec![match () {
        _ if days.len() < ENOUGH => item("ok", format!("기능마다 쓰인 횟수를 모으는 중이에요({}일째, {ENOUGH}일부터 판단해요).", days.len()), "", &[]),
        _ if idle.is_empty() => item("ok", format!("최근 {}주 동안 모든 기능이 한 번 이상 쓰였어요.", DAYS / 7), "", &[]),
        _ => item(
            "look",
            format!("{}주 동안 한 번도 안 쓰인 기능이 {}개예요: {}.", DAYS / 7, idle.len(), idle[..idle.len().min(6)].join(", ")),
            "정말 필요 없는지 보고, 필요 없으면 꺼 두거나 비슷한 기능에 합쳐요.",
            &idle,
        ),
    }];
    let conf = conf::get();
    let off: Vec<&str> = conf.as_object().into_iter().flatten().filter(|(_, v)| v["off"] == true || v["on"] == false).map(|(k, _)| k.as_str()).collect();
    if !off.is_empty() {
        out.push(item("look", format!("꺼 둔 기능 {}개: {}.", off.len(), off.join(", ")), "다시 켤 일이 없으면 코드에서 떼어 낼 후보예요.", &off));
    }
    out
}

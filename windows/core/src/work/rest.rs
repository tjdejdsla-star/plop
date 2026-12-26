//! 한도에 걸린 일을 풀릴 때까지 줄에서 쉬게 한다(server/worker.py 의 _rest·_rested). AI 를 쉬게 하는 것은 engines 가 한다.
//! 다시 켜도 잊지 않게 kv `limit_rest` 에 적는다: {일: {until, want, followup}}.
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Map, Value};

const KEY: &str = "limit_rest";
/// 곧 시작할 일
pub const SOON: &str = "차례를 기다려요";

/// 이 일을 그때까지 쉬게 한다.
pub fn put(s: &Store, jid: i64, until: f64) {
    let _g = s.lock();
    let j = s.job(jid).unwrap_or_default();
    let mut all = s.get(KEY).as_object().cloned().unwrap_or_default();
    all.insert(jid.to_string(), json!({"until": until, "want": j.v("want"), "followup": j.v("followup")}));
    s.set(KEY, all);
}

/// 이 일이 더 쉬어야 하면 풀리는 때. 그사이 AI 를 바꾸거나 말을 보탠 일은 쉬지 않는다.
pub fn until(s: &Store, j: &Row) -> Option<f64> {
    let all = s.get(KEY);
    let r = &all[j.i("id").to_string()];
    (num(&r["until"]) > now() && r["want"] == *j.v("want") && r["followup"] == *j.v("followup")).then(|| num(&r["until"]))
}

/// 왜 기다리는지 화면에 보일 말.
pub fn say(until: f64) -> String {
    format!("한도가 풀리면 시작 · {}쯤", clock12(until))
}

/// 사람이 지금 하라고 한 일은 쉬지 않는다.
pub fn forget(s: &Store, jid: i64) {
    let Value::Object(mut all) = s.get(KEY) else { return };
    if all.shift_remove(&jid.to_string()).is_some() {
        s.set(KEY, all);
    }
}

/// 이제 줄에 없는 일의 쉼을 지운다.
pub fn sweep(s: &Store, queued: &[i64]) {
    let Value::Object(all) = s.get(KEY) else { return };
    let kept: Map<String, Value> = all.iter().filter(|(k, _)| queued.iter().any(|q| q.to_string() == **k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if kept.len() != all.len() {
        s.set(KEY, kept);
    }
}

pub fn clear(s: &Store) {
    s.del(KEY);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_reads_like_the_app_writes_it() {
        let noon = midnight(now()) + 12.0 * 3600.0;
        assert_eq!(say(noon + 3.0 * 3600.0 + 50.0 * 60.0), "한도가 풀리면 시작 · 오후 3:50쯤");
        assert_eq!(say(noon + 5.0 * 60.0), "한도가 풀리면 시작 · 오후 12:05쯤");
        assert_eq!(say(noon - 150.0 * 60.0), "한도가 풀리면 시작 · 오전 9:30쯤");
    }

    #[test]
    fn a_changed_job_does_not_wait_for_the_old_limit() {
        let s = crate::store::memory_store();
        let id = s.add_job(crate::store::NewJob { title: "일".into(), status: "queued".into(), ..Default::default() });
        put(&s, id, now() + 60.0);
        assert!(until(&s, &s.job(id).unwrap()).is_some());
        s.update_job(id, json!({"want": "codex"}));
        assert!(until(&s, &s.job(id).unwrap()).is_none());
        sweep(&s, &[]);
        assert_eq!(s.get(KEY), json!({}));
    }
}

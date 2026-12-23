//! 답이 없어 건너뛴 동작을 사람이 '다시 하기'로 허락해 둔 것. 그 일이 바로 그 동작을 할 때 한 번 쓰고 지운다.
use crate::store::Store;
use crate::util::*;
use base64::Engine;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

const KEY: &str = "ask_again";
/// 허락이 남아 있는 동안
const KEEP: f64 = 86400.0;
const MAX: usize = 100;

/// 어느 일의 무슨 동작인지. 명령은 띄어쓰기만 다른 것을 같은 것으로 본다.
pub fn print(job: i64, tool: &str, input: &Value) -> String {
    let what = match one_line(st(&input["command"])) {
        c if c.is_empty() => input.to_string(),
        c => c,
    };
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&Sha256::digest(format!("{job}\n{tool}\n{what}"))[..15])
}

pub fn give(s: &Store, job: i64, tool: &str, input: &Value) {
    let _g = s.lock();
    let mut all: Map<String, Value> = s.get(KEY).as_object().cloned().unwrap_or_default();
    all.retain(|_, until| num(until) > now());
    all.insert(print(job, tool, input), json!(now() + KEEP));
    let extra = all.len().saturating_sub(MAX);
    s.set(KEY, Value::Object(all.into_iter().skip(extra).collect()));
}

/// 허락해 둔 것이면 쓰고 지운다.
pub fn take(s: &Store, job: i64, tool: &str, input: &Value) -> bool {
    let _g = s.lock();
    let Some(mut all) = s.get(KEY).as_object().cloned() else { return false };
    let Some(until) = all.shift_remove(&print(job, tool, input)) else { return false };
    s.set(KEY, Value::Object(all));
    num(&until) > now()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn what_was_let_through_again_passes_once_and_only_in_that_job() {
        let s = memory_store();
        give(&s, 7, "Bash", &json!({"command": "git  push"}));
        assert!(!take(&s, 8, "Bash", &json!({"command": "git push"})), "다른 일");
        assert!(!take(&s, 7, "Bash", &json!({"command": "git push -f"})), "다른 동작");
        assert!(take(&s, 7, "Bash", &json!({"command": "git push", "description": "올리기"})));
        assert!(!take(&s, 7, "Bash", &json!({"command": "git push"})), "한 번만");
    }
}

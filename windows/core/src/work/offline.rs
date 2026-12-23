//! 연결이 끊겨 시작도 못 한 일을 잠시 뒤 저절로 다시 한다(server/execution.py 의 적는 쪽).
//! 적는 자리: kv `execution:<일>` = {state, reason, can_retry, finished, attempts, retry_at}. 화면에 보이는 것은 threads/stopped.rs 가 읽어 만든다.
use super::followup;
use super::turn::Took;
use crate::app::A;
use crate::engines::Fail;
use crate::store::Store;
use crate::util::*;
use serde_json::json;

/// 저절로 다시 하기까지 쉬는 시간(초). 이만큼 해 보고 안 되면 사람이 누른다.
const WAITS: [f64; 2] = [5.0, 20.0];

fn key(jid: i64) -> String {
    format!("execution:{jid}")
}

/// 멈춘 일을 적는다. fresh 는 앞서 다른 AI 가 하던 것이 없는 첫 실행인가.
/// 이미 무엇을 했을 수 있으면 적지 않는다: 보내기나 올리기가 두 번 될 수 있어 사람이 보고 정한다.
pub fn record(app: &A, jid: i64, took: &Took, fail: Fail, fresh: bool) {
    if fail != Fail::Down || !fresh || took.acted || took.resumed {
        return forget(&app.store, jid);
    }
    let tried = int(&app.store.get(&key(jid))["attempts"]).max(0);
    // 오래 조용해서 끊은 것은 또 그만큼 기다리게 되니 단추만 준다
    let wait = WAITS.get(tried as usize).filter(|_| took.silent.is_none());
    let (state, reason) = match wait {
        Some(_) => ("retrying", "연결이 끊겨 잠시 뒤 자동으로 다시 시도해요."),
        None => ("waiting", "연결되지 않아 실행을 마치지 못했어요."),
    };
    let finished = app.store.job(jid).unwrap_or_default().v("finished").clone();
    app.store.set(
        &key(jid),
        json!({"state": state, "reason": reason, "can_retry": true, "finished": finished, "attempts": tried, "retry_at": wait.map(|w| now() + w)}),
    );
}

/// 끝까지 갔거나 다른 까닭으로 멈췄으면 앞서 끊긴 것은 잊는다.
pub fn forget(s: &Store, jid: i64) {
    s.del(&key(jid));
}

/// 다시 할 때가 된 일을 줄에 세운다.
pub fn tick(app: &A) {
    let cut = app.store.q("SELECT j.id FROM jobs j JOIN kv ON kv.k='execution:'||j.id WHERE j.status='failed'", []);
    for jid in cut.iter().map(|r| r.i("id")) {
        let mut rec = app.store.get(&key(jid));
        let due = rec["state"] == "retrying" && rec["retry_at"].as_f64().is_some_and(|at| at <= now());
        if due && followup::retry(app, jid).is_ok() {
            rec["attempts"] = json!(int(&rec["attempts"]) + 1);
            app.store.set(&key(jid), rec);
        }
    }
}

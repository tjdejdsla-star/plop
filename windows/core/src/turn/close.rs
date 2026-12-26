//! X: 내 차례에서 빼기. 닫은 때를 적어 두고, 그 뒤에 새로 생긴 일이면 카드가 다시 뜬다.
use crate::prelude::*;
use crate::threads;
use regex::Regex;
use std::sync::LazyLock;

/// 닫은 카드: {ref: 닫은 때}
const KEY: &str = "need_closed";
const MAX: usize = 300;
const OUT: &str = "내 차례에서 뺐어요";
const BACK: &str = "다시 내 차례에 뒀어요";

static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:job|ask|site|pr):\d{1,12}$").unwrap());

/// 이 카드의 X 가 부를 것. 여기서 닫지 못하는 카드면 None.
pub fn call(thread: i64, card: &str) -> Option<Value> {
    let path = format!("/threads/{thread}/need/close");
    (thread > 0 && REF.is_match(card)).then(|| json!({"path": path, "body": {"ref": card}, "undo": {"path": path, "body": {"ref": card, "undo": true}}}))
}

/// 닫은 카드들. 스레드 여럿을 볼 때 한 번만 읽는다.
#[derive(Default)]
pub struct Closed(Value);

impl Closed {
    pub fn read(s: &Store) -> Closed {
        Closed(s.get(KEY))
    }
    /// 그 일(since)이 생긴 뒤에 닫았나.
    pub fn has(&self, card: &str, since: f64) -> bool {
        self.0[card].as_f64().is_some_and(|at| at >= since)
    }
}

pub fn set(s: &Store, card: &str, closed: bool) {
    {
        let _g = s.lock();
        let mut all = s.get(KEY).as_object().cloned().unwrap_or_default();
        all.shift_remove(card);
        if closed {
            all.insert(card.into(), json!(now()));
        }
        let extra = all.len().saturating_sub(MAX);
        s.set(KEY, Value::Object(all.into_iter().skip(extra).collect()));
    }
    s.changed();
}

fn said(undo: bool) -> Res {
    Ok(json!({"ok": true, "say": if undo { BACK } else { OUT }}).into())
}

fn need(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (card, undo) = (st(&d["ref"]), d["undo"] == true);
    if !REF.is_match(card) {
        return bad(400, "닫을 수 없는 카드예요.");
    }
    threads::card::must(&app.store, rq.n(0))?;
    set(&app.store, card, !undo);
    if !undo {
        if let Some(job) = card.strip_prefix("site:").and_then(|n| n.parse().ok()) {
            crate::site::put_off(app, job);
        }
        threads::edit::seen(&app.store, rq.n(0));
    }
    said(undo)
}

/// 답을 기다리는 글을 내 차례에서 뺀다. 묻던 쪽에는 답이 없는 것으로 남는다.
fn msg(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    let undo = rq.json()?["undo"] == true;
    let (from, to) = if undo { ("closed", "waiting") } else { ("waiting", "closed") };
    let hit = s.x("UPDATE msgs SET status=?, read=1 WHERE id=? AND dir='in' AND status=? AND (expires IS NULL OR expires>?)", (to, id, from, now()));
    if hit == 0 {
        return bad(409, "이미 답했거나 끝난 물음이에요.");
    }
    if !undo {
        s.notify("clear", "", "", json!({"nids": [format!("msg-{id}")]}));
    }
    s.changed();
    said(undo)
}

/// 글 카드의 X.
pub fn msg_call(id: &Value) -> Value {
    let path = format!("/msg/{id}/close");
    json!({"path": path, "body": {}, "undo": {"path": path, "body": {"undo": true}}})
}

pub fn routes(r: &mut Router) {
    r.post("/threads/{n}/need/close", need);
    r.post("/msg/{n}/close", msg);
}

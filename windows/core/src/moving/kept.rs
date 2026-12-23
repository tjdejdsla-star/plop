//! kv 표에서 새 plop 에서도 뜻이 있는 것만. 하던 일의 사정(한도, 쉬는 때, 준 허용)은 두고 온다: 새 plop 은 처음부터 다시 잰다.
use super::old::{Old, Tally};
use crate::prelude::*;

/// 끝이 `:` 인 것은 뒤에 번호나 이름이 붙는다.
const KEEP: &str = "me memo_groups memo_tune memo_out suggest suggest_conf snippets snippets:seen remembered notif_seen flow_news firstrun \
    talk_about talk_new_at talkreply_rounds route_log route_fixes route_traces folders:choices:v1 dispatch_moves daily_last daily_made \
    watch_controls signals_conf addons_on folder:entry: folder:job: drafts: explain: execution: ship_done: sched_more: sched_runs: \
    addon_last: addon_prev: workbench:draft: roundlog: flow_sofar:";

fn keep(k: &str) -> bool {
    let fits = |p: &str| if p.ends_with(':') { k.starts_with(p) } else { k == p };
    KEEP.split_whitespace().any(fits) && !k.starts_with("drafts:want:")
}

/// 저절로 다시 하려던 일은 사람이 누를 때만 다시 하게 한다.
fn calm(k: &str, v: &str) -> Option<Value> {
    let mut rec = k.starts_with("execution:").then(|| parse(v)).filter(|r| r["state"] == "retrying")?;
    (rec["state"], rec["retry_at"]) = (json!("waiting"), Value::Null);
    rec["reason"] = json!("연결되지 않아 실행을 마치지 못했어요.");
    Some(rec)
}

pub fn fill(old: &Old, s: &Store) -> Result<Tally, String> {
    let t = old.rows("kv", |r| {
        let (k, v) = (r.s("k"), r.s("v"));
        match calm(k, v) {
            Some(rec) => s.set(k, rec),
            None if keep(k) => drop(s.x("INSERT OR REPLACE INTO kv(k,v) VALUES(?,?)", (k, v))),
            None => {}
        }
        Ok(())
    })?;
    if old.get("born").is_null() {
        s.del("born"); // 예전부터 쓰던 자료에는 이 표시가 없다. 그래야 기본값이 그때 것으로 남는다
    }
    Ok(t)
}

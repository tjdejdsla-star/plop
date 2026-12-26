//! kv 표에서 새 plop 에서도 뜻이 있는 것만. 하던 일의 사정(한도, 쉬는 때, 준 허용)은 두고 온다: 새 plop 은 처음부터 다시 잰다.
use super::old::{Old, Tally};
use crate::connectors;
use crate::prelude::*;
use crate::site::mode;

/// 끝이 `:` 인 것은 뒤에 번호나 이름이 붙는다.
const KEEP: &str = "me memo_groups memo_tune memo_out suggest suggest_conf snippets snippets:seen remembered notif_seen flow_news firstrun \
    talk_about talk_new_at talkreply_rounds route_log route_fixes route_traces folders:choices:v1 dispatch_moves daily_last daily_made \
    watch_controls signals_conf addons_on folder:entry: folder:job: drafts: explain: execution: ship_done: sched_more: sched_runs: \
    addon_last: addon_prev: workbench:draft: roundlog: flow_sofar: \
    redo due_done brain_clients presets models_custom thread_links job_links: room_sent usage_read server_offer_off selfupdate:prefs";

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

/// 지나온 과정의 설명. 다 적은 뒤에 더 한 일이면 맞지 않는 글이라 두고 온다.
fn story(s: &Store, job: i64, v: &str) {
    let (rec, done) = (parse(v), s.job(job).map_or(0.0, |j| j.f("finished")));
    if truthy(&rec["steps"]) && done > 0.0 && num(&rec["at"]) >= done {
        s.set(&crate::result::story::key(job), json!({"plan": rec["plan"], "steps": rec["steps"], "until": done as i64}));
    }
}

/// 표가 아니라 파일 하나에 적어 두던 것.
fn file(old: &Old, name: &str) -> Value {
    std::fs::read_to_string(old.dir.join(name)).map(|t| parse(&t)).unwrap_or_default()
}

pub fn fill(old: &Old, s: &Store) -> Result<Tally, String> {
    let t = old.rows("kv", |r| {
        let (k, v) = (r.s("k"), r.s("v"));
        if let Some(job) = k.strip_prefix("ship_quiet:").and_then(|n| n.parse().ok()) {
            let left = parse(v);
            if truthy(&left["what"]) {
                crate::ship::leave(s, job, st(&left["what"]), st(&left["how"]));
            }
            return Ok(());
        }
        if let Some(job) = k.strip_prefix("phasestory:").and_then(|n| n.parse().ok()) {
            story(s, job, v);
            return Ok(());
        }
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
    connectors::brought(s, &file(old, "connectors.json"));
    crate::evolve::brought(s, &file(old, "evolve.json"));
    crate::share::brought(s, &file(old, "shares.json"));
    Ok(t)
}

/// 일마다 고른 작업 자리. 옛 plop 은 파일 하나(siteopts.json)에 일의 번호와 부탁(entry)의 번호로 적었다.
/// 없으면 원본에서 바로 고치기로 고른 일을 다시 시킬 때 새 자리에서 하게 된다.
pub fn places(old: &Old, s: &Store) -> Result<(), String> {
    let all = file(old, "siteopts.json");
    if !all.is_object() {
        return Ok(());
    }
    old.rows("jobs", |j| {
        let said = [&all["jobs"][j.i("id").to_string()], &all["entries"][j.i("entry_id").to_string()]];
        if let Some(v) = said.into_iter().find_map(|v| mode::check(v).ok().flatten()) {
            mode::choose(s, j.i("id"), &v);
        }
        Ok(())
    })
    .map(|_| ())
}

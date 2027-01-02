//! 화면에 보내는 상태(GET /state, /events). 목록의 차례와 보일 칸은 여기서 정하고, 조각은 제 칸을 더한다.
use crate::app::A;
use crate::store::{report_card, Row, Store, KEEP_DONE_SEC};
use crate::util::*;
use crate::{models, pieces};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const ACTIVE: &str = "SELECT * FROM jobs WHERE parent IS NULL AND IFNULL(kind,'')!='quick'
      AND (status IN ('planning','queued','running','failed') OR (status='done' AND finished>?))
    ORDER BY (status='done') DESC, (status='running') DESC, pos";
const RECENT: &str = "SELECT d.*, j.created jcreated, j.pick jpick, j.engine, j.model, j.session_id, j.started, j.finished, j.status,
           j.rate jrate, j.report jreport, j.handoff jhandoff
    FROM done d LEFT JOIN jobs j ON j.id=d.job_id ORDER BY d.at DESC,d.id DESC LIMIT 30";
/// 요즘 것보다 앞의 결과. 하나 더 읽어 뒤가 있는지 본다
const OLDER: &str = "SELECT d.*, j.created jcreated, j.pick jpick, j.engine, j.model, j.session_id, j.started, j.finished, j.status,
           j.rate jrate, j.report jreport, j.handoff jhandoff
    FROM done d LEFT JOIN jobs j ON j.id=d.job_id WHERE (d.at,d.id) < (SELECT at,id FROM done WHERE id=?1) ORDER BY d.at DESC,d.id DESC LIMIT 31";

/// 일마다 이어 시킨 말의 때를 적어 두는 자리(이어 말하기가 적는다)
pub const ROUNDS: &str = "talkreply_rounds";

/// 전체 상태. 조각이 다듬은 것까지.
pub fn full(app: &A) -> Map<String, Value> {
    let mut out = core(&app.store);
    for p in pieces::PIECES {
        pieces::safely(p.name, "상태 만들기", || (p.state)(app, &mut out));
    }
    link_waiting_jobs(&mut out);
    out
}

/// 한 대화에서 앞 일을 기다리는 경우에만 홈에서 한 줄로 묶는다.
/// 기록과 작업 순서는 바꾸지 않는다. 두 목록의 상태가 다르거나 병렬 실행 중이면 따로 둔다.
fn link_waiting_jobs(out: &mut Map<String, Value>) {
    let Some(threads) = out.get("inbox").and_then(|v| v["running"].as_array()) else { return };
    let Some(jobs) = out.get("jobs").and_then(Value::as_array) else { return };
    if !jobs.iter().any(|j| j["wait_why"] == crate::work::waits::SAME_THREAD) {
        return;
    }
    let slots: HashMap<_, _> = jobs
        .iter()
        .enumerate()
        .filter_map(|(i, j)| {
            let id = j["id"].as_i64()?;
            let free = ["failed", "waiting", "held"].iter().all(|&key| j[key] != true);
            (id > 0 && free).then_some((id, i))
        })
        .collect();
    let mut chains = Vec::new();
    for t in threads {
        let Some(steps) = t["steps"].as_array() else { continue };
        let mut runs = steps.iter().filter(|s| s["s"] == "r");
        let Some(id) = runs.next().and_then(|s| s["job"].as_i64()) else { continue };
        let Some(&first) = slots.get(&id) else { continue };
        if runs.next().is_some() || jobs[first]["status"] != "running" {
            continue;
        }
        let rest: HashSet<_> = steps
            .iter()
            .filter(|s| s["s"] == "w")
            .filter_map(|s| slots.get(&s["job"].as_i64()?).copied())
            .filter(|&i| jobs[i]["status"] == "queued" && jobs[i]["wait_why"] == crate::work::waits::SAME_THREAD)
            .collect();
        if !rest.is_empty() {
            chains.push((first, id, st(&t["title"]).trim().to_owned(), rest));
        }
    }
    let Some(jobs) = out.get_mut("jobs").and_then(Value::as_array_mut) else { return };
    for (first, id, title, rest) in chains {
        jobs[first]["next_count"] = json!(rest.len());
        if !title.is_empty() {
            jobs[first]["thread_title"] = json!(title);
        }
        for i in rest {
            jobs[i]["after_job"] = json!(id);
        }
    }
}

fn core(s: &Store) -> Map<String, Value> {
    let _g = s.lock(); // 한 시점의 것을 함께 읽는다
    let active = s.q(ACTIVE, [now() - KEEP_DONE_SEC]);
    let recent = s.q(RECENT, []);
    let pending = s.q("SELECT * FROM asks WHERE status='pending' ORDER BY id", []);
    let waiting: HashSet<i64> = pending.iter().filter(|a| a.b("blocking")).map(|a| a.i("job_id")).collect();
    let topics = topics(s, active.iter().map(|j| j.i("id")).chain(recent.iter().filter_map(|r| r.oi("job_id"))));
    let jobs: Vec<Value> = active.into_iter().map(|r| job_card(s, crate::store::decode_job(r), &waiting)).collect();
    let asks: Vec<Value> =
        pending.iter().filter(|a| a.of("expires").is_none_or(|e| now() < e) && !crate::lastask::waiting_for_pick(s, a)).map(|a| s.ask_card(a)).collect();
    let v = json!({
        "jobs": jobs, "asks": asks, "done": done_cards(s, &recent, &topics),
        "usage": {"week": null, "five": null, "gemini": 0, "days": s.done_days(7)},
        "talk": s.talk_list(60), "mine": s.mine_list(), "worker": "idle", "msgs": s.msg_list(40, None),
        "agents": s.agent_list(), "today": s.today_get(None), "feedback": s.feedback_list(None, 14.0, 20),
        "links": crate::conf::get()["links"], // 사람이 설정 파일에 적어 둔 Mac 화면 주소(screen)
    });
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

fn done_cards(s: &Store, rows: &[Row], topics: &HashMap<i64, String>) -> Vec<Value> {
    let (mut seen, rounds) = (HashSet::new(), s.get(ROUNDS));
    let one = |r: &Row| {
        let mut d = done_card(r, seen.insert(r.i("job_id")), topics);
        if let Some(sec) = took(r, &rounds) {
            d["took"] = json!(sec);
        }
        d
    };
    rows.iter().map(one).collect()
}

/// 이 결과(done_id)보다 앞의 결과 서른 개. 상태의 done[] 과 같은 꼴이다. 만든 것을 끝까지 넘겨 볼 때 쓴다.
pub fn older(app: &A, before: i64) -> Value {
    let s = &app.store;
    let mut rows = s.q(OLDER, [before]);
    let more = rows.len() > 30;
    rows.truncate(30);
    let topics = topics(s, rows.iter().filter_map(|r| r.oi("job_id")));
    let mut out = Map::from_iter([("done".to_string(), json!(done_cards(s, &rows, &topics)))]);
    crate::result::done::state(app, &mut out);
    out.retain(|k, _| k == "done");
    out.insert("more".into(), json!(more));
    Value::Object(out)
}

/// 일 번호 → 그 스레드의 프로젝트 이름(없으면 "").
fn topics(s: &Store, ids: impl Iterator<Item = i64>) -> HashMap<i64, String> {
    let ids: Vec<String> = ids.map(|i| i.to_string()).collect();
    if ids.is_empty() {
        return HashMap::new();
    }
    let sql = format!(
        "SELECT i.ref,t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND t.state!='hidden' AND i.ref IN ({})",
        ids.join(",")
    );
    s.q(&sql, []).iter().map(|r| (r.i("ref"), r.s("project").to_string())).collect()
}

fn job_card(s: &Store, j: Row, waiting: &HashSet<i64>) -> Value {
    let mut d = s.job_public(&j);
    if waiting.contains(&j.i("id")) {
        d["waiting"] = json!(true);
    }
    d
}

/// 맡긴 때부터(이어 시킨 결과는 그 말을 한 때부터) 끝난 때까지 걸린 초. 결과를 보고 쉰 시간은 세지 않는다.
fn took(r: &Row, rounds: &Value) -> Option<i64> {
    let at = r.f("at");
    let again = rounds[r.i("job_id").to_string()].as_array().into_iter().flatten().map(|x| num(&x["at"]));
    again.chain(r.of("jcreated")).filter(|b| *b > 0.0 && *b <= at).reduce(f64::max).map(|b| (at - b).round() as i64)
}

/// 끝난 일 한 줄. latest 는 그 일의 마지막 결과인가(보고는 마지막 것에만 맞다).
pub fn done_card(r: &Row, latest: bool, topics: &HashMap<i64, String>) -> Value {
    let at = r.f("at");
    let mut d = json!({"title": r.s("title"), "at": hm(at), "day": day(at), "cat": r.s("cat")});
    if let Some(id) = r.oi("job_id") {
        d["id"] = json!(id);
    }
    for k in ["path", "summary"] {
        if let Some(v) = r.os(k) {
            d[k] = json!(v);
        }
    }
    let mut with = r.clone();
    with.set("pick", r.v("jpick").clone());
    let pick = models::display_pick(&with);
    if truthy(&pick) {
        let keep = ["engine", "label", "why", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of"];
        let m: Map<String, Value> = keep.iter().filter(|k| !pick[**k].is_null()).map(|k| (k.to_string(), pick[*k].clone())).collect();
        d["pick"] = Value::Object(m);
    }
    if r.b("jrate") {
        d["rate"] = r.v("jrate").clone();
    }
    match topics.get(&r.i("job_id")).map(String::as_str) {
        Some("") => {}
        Some(t) => d["topic"] = json!(t),
        None => {
            if let Some(t) = r.os("topic") {
                d["topic"] = json!(t);
            }
        }
    }
    d["notif_stamp"] = json!(fmt("%Y-%m-%d %H:%M:%S", at));
    if r.b("fresh") {
        d["fresh"] = json!(true); // 아직 열어 보지 않았다
    }
    d["done_id"] = json!(r.i("id"));
    if latest && ["done", "canceled"].contains(&r.s("status")) {
        let rep = report_card(r.v("jreport"));
        if !rep.is_null() {
            d["report"] = rep; // 끝남 카드: 한 일 한 문장과 전후
        }
    }
    d
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    fn sample() -> Value {
        let why = crate::work::waits::SAME_THREAD;
        json!({"jobs":[
            {"id":7,"status":"running","title":"먼저"},
            {"id":8,"status":"queued","wait_why":why},
            {"id":9,"status":"queued","wait_why":"다른 대기"},
            {"id":10,"status":"queued","wait_why":why}
        ],"inbox":{"running":[
            {"title":"버튼 소리와 진동","steps":[{"job":7,"s":"r"},{"job":8,"s":"w"},{"job":9,"s":"w"}]},
            {"title":"버튼 소리와 진동","steps":[{"job":10,"s":"w"}]}
        ]}})
    }

    #[test]
    fn links_by_thread_and_queue_order_not_title() {
        let mut out = sample();
        link_waiting_jobs(out.as_object_mut().unwrap());
        let rows = &out["jobs"];
        assert_eq!(rows.as_array().unwrap().len(), 4);
        assert_eq!(rows[0]["title"], "먼저");
        assert_eq!(rows[0]["thread_title"], "버튼 소리와 진동");
        assert_eq!(rows[0]["next_count"], 1);
        assert_eq!(rows[1]["after_job"], 7);
        assert!(rows[2]["after_job"].is_null() && rows[3]["after_job"].is_null());
    }

    #[test]
    fn parallel_waiting_finished_and_stale_remain_independent() {
        for case in 0..6 {
            let mut out = sample();
            match case {
                0 => out["inbox"]["running"][0]["steps"][2]["s"] = json!("r"),
                1 => out["jobs"][0]["status"] = json!("done"),
                2 => out["jobs"][1]["waiting"] = json!(true),
                3 => out["jobs"][0]["held"] = json!(true),
                4 => out["jobs"][1]["status"] = json!("running"),
                _ => out["inbox"] = Value::Null,
            }
            let before = out.clone();
            link_waiting_jobs(out.as_object_mut().unwrap());
            assert_eq!(out, before);
        }
    }
}

//! 시작해도 되는지 묻는 카드(시작 전, server/brief.py). 새로 만드는 큰 일은 시작하기 전에 무엇을 만들지 몇 줄로 보이고 한 번 묻는다.
//! 답할 때까지 그 일을 세워 두고, 담아 두기로 하면 그만두고 맡긴 말을 메모에 담는다.
//! 답 없이 기한이 지나면 하던 일에 닿는 것은 그대로 시작하고, 하던 일과 거리가 먼 곁가지는 메모에 담는다.
use super::missions::Mission;
use crate::permissions::{wait_min, START};
use crate::prelude::*;
use crate::store::NewAsk;
use crate::usage::estimate::{self, Part};
use crate::{talk, voice};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub const WAIT: &str = "시작해도 되는지 답을 기다려요";
const TITLE: &str = "이대로 시작할까요?";
/// 사람이 앞에 있을 때 들어오는 길. 예약과 신호, 메신저로 온 일은 묻느라 멈춰 서지 않는다
const FACED: [&str; 3] = ["hub", "phone", "shortcut"];
const LINE: usize = 80;
/// 길어도 이만큼(분)이면 묻지 않고 바로 한다. 설정 brief {"on": true, "short_min": 10}
const SHORT_MIN: f64 = 10.0;

static NOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"바로\s*(해|시작|만들|진행)|묻지\s*(말|않)").unwrap());

fn key(job: i64) -> String {
    format!("brief:{job}")
}

/// 카드에서 이미 '지금 하기'로 고른 일이라 다시 묻지 않는다.
pub fn chosen(s: &Store, job: i64) {
    s.set(&key(job), json!({"chosen": true}));
}

/// 아직 답하지 않은 일들.
pub fn unsaid(s: &Store) -> HashSet<i64> {
    s.q("SELECT job_id FROM asks WHERE status='pending' AND kind=? AND job_id IS NOT NULL", [START]).iter().map(|r| r.i("job_id")).collect()
}

/// 나누는 AI 가 적은 것(it)을 보고, 새로 만드는 큰 일이면 시작 전 물음을 세운다. 한 일에 한 번만.
/// 미션으로 나누기 앞에 불러야 앞선 미션이 답을 기다리지 않고 나서는 일이 없다.
pub fn ask(app: &A, job: i64, it: &Value, missions: &[Mission], review: bool) {
    let (s, cfg) = (&app.store, conf::get());
    let Some(j) = s.job(job) else { return };
    let entry = j.oi("entry_id").and_then(|e| s.entry(e)).unwrap_or_default();
    let faced = FACED.contains(&entry.s("src")) && !truthy(&s.get(&format!("reqcap:entry:{}", entry.i("id"))));
    if cfg["brief"]["on"] == false || it["make"] != true || !faced || !s.get(&key(job)).is_null() || NOW.is_match(j.s("raw")) {
        return;
    }
    let time = estimate::of(s, &parts(&j, missions, review));
    if time.hi <= cfg["brief"]["short_min"].as_f64().unwrap_or(SHORT_MIN) * 60.0 {
        return;
    }
    // 곁가지라고 분명히 적었을 때만 담아 두기를 앞세운다. 모르면 맡긴 말대로 시작하는 쪽이 바탕이다
    let near = it["side"] != true;
    let after = if near { "그대로 시작해요." } else { "시작하지 않고 메모에 담아 둬요." };
    let mut side = json!({"near": near});
    if let Some(why) = said(&it["side_why"]) {
        side["why"] = json!(why);
    }
    let mut rows = rows(&j, it, missions);
    rows.push(json!({"k": "걸릴 시간", "v": time.text()}));
    rows.extend(said(&it["brief"]["undo"]).map(|v| json!({"k": "되돌리기", "v": v})));
    rows.push(json!({"k": "답이 없으면", "v": after}));
    s.set(&key(job), json!({"near": near}));
    s.add_ask(NewAsk {
        kind: START.into(),
        title: TITLE.into(),
        what: rows.iter().map(|r| format!("{}: {}", st(&r["k"]), st(&r["v"]))).collect::<Vec<_>>().join("\n"),
        from: j.s("title").into(),
        job: Some(job),
        timeout: Some(wait_min(&cfg) as f64 * 60.0),
        more: json!({"say": rows[0]["v"], "brief": rows, "side": side, "yes_label": "시작", "no_label": "담아 두기"}),
        ..NewAsk::default()
    });
}

fn said(v: &Value) -> Option<String> {
    let line = head(&one_line(st(v)), LINE);
    (!line.is_empty()).then(|| voice::polish(&line, true))
}

/// 만들 것, 더 나은 길, 바뀌는 곳, 끝의 기준, 나눔. 적지 않은 것은 뺀다.
fn rows(j: &Row, it: &Value, missions: &[Mission]) -> Vec<Value> {
    let b = &it["brief"];
    let checks: Vec<String> = it["checks"].as_array().into_iter().flatten().filter_map(said).take(4).collect();
    let steps: Vec<&str> = missions.iter().map(|m| m.title.as_str()).collect();
    let row = |k: &str, v: Option<String>| v.filter(|v| !v.is_empty()).map(|v| json!({"k": k, "v": v}));
    let goal = said(&b["goal"]).unwrap_or_else(|| j.s("title").into());
    [
        row("만들 것", Some(goal)),
        row("더 나은 길", said(&b["better"])),
        row("바뀌는 곳", said(&b["scope"])),
        row("끝의 기준", Some(checks.join(" · "))),
        row("나눔", Some(steps.join(" → "))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn parts(j: &Row, missions: &[Mission], review: bool) -> Vec<Part> {
    let mut all: Vec<Part> = missions.iter().map(|m| Part { need: m.need.clone().unwrap_or_default(), after: m.after.clone(), ..Part::default() }).collect();
    if all.is_empty() {
        let engine = st(&j.json("pick")["engine"]).into();
        all.push(Part { engine, need: j.s("need").into(), size: j.s("size").into(), after: vec![] });
    }
    if review {
        all.push(Part { size: "review".into(), after: vec![all.len() - 1], ..Part::default() });
    }
    all
}

/// 답 없이 기한이 지난 물음을 정리한다(줄을 돌 때마다). 곁가지는 메모에 담고 그 스레드에 말해 둔다.
pub fn lapse(app: &A) {
    let s = &app.store;
    for a in s.q("SELECT id, job_id FROM asks WHERE kind=? AND status='expired' AND note IS NULL AND job_id IS NOT NULL", [START]) {
        let job = a.i("job_id");
        let far = s.get(&key(job))["near"] == false;
        s.x("UPDATE asks SET note=? WHERE id=?", (if far { "메모에 담음" } else { "그대로 시작" }, a.i("id")));
        if let Some(say) = far.then(|| put_aside(app, job)).flatten() {
            talk::tell(app, job, &format!("답이 없어 시작하지 않았어요. {say}"), Value::Null);
        }
    }
}

/// 지금은 시작하지 않는다. 어디에 담았는지 말한다.
pub fn put_aside(app: &A, job: i64) -> Option<String> {
    let s = &app.store;
    // 나눈 일은 미션이 하나도 나서지 않았을 때만
    let still = |j: &Row| match j.s("kind") {
        "project" => s.children(job).iter().all(|k| k.s("status") == "queued"),
        _ => ["planning", "queued"].contains(&j.s("status")),
    };
    let j = s.job(job).filter(still)?;
    super::cancel(app, job).then(|| crate::memo::put(app, j.s("raw")))
}

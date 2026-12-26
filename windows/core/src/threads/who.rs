//! 이 일을 누가(AI·모델·노력) 했고, 어떤 단계로 하는지. 스레드 카드와 상세가 함께 쓴다(server/dispatch.py job_model_meta, job_plan_steps).
use crate::models;
use crate::store::{plan_of, Row, Store};
use crate::util::*;
use serde_json::{json, Map, Value};

/// "claude-…-high" 처럼 모델 이름 끝에 노력이 붙은 것도 읽는다.
fn effort_word(effort: &str, model: &str) -> &'static str {
    match models::effort_label(&effort.trim().to_lowercase()) {
        "" => model.trim().to_lowercase().rsplit_once('-').map_or("", |(_, tail)| models::effort_label(tail)),
        l => l,
    }
}

fn first<'a>(words: &[&'a str]) -> &'a str {
    words.iter().map(|w| w.trim()).find(|w| !w.is_empty()).unwrap_or("")
}

/// 맡은 AI 의 갈래(ai)와 모델·노력 이름. 모르면 빈 것.
pub fn meta(j: &Row) -> Map<String, Value> {
    let pick = models::display_pick(j);
    let engine = first(&[j.s("engine"), st(&pick["engine"])]);
    let model = first(&[j.s("model"), st(&pick["model"])]);
    let ai = models::family(engine, model);
    let mut out = Map::new();
    if ai == "tool" {
        return out;
    }
    out.insert("ai".into(), json!(ai));
    let label = match st(&pick["model_label"]).trim() {
        "" if ai == "codex" => models::codex_label(model),
        "" => models::label(engine, model),
        l => l.to_string(),
    };
    let effort = match st(&pick["effort_label"]).trim() {
        "" => effort_word(first(&[st(&pick["effort"]), j.s("effort")]), model),
        l => l,
    };
    for (k, v) in [("model", label.as_str()), ("effort", effort)] {
        if !v.is_empty() {
            out.insert(k.into(), json!(v));
        }
    }
    out
}

/// 비어 있는 칸만 채운다.
pub fn fill(to: &mut Value, from: &Map<String, Value>) {
    for (k, v) in from {
        if !truthy(&to[k]) {
            to[k] = v.clone();
        }
    }
}

/// Codex 는 옛 앱의 한 줄에도 모델 이름을 함께 적는다.
pub fn codex_line(name: &str, text: &str) -> String {
    ["Codex", name, text].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// Codex 가 맡은 줄이면 갈래와 모델을 붙인다. detail 이면 지금 하는 것·요약 앞에도 이름을 적는다.
pub fn annotate(step: &mut Value, j: &Row, detail: bool) {
    let pick = models::display_pick(j);
    if !st(&pick["engine"]).to_lowercase().contains("codex") {
        return;
    }
    let name = st(&pick["model_label"]).to_string();
    step["ai"] = json!("codex");
    step["model"] = json!(name);
    let key = match st(&step["s"]) {
        "r" => "now",
        "d" => "sum",
        _ => return,
    };
    if detail {
        step[key] = json!(codex_line(&name, st(&step[key])));
    }
}

/// 지금 차례의 단계 목록. 이어서 시킨 차례가 진행 중이면 그 차례의 단계만.
pub fn plan_steps(s: &Store, j: &Row) -> Vec<Value> {
    let plan = if j.s("kind") == "project" {
        s.job_public(j)["plan"].as_array().cloned().unwrap_or_default()
    } else {
        let mut p = plan_of(j);
        crate::store::fill_step_meta(&mut p, &models::display_pick(j));
        p
    };
    let round = |p: &Value| int(&p["followup"]);
    let live = plan.iter().filter(|p| round(p) > 0 && p["s"] != "d").map(round).max();
    plan.iter().filter(|p| !st(&p["t"]).trim().is_empty() && live.is_none_or(|r| round(p) == r)).map(plan_step).collect()
}

fn plan_step(p: &Value) -> Value {
    let mut row = json!({"t": head(&one_line(st(&p["t"])), 60), "s": p["s"].as_str().unwrap_or("w")});
    let who = first(&[st(&p["engine"]), st(&p["who"])]);
    let model = st(&p["model"]);
    let ai = models::family(who, model);
    if ai != "tool" {
        row["ai"] = json!(ai);
        row["engine"] = json!(ai);
    }
    if truthy(&p["who"]) {
        row["who"] = p["who"].clone();
    }
    let label = match st(&p["model_label"]).trim() {
        "" if model.is_empty() => String::new(),
        "" if ai == "codex" => models::codex_label(model),
        "" => models::label(who, model),
        l => l.to_string(),
    };
    let effort = first(&[st(&p["effort_label"]), effort_word(st(&p["effort"]), model)]);
    for (k, v) in [("model", label.as_str()), ("effort", effort)] {
        if !v.is_empty() {
            row[k] = json!(v);
        }
    }
    if truthy(&p["followup"]) {
        row["followup"] = json!(int(&p["followup"]));
    }
    row
}

/// 어떤 AI 가 무엇을 했나(돌린 기록에서). 이어진 같은 것은 한 줄로.
pub fn run_steps(j: &Row, runs: &[Row]) -> Vec<Value> {
    let pick = models::display_pick(j);
    let picked = st(&pick["model_label"]);
    let last_work = runs.iter().rposition(|r| ["work", "followup", "review", "mission"].contains(&r.s("kind")));
    let mut out: Vec<Value> = vec![];
    for (i, r) in runs.iter().enumerate() {
        let (engine, model) = (r.s("engine"), r.s("model"));
        let same = engine == st(&pick["engine"]);
        let mut label = if models::family(engine, model) == "codex" {
            // 지금 세션의 모델 이름을 앞선 차례나 별도의 검토에 소급하지 않는다
            let current = last_work == Some(i) && j.s("status") != "running" && same;
            match (model.is_empty(), current && !picked.is_empty()) {
                (false, _) => models::codex_label(model),
                (_, true) => picked.to_string(),
                _ => "모델 미확인".into(),
            }
        } else {
            models::label(engine, if model.is_empty() && engine == j.s("engine") { j.s("model") } else { model })
        };
        if ["Claude", "Gemini"].contains(&label.as_str()) && !picked.is_empty() && same {
            label = picked.to_string(); // 기본 모델로 돈 기록은 고를 때 적어 둔 이름으로
        }
        let what = step_word(r.os("kind").unwrap_or("work"));
        if out.last().is_some_and(|l| l["what"] == what && l["model"] == label) {
            continue;
        }
        out.push(json!({"what": what, "ai": models::family(engine, model), "model": label}));
    }
    let engine = st(&pick["engine"]);
    if !engine.is_empty() && (out.is_empty() || (j.s("status") == "running" && engine.to_lowercase().contains("codex"))) {
        let model = st(&pick["model"]);
        let label = if picked.is_empty() { models::label(engine, model) } else { picked.to_string() };
        let planned = ["planning", "queued"].contains(&j.s("status"));
        out.push(json!({"what": "하기", "ai": models::family(engine, model), "model": label, "planned": planned}));
    }
    out
}

fn step_word(kind: &str) -> &'static str {
    match kind {
        "plan" => "알아듣기",
        "followup" => "이어서 하기",
        "review" => "검토",
        "gate" => "보고 다듬기",
        "verify" => "직접 확인",
        "criteria" => "끝의 기준 정하기",
        "watch" => "영상 보기",
        "quick" | "talk" => "답하기",
        "mission" => "나눠 하기",
        _ => "하기",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(v: Value) -> Row {
        Row(v.as_object().cloned().unwrap_or_default())
    }

    #[test]
    fn a_job_says_who_did_it() {
        let j = job(json!({"engine": "claude", "model": "claude-opus-5-6", "effort": "high", "status": "done"}));
        assert_eq!(Value::Object(meta(&j)), json!({"ai": "claude", "model": "Opus", "effort": "높음"}));
        assert!(meta(&job(json!({"status": "queued"}))).is_empty());
    }

    #[test]
    fn only_the_running_round_shows_its_steps() {
        let s = crate::store::memory_store();
        let j = job(json!({"id": 1, "status": "running", "plan": [{"t": "처음", "s": "d"}, {"t": "이어서", "s": "c", "followup": 1}]}));
        let steps = plan_steps(&s, &j);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0]["t"], "이어서");
    }

    #[test]
    fn repeated_runs_become_one_line() {
        let j = job(json!({"engine": "claude", "status": "done"}));
        let runs: Vec<Row> = ["plan", "work", "work"].iter().map(|k| job(json!({"kind": k, "engine": "claude", "model": "opus"}))).collect();
        let steps = run_steps(&j, &runs);
        assert_eq!(steps.iter().map(|x| st(&x["what"])).collect::<Vec<_>>(), ["알아듣기", "하기"]);
    }
}

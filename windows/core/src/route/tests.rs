//! 파이썬 판과 같은 부탁에 같은 답이 나오나. gold.json 은 server/route.py 를 직접 불러 만든 [부탁, 답] 표다.
use super::alloc::{History, Pace, Past, State};
use super::*;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

fn ai(name: &str) -> Ai {
    let gemini = [
        "gemini-4-hydrogen-low",
        "gemini-4-neon-medium",
        "gemini-4-neon-high",
        "gemini-4-neon-xhigh",
        "gemini-4-carbon-low",
        "gemini-4-carbon-medium",
        "gemini-4-carbon-high",
    ];
    let (label, kind, auth, models): (_, _, _, &[&str]) = match name {
        "claude" => ("Claude", "claude_code", Auth::Subscription, &["fable", "opus", "sonnet", "haiku"]),
        "gemini" => ("Gemini", "agy", Auth::Subscription, &gemini),
        "codex" => ("Codex", "codex", Auth::Subscription, &["gpt-6-astra"]),
        "local" => ("로컬 모델", "openai", Auth::Local, &["qwen3-26b"]),
        _ => ("열쇠 AI", "openai", Auth::Key, &["big-large"]),
    };
    let models = Some(models.iter().map(|m| m.to_string()).collect());
    Ai { name: name.into(), label: label.into(), kind: kind.into(), auth, models, conf: Value::Null }
}

fn numbers(v: &Value) -> HashMap<String, f64> {
    v.as_object().into_iter().flatten().map(|(k, x)| (k.clone(), num(x))).collect()
}

fn pace(v: &Value) -> Pace {
    let state = match st(&v[0]) {
        "tight" => State::Tight,
        "crit" => State::Crit,
        _ => State::Reserve,
    };
    Pace { state, pct: int(&v[1]), name: st(&v[2]).into(), ratio: 0.0 }
}

fn history(v: &Value) -> History {
    let one = |h: &Value| {
        let p = Past {
            kind: st(&h[0]).into(),
            need: st(&h[1]).into(),
            feel: truthy(&h[2]),
            level: int(&h[3]),
            step: int(&h[4]) as usize,
            marks: st(&h[5]).split(',').map(String::from).collect(),
        };
        vec![p; int(&h[6]) as usize]
    };
    History::of(&v.as_array().into_iter().flatten().flat_map(one).collect::<Vec<_>>())
}

fn picks(c: &Value) -> Vec<Pick> {
    let want = Want {
        text: st(&c["text"]).into(),
        need: c["need"].clone(),
        size: st(&c["size"]).into(),
        level: st(&c["level"]).into(),
        uses: st(&c["uses"]).into(),
        redo: int(&c["redo"]),
        stuck: truthy(&c["stuck"]),
        quick: truthy(&c["quick"]),
        effort: c["effort"].as_str().map(String::from),
        ..Default::default()
    };
    let rules = Rules::of(&json!({"save": c["save"], "mode": c["mode"]}));
    let paces = c["pace"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), pace(v))).collect();
    let need = Need { save: rules.save.clone(), pace: paces, past: Arc::new(history(&c["hist"])), ..need::read(&want) };
    let split = |k: &String| k.split_once('|').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
    let facts = Facts {
        used: numbers(&c["used"]),
        load: numbers(&c["load"]),
        learned: numbers(&c["learned"]).iter().map(|(k, v)| (split(k), *v)).collect(),
        stick: c["stick"].as_str().map(String::from),
        ..Default::default()
    };
    let role = match st(&c["role"]) {
        "talk" => Role::Talk,
        "plan" => Role::Plan,
        _ => Role::Work,
    };
    let seats = c["ais"].as_array().unwrap().iter().map(|n| (ai(st(n)), String::new())).collect();
    Chooser { role, want: &want, need, facts, rules, waiting: false, away: vec![] }.run(seats, None)
}

fn differs(c: &Value, gold: &Value) -> Option<String> {
    let got = picks(c);
    let p = &got[0];
    let order: Vec<String> = got.iter().enumerate().map(|(i, p)| if i == 0 { p.engine.clone() } else { format!("{}:{}", p.engine, p.model) }).collect();
    let step = if p.alloc.is_null() { Value::Null } else { json!([p.alloc["step"], p.alloc["base"]]) };
    let mine = json!({"order": order, "why": p.why, "by": p.by, "effort": p.effort, "how": p.how, "model": p.model, "model_label": p.model_label, "need": p.need, "step": step});
    let mut want = gold.clone();
    want["why"] = json!(st(&gold["why"]).replace("Mac 의", pc!("PC 의")));
    // 노력까지 정한 뒤의 첫 모델은 model 칸에서 본다. 넘길 차례의 모델은 노력을 정하기 앞의 것이다
    let first = st(&gold["order"][0]).split(':').next().unwrap_or("").to_string();
    want["order"][0] = json!(first);
    let same_order = c["effort"].is_null() || mine["order"].as_array().map(Vec::len) == want["order"].as_array().map(Vec::len);
    let keys = ["why", "by", "effort", "how", "model", "model_label", "need", "step"];
    let bad: Vec<&str> = keys
        .into_iter()
        .filter(|k| mine[*k] != want[*k])
        .chain((!same_order || c["effort"].is_null() && mine["order"] != want["order"]).then_some("order"))
        .collect();
    (!bad.is_empty()).then(|| format!("{bad:?}\n  부탁 {c}\n  파이썬 {want}\n  여기   {mine}"))
}

fn compare(text: &str) {
    let list = parse(text);
    let list = list.as_array().unwrap();
    let bad: Vec<String> = list.iter().filter_map(|x| differs(&x[0], &x[1])).collect();
    assert!(bad.is_empty(), "{} 개 가운데 {} 개가 달라요\n{}", list.len(), bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn picks_the_same_ai_as_the_mac_app() {
    compare(include_str!("gold.json"));
}

/// 더 큰 표가 있으면 그것도 견준다: PLOP_GOLD=파일 cargo test
#[test]
fn picks_the_same_ai_in_a_larger_table() {
    if let Some(t) = std::env::var_os("PLOP_GOLD").and_then(|p| std::fs::read_to_string(p).ok()) {
        compare(&t);
    }
}

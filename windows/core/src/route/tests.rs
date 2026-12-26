//! 파이썬 판과 같은 부탁에 같은 답이 나오나. gold.json 은 gold.py 가 server/route.py 를 직접 불러 만든 [부탁, 답] 표다.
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
        "codex" => ("Codex", "codex", Auth::Subscription, &["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6-luna"]),
        "local" => ("로컬 모델", "openai", Auth::Local, &["qwen3-26b"]),
        _ => ("열쇠 AI", "openai", Auth::Key, &["big-large"]),
    };
    let models = Some(models.iter().map(|m| m.to_string()).collect());
    Ai { name: name.into(), label: label.into(), kind: kind.into(), auth, models, efforts: HashMap::new(), conf: Value::Null, linked: false }
}

#[test]
fn an_effort_the_model_lacks_falls_to_the_next_lower_one() {
    let g = ai("gemini");
    let got = ["max", "high", "medium", "low"].map(|e| g.with_effort("gemini-4-neon-medium", e));
    assert_eq!(got, ["gemini-4-neon-xhigh", "gemini-4-neon-high", "gemini-4-neon-medium", "gemini-4-neon-medium"]);
    let mut c = ai("codex");
    assert_eq!(c.fit_effort("gpt-6.2-sol", "max"), "max", "모르면 고른 대로");
    c.efforts.insert("gpt-6.2-sol".into(), ["low", "high"].map(String::from).to_vec());
    assert_eq!(["max", "medium", "low"].map(|e| c.fit_effort("gpt-6.2-sol", e)), ["high", "low", "low"]);
}

#[test]
fn only_strong_models_can_finish() {
    let list =
        ["fable", "claude-opus-5-6", "sonnet", "haiku", "gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra", "gemini-4-neon", "gemini-4-carbon", "gemma", ""];
    let strong: Vec<&str> = list.into_iter().filter(|m| cards::finishes(m)).collect();
    assert_eq!(strong, ["fable", "claude-opus-5-6", "gpt-6.3-astra", "gpt-6.2-sol", "gemini-4-neon"]);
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

#[test]
fn a_page_that_must_be_pressed_goes_to_an_ai_with_hands() {
    let first = |uses: &str, ais: Value| {
        let p = picks(&json!({"text": "장바구니에 담아 줘", "need": "files", "size": "light", "level": "easy", "uses": uses, "ais": ais})).remove(0);
        (p.engine, p.why)
    };
    let (engine, why) = first("hands", json!(["gemini", "claude"]));
    assert_eq!(engine, "claude", "{why}");
    assert_eq!(first("hands", json!(["gemini"])).0, "gemini", "누를 줄 아는 AI 가 없으면 있는 AI 가 할 수 있는 데까지 한다");
}

#[test]
fn an_ai_linked_to_chrome_may_press_too() {
    for name in ["codex", "gemini"] {
        assert!(ai(name).card("").hands != Some(true) && Ai { linked: true, ..ai(name) }.card("").hands == Some(true), "{name}");
    }
}

/// 더 큰 표가 있으면 그것도 견준다: PLOP_GOLD=파일 cargo test
#[test]
fn picks_the_same_ai_in_a_larger_table() {
    if let Some(t) = std::env::var_os("PLOP_GOLD").and_then(|p| std::fs::read_to_string(p).ok()) {
        compare(&t);
    }
}

/// 이은 AI 의 조합 15가지와 한도로 쉬는 경우 모두, 갈래 다섯(Mac 판과 같은 표 talk.json)
#[test]
fn every_mix_of_ais_answers_in_the_order_of_the_table() {
    let said = [
        ("plain", "커피 원두 어떻게 보관해", ""),
        ("look", "오늘 서울 날씨 어때", ""),
        ("see", "이 사진 뭐로 보여?\n\n[첨부]\n- 사진: /tmp/a.png", ""),
        ("hear", "이 영상 무슨 내용이야 https://youtu.be/abcdefghijk", "web,hear"),
        ("long", "이 보고서 읽고 요약해 줘", ""),
    ];
    let table = parse(include_str!("talk.json"));
    let mut bad = vec![];
    for case in table["cases"].as_array().unwrap() {
        let (have, rest) = (st(&case["have"]), st(&case["rest"]));
        let of = |tired: bool| {
            let mine = have.split(' ').filter(|n| rest.split(' ').any(|r| r == *n) == tired);
            mine.map(|n| (ai(n), String::new())).collect::<Vec<_>>()
        };
        for (kind, text, uses) in said {
            let want = Want { text: text.into(), uses: uses.into(), ..Default::default() };
            let (need, rules) = (need::read(&want), Rules::of(&Value::Null));
            let chooser = Chooser { role: Role::Talk, want: &want, need, facts: Facts::default(), rules, waiting: false, away: of(true) };
            let got = chooser.line_up(of(false), None).iter().map(|p| p.engine.clone()).collect::<Vec<_>>().join(" ");
            if got != st(&case[kind]) {
                bad.push(format!("{have} / 쉼 {rest} / {kind}: {} 여야 하는데 {got}", st(&case[kind])));
            }
        }
    }
    assert!(bad.is_empty(), "{} 가지가 달라요\n{}", bad.len(), bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

/// 거의 다 쓴 구독 AI 는 다른 구독 AI 뒤, 내 컴퓨터의 AI 앞. 사용자가 적은 차례는 표보다 앞
#[test]
fn a_nearly_spent_ai_answers_after_the_others() {
    let line = |pct: i64, mine: Value, names: &[&str]| {
        let want = Want { text: "커피 원두 어떻게 보관해".into(), ..Default::default() };
        let pace = Pace { state: State::Reserve, pct, name: "이번 주".into(), ratio: 0.0 };
        let need = Need { pace: HashMap::from([("claude".to_string(), pace)]), ..need::read(&want) };
        let rules = Rules { talk_order: mine, ..Rules::of(&Value::Null) };
        let chooser = Chooser { role: Role::Talk, want: &want, need, facts: Facts::default(), rules, waiting: false, away: vec![] };
        let got = chooser.line_up(names.iter().map(|n| (ai(n), String::new())).collect(), None);
        (got.iter().map(|p| p.engine.clone()).collect::<Vec<_>>().join(" "), got[0].by.clone(), got[0].model.clone())
    };
    let all = ["claude", "gemini", "codex", "local"];
    assert_eq!(line(98, Value::Null, &all), ("codex gemini claude local".into(), "save".into(), "gpt-6.2-sol".into()));
    assert_eq!(line(95, Value::Null, &all), ("claude codex gemini local".into(), "fast".into(), "sonnet".into()));
    assert_eq!(line(99, Value::Null, &["claude", "local"]).0, "claude local");
    assert_eq!(line(95, json!({"plain": ["codex", "agy"]}), &all).0, "codex gemini claude local");
}

/// 받은 글을 일로 나누는 자리. 이것이 끝나야 일이 시작하니 느린 AI 를 먼저 기다리지 않는다
#[test]
fn a_short_ask_goes_to_the_quick_model_of_each_ai_and_last_to_this_computer() {
    let app = &engines::own_app();
    crate::temp::data("small");
    let ((base, _), bin) = (engines::model_server(vec![]), engines::fake("claude_echo.py"));
    let order = ["local", "claude", "gemini"].map(|e| json!({"engine": e, "model": ""}));
    let on = json!({"local": {"base_url": base}, "claude": {"bin": bin}, "gemini": {"bin": bin}});
    conf::save(json!({"engines": on, "roles": {"plan": order}})).unwrap();
    let line = || small(app, Role::Plan).iter().map(|(e, model)| format!("{} {model}", e.name())).collect::<Vec<_>>();
    assert_eq!(line(), ["claude sonnet", "gemini gemini-4-hydrogen-low"]);
    conf::patch("engines", json!({"claude": {"off": true}, "gemini": {"off": true}})).unwrap();
    assert_eq!(line().len(), 1, "다른 AI 가 없으면 내 컴퓨터의 AI 라도 맡는다");
}

/// 남의 결과를 읽고 짚기만 하는 자리는 생각하는 일이라도 보통 출발점에서 고른다
#[test]
fn a_reviewer_starts_where_any_work_does() {
    let step = |review: bool| {
        let want = Want { need: "think".into(), level: "normal".into(), review, ..Default::default() };
        let need = need::read(&want);
        let chooser = Chooser { role: Role::Work, want: &want, need, facts: Facts::default(), rules: Rules::of(&Value::Null), waiting: false, away: vec![] };
        chooser.line_up(vec![(ai("gemini"), String::new())], None)[0].effort_step
    };
    // 셋째 칸이 높음, 둘째 칸이 보통이다
    assert_eq!((step(false), step(true)), (3, 2));
}

#[test]
fn work_no_ai_can_do_is_not_made_up() {
    let say = |uses: &str, ais: &[&str]| {
        let want = Want { uses: uses.into(), ..Default::default() };
        can::beyond_all(&need::read(&want), &ais.iter().map(|n| (ai(n), String::new())).collect::<Vec<_>>())
    };
    assert!(say("web", &["local", "key"]).unwrap().starts_with("인터넷을 볼 수 있는 AI 가 없어서"));
    assert!(say("see", &["local"]).unwrap().starts_with("그림을 볼 수 있는 AI 가 없어서"));
    assert_eq!([say("web", &["local", "claude"]), say("see", &["codex"]), say("", &["local"]), say("web", &[])], [None, None, None, None]);
}

/// Codex 의 화면 도구 앞에는 결제·제출을 막는 문이 없다
#[test]
fn a_super_job_that_presses_a_screen_never_goes_to_codex() {
    let line = |want: Want, awake: &[&str], asleep: &[&str]| {
        let seats = |names: &[&str]| names.iter().map(|n| (ai(n), String::new())).collect::<Vec<_>>();
        let named = want.engine.clone();
        let chooser = Chooser {
            role: Role::Work,
            want: &want,
            need: need::read(&want),
            facts: Facts::default(),
            rules: Rules::of(&Value::Null),
            waiting: false,
            away: seats(asleep),
        };
        chooser.line_up(seats(awake), named.as_deref())
    };
    let names = |line: &[Pick]| line.iter().map(|p| p.engine.clone()).collect::<Vec<_>>();
    let press = || Want { uses: "hands".into(), unasked: true, ..Default::default() };
    assert_eq!(names(&line(press(), &["codex", "claude"], &[])), ["claude"]);
    let chosen = line(Want { engine: Some("codex".into()), ..press() }, &["codex", "claude"], &[]);
    assert_eq!((names(&chosen), chosen[0].by.as_str()), (vec!["claude".to_string()], "hands"));
    assert!(chosen[0].why.starts_with("화면을 직접 누르는 일이라 Claude에게 맡겼어요."), "{}", chosen[0].why);
    assert_eq!(names(&line(Want { effort: Some(FINISH.into()), ..press() }, &["codex", "claude"], &[])), ["claude"], "완주도 같다");
    assert_eq!(names(&line(press(), &["codex"], &["claude"])), ["claude"], "Claude 가 쉬면 넘기지 않고 기다린다");
    let linked = || Want { linked: true, ..press() };
    assert_eq!(names(&line(linked(), &["codex"], &[])), ["codex"], "plop 의 확장으로 누르면 Codex 도 맡는다");
    assert_eq!(names(&line(Want { engine: Some("codex".into()), ..linked() }, &["codex", "claude"], &[]))[0], "codex");
    assert!(line(press(), &["codex"], &[]).is_empty() && line(press(), &[], &["codex"]).is_empty());
    for other in [Want { unasked: false, ..press() }, Want { review: true, ..press() }, Want { uses: "web".into(), ..press() }] {
        assert!(names(&line(other, &["codex", "claude"], &[])).contains(&"codex".to_string()), "묻는 일, 검토, 누르지 않는 일은 그대로다");
    }
}

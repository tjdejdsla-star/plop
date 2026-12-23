//! 여러 AI 로 견주기를 가짜 AI 로 끝까지: 따로 하기, 고를 때까지 원본에 넣지 않기, 고른 안만 넣기.
use super::fake::{done, hold};
use super::site_tests::{edit, Home, README};
use super::tests::{open, Desk};
use crate::talk::{race, Line};
use crate::testing::without_english;
use serde_json::{json, Value};

/// 저장소의 첫 줄을 AI 마다 다르게 고친다. bad 는 멈출 때까지 붙들고 있는다.
fn painters(d: &Desk, bad: Option<&'static str>) {
    for (name, word) in [("claude", "파란 줄"), ("gemini", "붉은 줄")] {
        d.fakes.add(name, move |req, _, stop| {
            if bad == Some(name) {
                return hold(stop, 30.0, "");
            }
            assert!(req.prompt.contains("[여러 AI 로 견주기]"));
            edit(&req.cwd, "README.md", "첫 줄", word);
            done(&format!("첫 줄을 바꿨어요.\n\n요약: 첫 줄을 {word}로 바꿨어요"))
        });
    }
}

/// 둘에게 맡기고 끝까지 기다린다 → (묶음, 일 둘, 스레드).
fn race_in(d: &Desk, home: &Home, stop: Option<usize>) -> (String, Vec<i64>, i64) {
    let line = Line { text: "첫 줄을 예쁘게 바꿔 줘".into(), src: "hub".into(), here: json!({"race": []}), ..Line::default() };
    let out = race::start(&d.app, line, &[("claude".into(), "Claude".into()), ("gemini".into(), "Gemini".into())]);
    let ids: Vec<i64> = out["jobs"].as_array().unwrap().iter().map(|j| j.as_i64().unwrap()).collect();
    for id in &ids {
        d.app.store.set(&format!("folder:job:{id}"), json!({"path": home.0}));
        d.app.store.update_job_quiet(*id, json!({"need": "code"}));
    }
    d.start();
    if let Some(i) = stop {
        d.until(ids[1 - i], "done");
        d.until(ids[i], "running");
        // 하나라도 하고 있으면 두 안에 같은 표가 붙어, 화면이 한 카드로 모은다
        let seen = thread(d, out["thread"].as_i64().unwrap());
        let lanes: Vec<&Value> = seen["items"].as_array().unwrap().iter().map(|i| &i["race"]).filter(|r| !r.is_null()).collect();
        assert!(lanes.len() > 1 && lanes.iter().all(|r| r["group"] == out["group"]), "{seen}");
        assert!(["Claude", "Gemini"].iter().all(|name| lanes.iter().any(|r| r["label"] == *name)), "{seen}");
        assert!(super::cancel(&d.app, ids[i]));
    }
    let over = |id: &i64| d.app.store.job(*id).is_some_and(|j| ["done", "canceled"].contains(&j.s("status")));
    d.app.store.wait_for(20.0, || (ids.iter().all(over) && super::running(&d.app).is_empty()).then_some(())).unwrap();
    (out["group"].as_str().unwrap().into(), ids, out["thread"].as_i64().unwrap())
}

fn thread(d: &Desk, t: i64) -> Value {
    d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1
}

/// 고르는 카드가 뜰 때까지.
fn card(d: &Desk, t: i64) -> Value {
    (race::PIECE.tick)(&d.app);
    thread(d, t)["need"].clone()
}

#[test]
fn only_the_picked_one_goes_into_the_original() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    painters(&d, None);
    let (group, ids, t) = race_in(&d, &home, None);
    assert_eq!(home.read("README.md"), README, "고르기 전에는 원본이 그대로다");
    let need = card(&d, t);
    let acts = need["acts"].as_array().unwrap();
    assert_eq!((&need["form"], acts.len(), &acts[0]["rec"], &need["write"]), (&json!("choose"), 2, &Value::Null, &Value::Null), "{need}");
    assert_eq!((&acts[0]["label"], &acts[0]["sub"], &acts[1]["job"]), (&json!("Claude"), &json!("첫 줄을 파란 줄로 바꿨어요"), &json!(ids[1])));
    let kinds: Vec<Value> = thread(&d, t)["items"].as_array().unwrap().iter().map(|i| i["kind"].clone()).collect();
    assert_eq!(kinds, ["talk", "result", "result"], "내 말 하나 아래 두 안이 나란히 있다");
    assert!(thread(&d, t)["items"].as_array().unwrap().iter().all(|i| i["race"].is_null()), "다 끝나면 저마다 결과 카드로 돌아온다");

    let path = acts[1]["call"]["path"].as_str().unwrap();
    assert_eq!(d.ask("POST", path, json!({"text": "둘 다"})).0, 400);
    let (code, out) = d.ask("POST", path, acts[1]["call"]["body"].clone());
    assert_eq!((code, &out["picked"], &out["say"]), (200, &json!(ids[1]), &json!("Gemini 안을 원본에 넣었어요.")), "{out}");
    assert!(home.read("README.md").contains("붉은 줄"));
    let look = |id: i64| d.ask("GET", &format!("/jobs/{id}?cards=3"), Value::Null).1["job"]["card"]["lines"][0]["text"].clone();
    assert_eq!((look(ids[1]), look(ids[0])), (json!("원본에 들어갔어요"), json!("버렸어요. 원본은 그대로예요")));
    let v = d.ask("GET", &format!("/race/{group}"), Value::Null).1;
    assert_eq!((&v["picked"], &v["jobs"][0]["status"], &v["jobs"][0]["label"]), (&json!(ids[1]), &json!("done"), &json!("Claude")));
    assert_eq!(d.ask("POST", path, json!({"pick": 0})).0, 409);
    let undo = out["undo"]["path"].as_str().unwrap();
    assert_eq!(d.ask("POST", undo, json!({})).0, 200);
    assert_eq!(home.read("README.md"), README);
}

#[test]
fn different_ais_run_side_by_side_but_two_models_of_one_take_turns() {
    for (second, together) in [("gemini", true), ("claude:opus", false)] {
        let d = open(json!({"parallel": 4}));
        for name in ["claude", "gemini"] {
            d.fakes.add(name, |_, _, stop| hold(stop, 30.0, ""));
        }
        let line = Line { text: "소개 글 써 줘".into(), src: "hub".into(), here: json!({"race": []}), ..Line::default() };
        let out = race::start(&d.app, line, &[("claude".into(), "하나".into()), (second.into(), "둘".into())]);
        let ids: Vec<i64> = out["jobs"].as_array().unwrap().iter().map(|j| j.as_i64().unwrap()).collect();
        d.start();
        d.until(ids[0], "running");
        if together {
            d.until(ids[1], "running");
        } else {
            std::thread::sleep(std::time::Duration::from_millis(400));
            assert_eq!(d.app.store.job(ids[1]).unwrap().s("status"), "queued");
        }
        ids.iter().for_each(|id| assert!(super::cancel(&d.app, *id)));
    }
}

#[test]
fn putting_one_in_from_its_card_is_picking_it() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    painters(&d, None);
    let (_, ids, t) = race_in(&d, &home, None);
    let need = card(&d, t);
    assert_eq!(d.ask("POST", &format!("/site/{}/merge", ids[0]), json!({})).1["picked"], ids[0]);
    assert!(home.read("README.md").contains("파란 줄"));
    assert_eq!(thread(&d, t)["need"], Value::Null, "고르는 카드도 내려간다: {need}");
}

#[test]
fn when_only_one_finishes_it_is_offered_alone() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    painters(&d, Some("gemini"));
    let (_, ids, t) = race_in(&d, &home, Some(1));
    let need = card(&d, t);
    assert_eq!((&need["kind"], &need["text"]), (&json!("merge"), &json!("원본에 넣을까요?")), "{need}");
    let site = d.ask("GET", &format!("/jobs/{}?cards=3", ids[0]), Value::Null).1["job"]["card"]["lines"][0].clone();
    assert_eq!((&site["text"], &site["acts"][0]["label"]), (&json!("원본에 넣을까요?"), &json!("원본에 넣기")), "{site}");
}

#[test]
fn a_version_is_named_after_the_ai_that_made_it() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    painters(&d, None);
    crate::engines::rest(&d.app, "gemini", crate::util::now() + 600.0, "한도");
    let (group, _, t) = race_in(&d, &home, None);
    card(&d, t);
    let v = d.ask("GET", &format!("/race/{group}"), Value::Null).1;
    assert_eq!((&v["jobs"][0]["label"], &v["jobs"][1]["label"]), (&json!("Claude"), &json!("Claude 2")));
}

#[test]
fn a_race_needs_two_ais_and_its_words_have_english() {
    let d = open(json!({}));
    assert_eq!(d.ask("POST", "/race", json!({"text": "표 만들어 줘", "engines": ["nobody"]})).0, 404);
    assert_eq!(d.ask("GET", "/race/r999", Value::Null).0, 404);
    let left = without_english([
        "견줄 AI 가 둘 이상 있어야 해요. 지금 쓸 수 있는 AI 가 모자라요.",
        "고른 AI 가운데 지금 쓸 수 없는 것이 있어요. 설정 > AI 에서 확인해 주세요.",
        "같은 일을 Claude, Gemini에게 따로 맡겼어요. 다 끝나면 견줘 보고 고르게 할게요.",
        "여러 AI 가 한 것 가운데 어느 안으로 할까요?",
        "고른 안만 원본에 넣고 나머지는 버려요. 버린 것은 되살릴 수 있어요.",
        "Claude 안으로 했어요.",
        "Claude 안을 원본에 넣었어요.",
        "여러 AI 로 견준 것 가운데 이 안을 골랐어요.",
        "견준 것 가운데 다른 안을 골라 이 안은 원본에 넣지 않았어요.",
        "그 견주기를 찾지 못했어요.",
        "이미 골랐어요.",
        "견준 안 가운데 하나를 골라 주세요.",
        "여러 AI 로 견주기는 plop 화면에서 골라 주세요.",
        "원본에 아직 안 넣었어요",
        "여러 AI 로 견주는 안이라 고른 것만 넣어요.",
        "견줄 다른 AI 는 끝내지 못했어요.",
        "고르지 않아 모두 그대로 두었어요",
        "고르지 않음",
    ]);
    assert!(left.is_empty(), "{left:#?}");
}

//! 작성칸에서 고른 AI·모델·노력이 맡긴 일에 그대로 쓰이나.
use crate::prelude::*;
use crate::testing::{without_english, Plop};
use crate::work::Chosen;

fn sent(p: &Plop, d: Value) -> (Option<String>, Option<String>) {
    let c = Chosen::sent(&p.app, &d).unwrap_or_else(|e| panic!("{d}: {}", e.msg));
    (c.want(), c.effort())
}

fn job(p: &Plop, d: Value) -> (String, String) {
    let out = p.call("POST", "/capture", d).unwrap();
    let j = p.store().job(int(&out["parts"][0]["id"])).unwrap();
    (j.s("want").into(), j.s("effort").into())
}

#[test]
fn what_was_picked_is_read_as_it_was() {
    let p = Plop::new();
    let of = |want: &str, effort: &str| (Some(want.to_string()).filter(|w| !w.is_empty()), Some(effort.to_string()).filter(|e| !e.is_empty()));
    assert_eq!(sent(&p, json!({"engine": "claude"})), of("claude", ""));
    assert_eq!(sent(&p, json!({"engine": "claude", "model": "opus", "effort": "high"})), of("claude:opus", "high"));
    assert_eq!(sent(&p, json!({"engine": "claude:opus"})), of("claude:opus", ""), "저장해 둔 묶음은 모델까지 한 글로 온다");
    assert_eq!(sent(&p, json!({"effort": "high"})), of("", "high"), "AI 는 알아서, 노력만");
    assert_eq!(sent(&p, json!({"engine": "nope", "model": "x", "effort": "low"})), of("", "low"), "없어진 AI 여도 고른 노력은 남는다");
    assert_eq!(sent(&p, json!({"model": "opus"})), of("", ""));
}

#[test]
fn what_cannot_be_picked_is_said_and_nothing_is_sent() {
    let p = Plop::new();
    let why = |d: Value| p.call_with("POST", "/capture", d, &[]).map_err(|(_, said)| st(&parse(&said)["error"]).to_string()).unwrap_err();
    let says = ["공들이는 정도가 올바르지 않아요. 다시 골라 주세요.", "그 모델은 지금 고를 수 없어요. 다시 골라 주세요."];
    assert_eq!(why(json!({"text": "표를 만들어 줘", "effort": "아주"})), says[0]);
    assert_eq!(why(json!({"text": "표를 만들어 줘", "engine": "claude", "model": "gpt-9"})), says[1]);
    assert_eq!(p.store().n("SELECT COUNT(*) FROM jobs", []), 0);
    let more = ["없는 AI예요. 다시 골라 주세요.", "모델을 고르려면 AI도 함께 골라 주세요. 다시 골라 주세요."];
    assert_eq!(without_english([says, more].concat()), Vec::<String>::new());
}

#[test]
fn a_job_is_done_with_what_was_picked() {
    let p = Plop::new();
    let task = |more: Value| {
        let mut d = json!({"text": "그래프를 만들어 줘", "mode": "task", "new": true});
        d.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        job(&p, d)
    };
    assert_eq!(task(json!({"engine": "claude", "model": "opus", "effort": "max"})), ("claude:opus".into(), "max".into()));
    assert_eq!(task(json!({"effort": "low"})), (String::new(), "low".into()));
    assert_eq!(task(json!({})), (String::new(), String::new()));
}

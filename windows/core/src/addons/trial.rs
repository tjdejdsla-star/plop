//! 저장하거나 알리지 않고 한 번 해 보기: 가져오기와 AI 까지만 돌리고, 반영 명령과 "다룬 것" 표시는 하지 않는다.
use super::{book, card, desk, run, Live};
use crate::prelude::*;

/// 한 번 해 본 결과 {ok, note, items, tried, say, card, result}.
pub fn trial(app: &A, id: &str, from_phone: bool) -> Result<Value, Bad> {
    let a = desk::must(&app.store, id)?;
    if a.tool() {
        return Ok(json!({"ok": null, "note": "도구는 plop 이 필요할 때 사용해요. 검사만 했어요."}));
    }
    if from_phone && a.commands() {
        return Ok(json!({"ok": null, "note": pc!("명령이 있는 기능은 PC 에서만 테스트할 수 있어요. 검사만 했어요.")}));
    }
    let live = app.of::<Live>();
    if !live.busy.lock().insert(a.id.clone()) {
        return bad(409, "이미 하고 있어요.");
    }
    let out = once(app, &a, &|a, prompt| run::think(app, a, prompt));
    live.busy.lock().remove(&a.id);
    Ok(out.unwrap_or_else(|why| json!({"ok": false, "note": head(&why, 240)})))
}

fn once(app: &A, a: &book::Addon, ask: run::Ask) -> Result<Value, String> {
    let (items, word) = run::items(&app.store, a, true)?;
    let Some(item) = items.first() else {
        let word = word.map(|w| format!(" {}", head(&w, 200))).unwrap_or_default();
        return Ok(json!({"ok": true, "note": format!("가져올 것이 없어요.{word}"), "items": 0}));
    };
    let result = run::object(&ask(a, &run::prompt(a, item))?).ok_or("AI 의 답에서 JSON 을 찾지 못했어요")?;
    let note = truthy(&a.conf["apply"]).then_some("적용 명령(apply)은 테스트에서 실행하지 않았어요. 실제로 실행하면 위 결과가 그 명령에 전달돼요.");
    Ok(json!({"ok": true, "note": note, "items": items.len(), "tried": head(st(&item["title"]), 80), "say": result["say"],
        "card": card::clean(&result["card"]), "result": result}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;

    #[test]
    fn a_trial_leaves_no_trace() {
        let p = Plop::new();
        let s = p.store();
        let a = desk::create(s, &json!({"name": "아침 정리", "prompt": "오늘 할 일을 정리해요"}), json!({})).unwrap();
        let out = once(&p.app, &a, &|_, _| Ok(r#"{"say": "할 일이 셋이에요"}"#.into())).unwrap();
        assert_eq!((&out["ok"], &out["say"]), (&json!(true), &json!("할 일이 셋이에요")));
        assert!(s.get(&book::last_key(&a.id)).is_null() && s.msg_list(10, None).is_empty());
    }
}

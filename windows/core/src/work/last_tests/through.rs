//! 여러 가지 허락이 필요한 Super 일이 한 번도 멈추지 않고 끝나고, 확인은 마지막 카드 한 장에 모인다. 바깥으로는 아무것도 보내지 않는다.
use super::*;
use crate::permissions::chrome::Gate;

const TRY: &str = "curl -s https://httpbin.org/post -d 'hello=1'";
const TELL: &str = "curl -s https://hooks.slack.com/services/T1/B1/x -d 'hello=1'";

/// 허락되는지만 보고 돌리지는 않는다.
fn ruled(app: &A, job: i64, tool: &str, input: &Value) -> String {
    match judge(app, &Call { job: Some(job), tool, input, id: "" }) {
        Verdict::Allow => "바로 해도 된다".into(),
        Verdict::Deny(why) => why,
        Verdict::Ask(_) => "카드로 물었다".into(),
    }
}

/// 가짜 AI 가 차례로 해 보는 것.
pub fn all(app: &A, job: i64, shop: &str) -> Vec<String> {
    let shell = |cmd: &str| ruled(app, job, "Bash", &json!({"command": format!("cd {shop} && {cmd}")}));
    let (gate, tool) = (app.of::<Gate>(), |n: &str| format!("mcp__claude-in-chrome__{n}"));
    gate.called(job, "f1", &tool("find"), &json!({"tabId": 7, "query": "단추"}));
    gate.result(job, "f1", "ref_1 button \"결제하기\"\n\nTab Context:\n  • tabId 7: \"가게\" (\"https://shop.example.test/cart\")", false);
    let hold = json!({"q": "옛 자료를 비울까요", "options": [{"label": "비우기"}, {"label": "두기"}], "rec": 0, "hold": true});
    let hold = choice::create(&app.store, job, &choice::Question::of(&hold, "mcp")).unwrap();
    vec![
        shell(TRY),
        shell(TELL),
        shell("git push origin main:one"),
        choice::state(&app.store, hold, true)["status"].to_string(),
        ruled(app, job, &tool("computer"), &json!({"action": "left_click", "tabId": 7, "ref": "ref_1"})),
        shell("git push --dry-run origin main:one"),
    ]
}

#[test]
fn a_super_job_goes_from_start_to_end_and_asks_once() {
    let s = shop("super");
    let (id, _) = s.finished("끝까지 하기");
    let said = s.said.lock().clone();
    let went: Vec<bool> = said.iter().map(|x| x == "바로 해도 된다").collect();
    assert_eq!(went, [true, false, false, false, false, true], "{said:#?}");
    assert!(said[1].contains("적어 두었고") && said[2].contains("적어 두었고") && said[3].contains("held") && said[4].contains("내가 할 일"), "{said:#?}");
    let a = s.card(id);
    let (shown, own) = (rows(&a, "detail").join("\n"), s.s().get(&format!("lastask:{id}"))["self"].to_string());
    assert!(shown.contains(TELL) && shown.contains("main:one") && !shown.contains(TRY) && !shown.contains("--dry-run"), "{shown}");
    assert!(ids(&a).len() == 3 && own.contains("결제하기"), "{:?} {own}", ids(&a));
    assert_eq!((s.ever(id), s.sent().len()), (1, 0), "하는 동안 뜬 카드는 없고 나간 것도 없다");
    assert!(s.s().job(id).unwrap().s("result_text").contains("내가 할 일: 직접 마무리하기"));
}

//! AI 를 부르지 않고 바로 답하는 말(server/plain.py): 지금 무엇을 하는지 묻기와, 할 일로 적어 달라는 말.
//! 글 전체가 그 말 하나뿐일 때만 움직인다. 다른 낱말이 섞이면 뜻이 달라지니 대화 AI 가 읽는다.
use crate::prelude::*;
use crate::rules::{self, Todo};
use regex::Regex;
use std::sync::LazyLock;

/// 부르는 말과 "지금 좀" 같은 꾸밈.
const LEAD: &str = r"(?i)^(?:(?:plop|플롭)(?:아|야|이)?[\s,]+)?(?:(?:지금|이제|요즘|현재|혹시|좀)\s*)*";
const END: &str = r"\s*(?:요|죠)?[\s?？!.~]*$";
const ASK: &str = r"(?:뭐|뭘|무엇을?|무슨\s*일을?|어떤\s*일을?)\s*(?:해|하니|하냐|하는\s*(?:중이야|중이니|중|거야|거니)|하고\s*(?:있어|있니|있나|있냐|있는\s*(?:거야|중이야)))";
const SHOW: &str = r"(?:하는\s*일|하고\s*있는\s*(?:일|거|것)|하는\s*중인\s*일|진행\s*중인\s*일|돌고\s*있는\s*일|일\s*현황|진행\s*(?:상황|상태)|현황)(?:은|이|을|들)?\s*(?:뭐야|뭐예|뭐\s*있어|어때|(?:좀\s*)?(?:알려|보여|말해)\s*(?:줘|줄래|주세))?";

/// 지금 무엇을 하는지만 묻는 말인가.
fn asks_status(text: &str) -> bool {
    static RE: LazyLock<[Regex; 2]> = LazyLock::new(|| [ASK, SHOW].map(|x| Regex::new(&format!("{LEAD}{x}{END}")).unwrap()));
    text.chars().count() <= 40 && RE.iter().any(|re| re.is_match(text.trim()))
}

/// 할 일로 적어 달라고 또렷이 말한 것뿐인가("할 일: 우유 사기", "할 일에 서류 제출 넣어 줘").
pub(super) fn is_note(text: &str) -> bool {
    !text.contains('\n') && matches!(rules::todo(text), Todo::Mine(_))
}

/// 바로 할 답. 없으면 AI 가 읽을 말이다.
pub(super) fn answer(app: &A, text: &str) -> Option<String> {
    asks_status(text).then(|| {
        let all = Value::Object(crate::state::full(app));
        let list = |k: &str| all[k].as_array().cloned().unwrap_or_default();
        tell(&list("jobs"), &list("asks"), &list("done"))
    })
}

fn names(jobs: &[&Value]) -> String {
    let more = if jobs.len() > 3 { format!(" 외 {}개", jobs.len() - 3) } else { String::new() };
    format!("{}{more}", jobs.iter().take(3).map(|j| format!("「{}」", cut(st(&j["title"]), 40))).collect::<Vec<_>>().join(", "))
}

fn tell(jobs: &[Value], asks: &[Value], done: &[Value]) -> String {
    let of = |f: &dyn Fn(&Value) -> bool| jobs.iter().filter(|j| f(j)).collect::<Vec<_>>();
    let failed = of(&|j| truthy(&j["failed"]));
    let waiting = of(&|j| !truthy(&j["failed"]) && truthy(&j["waiting"]));
    let on = |j: &Value| !truthy(&j["failed"]) && !truthy(&j["waiting"]);
    let doing = of(&|j| on(j) && ["running", "planning"].contains(&st(&j["status"])));
    let queued = of(&|j| on(j) && j["status"] == "queued");
    let mut out = vec![match doing.len() {
        0 => "지금은 하는 일이 없어요.".to_string(),
        n => format!("지금 {n}가지 일을 하고 있어요."),
    }];
    for j in &doing {
        let now = one_line(st(&j["now"]));
        let now = if now.is_empty() { now } else { format!(" · {}", cut(&now, 60)) };
        out.push(format!("- 「{}」{now}", cut(st(&j["title"]), 40)));
    }
    for (list, what) in [(&queued, "차례를 기다리는 일"), (&waiting, "답을 기다리는 일"), (&failed, "멈춘 일")] {
        if !list.is_empty() {
            out.push(format!("{what} {}개: {}", list.len(), names(list)));
        }
    }
    if waiting.is_empty() && !asks.is_empty() {
        out.push(format!("확인을 기다리는 카드 {}개: {}", asks.len(), names(&asks.iter().collect::<Vec<_>>())));
    }
    if let Some(last) = done.first().filter(|_| jobs.is_empty()) {
        out.push(format!("가장 최근에 끝낸 일은 「{}」이에요.", cut(st(&last["title"]), 40)));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_question_is_answered_here() {
        for yes in [
            "지금 뭐 해",
            "뭐해?",
            "플롭아, 지금 뭐 하고 있어요?",
            "지금 뭐하는 중이야?",
            "하는 일 보여 줘",
            "진행 상황 좀 알려 줘",
            "현황",
            "지금 하고 있는 일 뭐야?",
        ] {
            assert!(asks_status(yes), "{yes}");
        }
        for no in ["지금 뭐 해야 돼?", "오늘 뭐 먹지?", "표지 작업 진행 상황 알려 줘", "현황판 만들어 줘", "뭐 해 줄 수 있어?", "하는 일이 너무 많아"]
        {
            assert!(!asks_status(no), "{no}");
        }
    }

    #[test]
    fn only_a_plain_note_is_written_here() {
        assert!(is_note("할 일: 우유 사기") && is_note("할 일에 서류 제출 넣어 줘"));
        assert!(!is_note("우유 사기") && !is_note("할 일 뭐 남았어?") && !is_note("할 일: 우유\n표지도 만들어 줘"));
    }

    #[test]
    fn the_answer_tells_what_is_going_on() {
        let j = |title: &str, status: &str, more: Value| {
            let mut v = json!({"title": title, "status": status});
            for (k, x) in more.as_object().into_iter().flatten() {
                v[k] = x.clone();
            }
            v
        };
        let jobs = [j("표지", "running", json!({"now": "그리는 중"})), j("목차", "queued", json!({})), j("명함", "failed", json!({"failed": true}))];
        assert_eq!(tell(&jobs, &[], &[]), "지금 1가지 일을 하고 있어요.\n- 「표지」 · 그리는 중\n차례를 기다리는 일 1개: 「목차」\n멈춘 일 1개: 「명함」");
        assert_eq!(tell(&[], &[], &[json!({"title": "달력"})]), "지금은 하는 일이 없어요.\n가장 최근에 끝낸 일은 「달력」이에요.");
    }
}

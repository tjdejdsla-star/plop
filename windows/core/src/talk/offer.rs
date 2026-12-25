//! '일로 맡기기'를 언제 권할까(server/offer.py). 답을 다 한 뒤에도 맡아서 해 둘 일이 정말 남은 말에만 권한다.
//!
//! 말만 보아서는 모르고 답으로 다 됐는지까지 보아야 안다. 답을 늦추지 않게 뒤에서 가벼운 AI 에게 한 번만 묻고(prompts/offer.md),
//! 남았다고 하면 답 자리에 offer 를 단다. 물을 AI 가 없거나 답이 이상하면 권하지 않는다.
use super::{drop, route_line, Turn, ATT_MARK};
use crate::prelude::*;
use crate::{engines, prompts, rules};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration;

/// 긴 답은 이만큼만, 앞뒤로 보여 준다.
const LONG: usize = 1500;
const LIMIT: Duration = Duration::from_secs(40);
static YES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"판정[^\w가-힣]*네(?:[^가-힣]|$)").expect("고정 정규식"));

/// 답이 끝난 뒤 부른다. 기다리지 않는다.
pub(super) fn after(app: &A, t: &Turn, answer: &str) {
    if t.forced || conf::get()["talk_offer"] == false || t.text.contains(ATT_MARK) || !maybe(&t.text) || drop::look(&t.text).is_some() {
        return;
    }
    let (a, t, answer) = (app.clone(), t.clone(), answer.to_string());
    App::thread("맡길 일이 남았나", move || {
        if left(&a, &t.text, &answer) {
            mark(&a, t.reply);
        }
    });
}

/// 맡길 일이 들었을 수도 있는 말인가(물어볼 만한가).
fn maybe(text: &str) -> bool {
    rules::split(text.trim()).iter().take(8).any(|p| !rules::just_talk(p))
}

fn left(app: &A, said: &str, answer: &str) -> bool {
    let ends = |half: usize| (head(answer, half), answer.chars().skip(answer.chars().count() - half).collect::<String>());
    let answer = if answer.chars().count() <= LONG {
        answer.to_string()
    } else {
        let (a, b) = ends(LONG / 2);
        format!("{a}\n…\n{b}")
    };
    let prompt = format!("{}\n\n사용자의 말:\n<<<\n{}\n>>>\n\nplop 의 답:\n<<<\n{answer}\n>>>", prompts::read("offer.md"), head(said, LONG));
    engines::once(app, &prompt, "", None, LIMIT).is_ok_and(|out| YES.is_match(&out.text))
}

/// 그 사이 다음 말을 했거나 다른 데로 옮긴 말이면 달지 않는다.
fn mark(app: &A, reply: i64) {
    let s = &app.store;
    let Some(row) = s.one("SELECT text, extra, failed FROM talk WHERE id=?", [reply]) else { return };
    if row.b("failed") || s.one("SELECT 1 FROM talk WHERE id>? AND role='me' LIMIT 1", [reply]).is_some() {
        return;
    }
    let mut extra = row.json("extra").as_object().cloned().unwrap_or_default();
    if extra.contains_key("moved") || extra.contains_key("then") {
        return;
    }
    extra.insert("offer".into(), json!("task"));
    route_line::put(app, reply, row.s("text"), true, false, Some(Value::Object(extra)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_that_may_hold_a_job_are_looked_at() {
        for said in ["안녕", "요즘 어때?", "전부 사진 보여줘", "사과 문자 써 줘", "내일 날씨 알려 줘", "심심해 놀아 줘"] {
            assert!(!maybe(said), "{said}");
        }
        for said in ["간판 색을 바꿔 줘", "홈페이지가 너무 느려", "표지도 새로 만들어야 하는데"] {
            assert!(maybe(said), "{said}");
        }
    }

    #[test]
    fn only_a_clear_yes_counts() {
        assert!(YES.is_match("3. 판정: 네") && YES.is_match("**판정**: \"네\"."));
        assert!(!YES.is_match("판정: 아니요") && !YES.is_match("판정: 네모") && !YES.is_match("네"));
    }
}

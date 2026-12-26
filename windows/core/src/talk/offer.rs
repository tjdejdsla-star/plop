//! 답만 한 말에 맡아서 해 둘 일이 남았으면 '일로 맡기기'를 권한다(server/offer.py). 권할 말이면 대화 줄에 extra.offer = "task" 를 단다.
//! 말만 보아서는 모르고 답으로 다 됐는지까지 보아야 안다. 답을 늦추지 않게 답이 끝난 뒤 가벼운 AI 에게 한 번만 묻고, 묻지 못하면 권하지 않는다.
use super::{drop, Turn, ATT_MARK};
use crate::prelude::*;
use crate::{engines, prompts, rules};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration;

/// 긴 답은 앞뒤만 보여 준다.
const LONG: usize = 1500;
const LIMIT: Duration = Duration::from_secs(40);

/// 답이 끝난 자리를 살핀다. 기다리지 않는다.
pub(super) fn after(app: &A, t: &Turn) {
    let may = conf::get()["talk_offer"] != json!(false) && !t.forced && !t.text.contains(ATT_MARK) && drop::look(&t.text).is_none();
    if !may || !maybe(&t.text) {
        return;
    }
    let Some(answer) = plain(&app.store, t.reply) else { return };
    let (a, said, reply) = (app.clone(), t.text.clone(), t.reply);
    App::thread("일로 맡기기 살피기", move || {
        let judged = engines::once(&a, &question(&said, &answer), "", None, LIMIT);
        if judged.is_ok_and(|out| yes(&out.text)) {
            mark(&a.store, reply);
        }
    });
}

/// 맡길 일이 들었을 수도 있는 말인가(AI 에게 물어볼 만한가).
fn maybe(text: &str) -> bool {
    !text.trim().is_empty() && !rules::split(text).iter().take(8).all(|p| rules::just_talk(p) || rules::by_reply(p))
}

/// 답만 한 자리의 글. 일·예약·메모로도 갔거나 사진을 보였거나 답하지 못했으면 None.
fn plain(s: &Store, reply: i64) -> Option<String> {
    let row = s.one("SELECT text, extra, done, failed FROM talk WHERE id=?", [reply])?;
    // 카드에 저절로 붙은 사진은 보여 달라고 한 것이 아니다
    let carded = |v: &Value| v.as_array().is_some_and(|m| m.iter().all(|f| f["in"] == "cards"));
    let extra = row.json("extra");
    let bare = extra.as_object().is_none_or(|x| x.iter().all(|(k, v)| k == "reply_to" || k == "rich" || (k == "media" && carded(v))));
    (bare && row.b("done") && !row.b("failed") && row.b("text")).then(|| row.s("text").to_string())
}

fn question(said: &str, answer: &str) -> String {
    let n = answer.chars().count();
    let half = LONG / 2;
    let cut = if n <= LONG { answer.into() } else { format!("{}\n…\n{}", head(answer, half), answer.chars().skip(n - half).collect::<String>()) };
    format!("{}\n\n사용자의 말:\n<<<\n{}\n>>>\n\nplop 의 답:\n<<<\n{cut}\n>>>", prompts::read("offer.md"), head(said, LONG))
}

/// "3. 판정: 네"
fn yes(text: &str) -> bool {
    static YES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"판정\W*네(?:[^가-힣]|$)").expect("고정 정규식"));
    YES.is_match(text)
}

/// 그 사이 다음 말을 했거나 답이 다른 데로 갔으면 권하지 않는다.
fn mark(s: &Store, reply: i64) {
    let next = s.one("SELECT 1 FROM talk WHERE id>? AND role='me' LIMIT 1", [reply]).is_some();
    let Some(text) = plain(s, reply).filter(|_| !next) else { return };
    let mut extra = s.talk_extra(reply).as_object().cloned().unwrap_or_default();
    extra.insert("offer".into(), json!("task"));
    s.set_talk(reply, &text, true, false, Some(Value::Object(extra)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greetings_and_finished_answers_are_not_looked_at() {
        for t in ["안녕", "오늘 비 와?", "전시 세 곳 전부 사진 보여줘", "사과 문자 써 줘", "고마워. 내일 날씨 어때?", ""] {
            assert!(!maybe(t), "{t}");
        }
        for t in ["표지를 다시 만들어 줘", "앱 시작할 때 너무 느려", "안녕. 간판 색을 바꿔 줘"] {
            assert!(maybe(t), "{t}");
        }
    }

    #[test]
    fn only_a_clear_yes_counts() {
        assert!(yes("1. 바란 것: 새 표지\n2. 남은 것: 표지\n3. 판정: 네") && yes("**판정**: 네."));
        assert!(!yes("3. 판정: 아니요") && !yes("네") && !yes("판정: 네트워크"));
    }

    #[test]
    fn it_is_offered_once_and_only_on_a_bare_answer() {
        let room = crate::result::files::tests::room();
        let s = &room.app().store;
        let ask = |extra: Value| {
            let me = s.add_talk("me", "간판 색을 바꿔 줘", true, json!({}));
            let mut all = json!({"reply_to": me});
            all.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap());
            s.add_talk("hub", "어느 색으로 바꿀까요?", true, all)
        };
        let offered = |id: i64| s.talk_extra(id)["offer"] == "task";
        let gone = ask(json!({"moved": {"to": "task", "jobs": [1]}}));
        mark(s, gone);
        assert!(!offered(gone), "일로 간 말에는 권하지 않는다");
        let (early, last) = (ask(json!({})), ask(json!({})));
        mark(s, early);
        mark(s, last);
        assert!(!offered(early) && offered(last), "다음 말을 했으면 권하지 않는다");
        assert!(s.talk_extra(last)["reply_to"].is_i64());
        assert!(question("말", &"가".repeat(LONG + 9)).contains("\n…\n"));
    }
}

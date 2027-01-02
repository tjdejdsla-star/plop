//! 작성칸에서: "…하는 에이전트 만들어 줘"를 알아듣고, 제안이 기다리는 스레드에서 이어 한 말을 받는다.
use super::{decide, revise, start, waiting};
use crate::prelude::*;
use crate::threads::text::rx;

rx!(THING, r"(?i)내\s*기능|에이전트|agent|자동\s*비서|(?:^|[^가-힣])비서|(?:^|[^가-힣로])봇(?:$|[^가-힣])");
rx!(MAKE, r"만들|붙여|붙이|추가|달아|등록|짜\s*줘|짜\s*주|생성");
rx!(AS_ADDON, r"기능\s*(으로|로)\s*(붙|만들|추가|등록|달)");
// 앱이나 plop 을 고치는 말은 아니다
rx!(NOT_HERE, r"(?i)plop|플롭|어플|(?:^|[^가-힣])앱|코드|서버|화면|디자인|시안");
rx!(ASKING, r"[?？]\s*$|뭐야|뭔가요|어떻게\s*(해|하|돼|되)|있어\s*$|있나요");
// 만들 것이 바로 그 기능인가. "에이전트한테 보낼 글 만들어 줘"는 아니다
rx!(
    MAKE_IT,
    r"(?i)(?:내\s*기능|에이전트|agent|비서|봇)\s*(?:을|를|도|로|으로)?\s*(?:(?:하나|한\s*(?:개|명)|새로|좀)\s*(?:을|를)?\s*)?(?:만들|붙여|붙이|추가|달아|등록|짜\s*줘|짜\s*주|생성)[^.?!\n]{0,12}[\s.!~]*$"
);
// 입력칸의 시작말 "에이전트 만들어 줘: …"
rx!(STARTS, r"^\s*(?:내\s*기능|에이전트)\s*(?:하나\s*)?만들어\s*(?:줘|주세요)\s*[:：]\s*\S");
rx!(TAG, r"\s*\(프로젝트:\s*[^)]*\)\s*$");
rx!(
    YES,
    r"(?i)^(?:(?:응|어|네|넵|예|좋아|좋아요|좋네|그래|오케이|ok|굿)[\s,.!~]*)*(?:붙여(?:\s*(?:줘|주세요|봐|둬))?|붙이자|붙일게|그걸로(?:\s*해(?:\s*줘)?)?|그렇게\s*해(?:\s*줘)?|이대로(?:\s*해(?:\s*줘)?)?)?[\s.!~요]*$"
);
rx!(LETTER, r"[가-힣a-zA-Z]");

/// 기능을 만들어 달라는 말인가. 넓게 잡지 않는다.
fn wants(text: &str) -> bool {
    let t = text.trim();
    if STARTS.is_match(t) {
        return true;
    }
    !t.is_empty()
        && t.chars().count() <= super::TEXT
        && !ASKING.is_match(t)
        && !NOT_HERE.is_match(t)
        && (AS_ADDON.is_match(t) || THING.is_match(t) && MAKE.is_match(t))
}

/// AI 가 읽지 않아도 될 만큼 뚜렷한가.
fn plainly(text: &str) -> bool {
    [&*STARTS, &*AS_ADDON, &*MAKE_IT].iter().any(|re| re.is_match(text.trim()))
}

/// 기능을 만들어 달라는 말이거나 제안에 이어 한 말이면 받아서 (답, 제안 번호)를 준다. 아니면 None.
/// by_ai 는 이 말을 대화 AI 가 읽을 수 있나, thread 는 말한 스레드.
pub fn heard(app: &A, text: &str, thread: Option<i64>, by_ai: bool) -> Option<(String, String)> {
    let t = text.trim();
    if let Some(p) = thread.and_then(|t| waiting(&app.store, t)) {
        if YES.is_match(t) && LETTER.is_match(t) {
            let say = decide(app, &p.id, false).map_or_else(|e| e.msg, |(_, note)| note);
            return Some((say, p.id));
        }
        let say = revise(app, &p.id, t).map_or_else(|e| e.msg, |_| "말한 대로 다시 짜 볼게요.".into());
        return Some((say, p.id));
    }
    if conf::get()["addonplan"]["off"] == true || !wants(t) || (by_ai && !plainly(t)) {
        return None;
    }
    let p = start(app, &TAG.replace(t, ""), "talk", thread).ok()?;
    Some(("어떤 기능으로 만들지 정리해 볼게요. 정리가 끝나면 제안을 보여 줄게요.".into(), p.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_wish_for_an_addon_is_heard() {
        for yes in [
            "매일 아침 뉴스 골라 주는 에이전트 만들어 줘",
            "이걸 기능으로 만들어 줘",
            "에이전트 만들어 줘: 매주 책 추천",
            "집안일 챙겨 주는 비서 하나 만들어 줘",
        ] {
            assert!(wants(yes) && plainly(yes), "{yes}");
        }
        for no in ["에이전트가 뭐야", "plop 에이전트 화면 고쳐 줘", "할 일 앱 만들어 줘", "에이전트 어떻게 만들어?", "표지 만들어 줘", "로봇 그림 추가해 줘"]
        {
            assert!(!wants(no), "{no}");
        }
        for unsure in ["에이전트한테 보낼 글 만들어 줘", "내 기능에 회의 정리 붙여 줘"] {
            assert!(wants(unsure) && !plainly(unsure), "AI 가 읽고 가른다: {unsure}");
        }
    }

    #[test]
    fn a_short_yes_attaches() {
        for yes in ["응", "좋아 붙여 줘", "그래, 이대로 해 줘", "네 붙여 주세요."] {
            assert!(YES.is_match(yes), "{yes}");
        }
        for no in ["응 근데 아침 9시로", "저녁으로 바꿔 줘", "아니"] {
            assert!(!YES.is_match(no), "{no}");
        }
    }
}

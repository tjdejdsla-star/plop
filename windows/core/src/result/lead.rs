//! 안내 줄의 윗말(lead). 스레드 이름은 답에 적힌 이름과 같은 이름표로 적고([이름](plop:thread/번호)), 그 아래 글은 body 로 나눈다.
//! 번호 0 은 눌러도 갈 곳이 없는 이름표다. text 는 그대로 두어, 이 칸을 모르는 앱은 전처럼 보인다.
use crate::util::{cut, one_line};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 화면은 폭에 맞춰 스스로 줄인다. 이보다 긴 이름은 어느 폭에서도 다 보이지 않는다
const NAME: usize = 60;

pub fn chip(name: &str, thread: i64) -> String {
    let name = one_line(name).replace('[', "(").replace(']', ")");
    format!("[{}](plop:thread/{})", cut(name.trim(), NAME), thread.max(0))
}

pub fn put(it: &mut Value, say: String, body: &str) {
    it["lead"] = json!({"say": say, "body": body});
}

/// 저장된 안내 문장과 그것을 줄인 말. {} 는 이름표, {home} 은 프로젝트다.
static SAID: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        (r"「.*」는 앞서 맡긴 「(?<name>.*)」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요", "앞서 맡긴 {} 일을 고쳐서 진행해요"),
        (r"「.*」는 이미 하는 중인 「(?<name>.*)」와 같은 일이라 따로 하지 않고 그 일에 합쳤어요", "이미 하는 중인 {} 일에 합쳤어요"),
        (r"「.*」는 이미 기다리는 「(?<name>.*)」와 같은 일이라 따로 하지 않고 그 일에 합쳤어요", "이미 기다리는 {} 일에 합쳤어요"),
        (r"「.*」는 이미 끝낸 「(?<name>.*)」에서 처리된 내용이라 새로 진행하지 않았어요", "이미 끝낸 {} 일에서 처리해 새로 하지 않았어요"),
        (r"「.*」는 앞서 맡긴 「(?<name>.*)」를 바로잡는 말로 알아들었어요\. 그 일은 멈추고 .*이어서 해요", "앞서 맡긴 {} 일을 멈추고 이어서 해요"),
        (r"이 부탁은 '(?<name>.*)'에 이어지는 일이라 그 스레드로 옮겼어요", "{}에 이어지는 일이라 그 스레드로 옮겼어요"),
        (r"이 부탁은 '(?<name>.*)'에서 앞 일이 끝나면 시작해요", "{}에서 앞 일이 끝나면 시작해요"),
        (r"이 부탁은 '(?<home>.*)'에 관한 일이라 '(?<name>.*)' 스레드로 옮겼어요", "{home}에 관한 일이라 {} 스레드로 옮겼어요"),
        (r"이 부탁은 하던 일과 달라서 '(?<name>.*)' 스레드로 옮겼어요", "하던 일과 달라서 {} 스레드로 옮겼어요"),
        (r"이 부탁은 '(?<name>.*)' 스레드로 옮겼어요", "{} 스레드로 옮겼어요"),
        (r"[「‘'](?<name>[^\n]+)[」’'] 스레드에서 열어요", "{} 스레드에서 열어요"),
    ]
    .map(|(said, short)| (Regex::new(&format!(r"(?s)^{said}\.?(?: \((?<sum>.*)\))?$")).expect("고정 정규식"), short))
    .into()
});

/// 저장된 안내 문장이면 윗말을 싣는다. thread 는 이름표가 여는 스레드다.
pub fn saved(it: &mut Value, thread: i64) {
    let Some((say, body)) = it["text"].as_str().and_then(|text| short(text, thread)) else { return };
    put(it, say, &body);
}

pub fn is_saved(text: &str) -> bool {
    SAID.iter().any(|(said, _)| said.is_match(text.trim()))
}

fn short(text: &str, thread: i64) -> Option<(String, String)> {
    let (c, short) = SAID.iter().find_map(|(said, short)| Some((said.captures(text.trim())?, short)))?;
    let part = |name| c.name(name).map_or("", |m| m.as_str());
    // 바로잡은 줄은 이어받은 스레드에 붙어, 멈춘 일의 자리를 가리키지 않는다
    let thread = if short.contains("멈추고") { 0 } else { thread };
    Some((short.replace("{home}", part("home")).replace("{}", &chip(part("name"), thread)), part("sum").to_string()))
}

/// 보고 있는 스레드의 이름표는 누르지 않는다.
pub fn stay(it: &mut Value, here: i64) {
    if let Some(say) = it["lead"]["say"].as_str() {
        it["lead"]["say"] = json!(say.replace(&format!("](plop:thread/{here})"), "](plop:thread/0)"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead(text: &str) -> Value {
        let mut it = json!({"text": text});
        saved(&mut it, 7);
        assert_eq!(it["text"], text, "옛 앱이 읽는 글은 그대로");
        it["lead"].take()
    }

    #[test]
    fn a_saved_notice_becomes_a_short_line_with_the_thread_as_a_chip() {
        for (text, say) in [
            ("「값 고치기」는 앞서 맡긴 「메뉴판」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요.", "앞서 맡긴 [메뉴판](plop:thread/7) 일을 고쳐서 진행해요"),
            ("「메뉴」는 이미 하는 중인 「메뉴판」와 같은 일이라 따로 하지 않고 그 일에 합쳤어요.", "이미 하는 중인 [메뉴판](plop:thread/7) 일에 합쳤어요"),
            (
                "「값」는 앞서 맡긴 「메뉴판」를 바로잡는 말로 알아들었어요. 그 일은 멈추고 가게 쪽에서 이어서 해요.",
                "앞서 맡긴 [메뉴판](plop:thread/0) 일을 멈추고 이어서 해요",
            ),
            ("이 부탁은 '가게'에 관한 일이라 '간판' 스레드로 옮겼어요", "가게에 관한 일이라 [간판](plop:thread/7) 스레드로 옮겼어요"),
            ("이 부탁은 '가을 짐'에서 앞 일이 끝나면 시작해요.", "[가을 짐](plop:thread/7)에서 앞 일이 끝나면 시작해요"),
            ("「가을 짐」 스레드에서 열어요.", "[가을 짐](plop:thread/7) 스레드에서 열어요"),
        ] {
            assert_eq!(lead(text), json!({"say": say, "body": ""}));
        }
        let done = "「메뉴」는 이미 끝낸 「메뉴판」에서 처리된 내용이라 새로 진행하지 않았어요. (값 (원)까지 적었어요.)";
        assert_eq!(lead(done)["body"], "값 (원)까지 적었어요.");
    }

    #[test]
    fn ordinary_words_get_no_lead() {
        for text in ["메뉴판을 고쳐서 진행해요.", "이 부탁은 다른 스레드로 옮겼어요", "「메뉴판」 일을 이어서 할게요."] {
            assert!(lead(text).is_null(), "{text}");
        }
    }

    #[test]
    fn a_name_cannot_break_the_chip_and_the_open_thread_is_not_a_link() {
        assert_eq!(chip("[가게]\n메뉴판", 3), "[(가게) 메뉴판](plop:thread/3)");
        assert!(chip(&"긴 이름 ".repeat(40), 3).chars().count() < 90);
        let mut it = json!({"lead": {"say": format!("{}에서 물었어요", chip("메뉴판", 3))}});
        stay(&mut it, 33);
        assert_eq!(it["lead"]["say"], "[메뉴판](plop:thread/3)에서 물었어요");
        stay(&mut it, 3);
        assert_eq!(it["lead"]["say"], "[메뉴판](plop:thread/0)에서 물었어요");
    }

    #[test]
    fn every_lead_has_english() {
        let name = chip("Menu", 7);
        let moved = SAID.iter().map(|(_, short)| short.replace("{home}", "Shop").replace("{}", &name));
        let asked = ["물었어요", "맡겼어요", "답했어요", "답을 쓰고 있어요", "답하지 못했어요"].map(|verb| format!("{name}에서 {verb}"));
        assert_eq!(crate::testing::without_english(moved.chain(asked)), Vec::<String>::new());
    }
}

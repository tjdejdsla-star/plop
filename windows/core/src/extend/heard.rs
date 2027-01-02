//! 작성칸에서: "노션 연결해 줘"와 "이 스킬 붙여 줘 https://…"를 알아듣는다.
use super::{connect, staged};
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{rules, talk};

const MOST: usize = 600;

rx!(ADD, r"(?i)(플러그인|스킬|skill|plugin|mcp|기능)\S*\s*.{0,10}(붙여|붙이|추가|설치|받아)");
rx!(URL, r#"https://[A-Za-z0-9.\-]+/[^\s'"<>]{1,300}"#);
// 받아서 붙일 수 있는 것이 놓이는 자리
rx!(PLACE, r"(?i)//(?:[\w-]+\.)*(?:github|gitlab|bitbucket|codeberg)\.|\.(?:zip|git|plugin|skill|json|md)(?:$|[?#])");
rx!(JOIN, r"(?i)연결|이어|잇|붙여|붙이|connect");

/// 붙여 달라며 준 주소.
fn wanted(text: &str) -> Option<&str> {
    if text.chars().count() > MOST || !ADD.is_match(text) {
        return None;
    }
    URL.find(text).map(|m| m.as_str().trim_end_matches(['.', ',', ')']))
}

/// 알아들었으면 답할 말과, 뒤에서 할 일을 시작한다. by_ai 면 뚜렷한 말만 받는다: 이어서 무엇을 해 달라는 말은 AI 가 읽는다.
pub fn heard(app: &A, text: &str, by_ai: bool) -> Option<String> {
    let text = text.trim();
    if let Some(s) = connect::wanted(text) {
        let rest = JOIN.replace_all(&regex::Regex::new(&format!("(?i){}", s.words)).ok()?.replace_all(text, " "), " ").into_owned();
        if by_ai && !rules::only_filler(&rest) {
            return None;
        }
        behind(app, move |app| {
            let out = connect::connect(app, s);
            if out["state"] == "ready" {
                talk::say(app, st(&out["text"]), Value::Null);
            }
        });
        return Some(format!("{} 이어져 있는지 볼게요. 이어야 하면 카드를 올려 둘게요.", tie(s.name, "이", "가")));
    }
    let url = wanted(text).filter(|u| !by_ai || PLACE.is_match(u))?.to_string();
    behind(app, move |app| {
        if let Err(e) = staged::add(app, &json!({"url": url}), false) {
            talk::say(app, &format!("받지 못했어요. {}", e.msg), Value::Null);
        }
    });
    Some("다운로드해서 확인할게요. 확인이 끝나면 추가할지 묻는 카드를 보여 드릴게요.".into())
}

fn behind(app: &A, go: impl FnOnce(&A) + Send + 'static) {
    // 시험에서는 밖에 묻지 않는다
    if cfg!(test) {
        return;
    }
    let app = app.clone();
    App::thread("extend-heard", move || crate::pieces::safely("extend", "붙이기", || go(&app)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;

    #[test]
    fn a_plain_wish_is_taken_and_a_longer_task_is_left_to_the_ai() {
        let p = Plop::new();
        assert!(heard(&p.app, "노션 연결해 줘", true).is_some_and(|s| s.contains("Notion")));
        assert!(heard(&p.app, "이 스킬 붙여 줘 https://github.com/a/b", true).is_some());
        for left in ["노션 연결해서 회의록을 표로 정리해 줘", "이 기능 추가해 줘 https://blog.example/post", "표를 만들어 줘"] {
            assert!(heard(&p.app, left, true).is_none(), "{left}");
        }
        assert_eq!(wanted("플러그인 설치해 줘 (https://a.example/x.zip)."), Some("https://a.example/x.zip"));
    }
}

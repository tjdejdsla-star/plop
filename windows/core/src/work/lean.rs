//! 일 지시문(work.md)을 일에 맞게 덜어 낸다(server/leanprompt.py).
//! `<!-- part:이름 when=정규식 about=설명 -->` 덩이 가운데 이 일에 맞는 것만 붙이고, 나머지는 파일로 두고 한 줄만 남긴다.
//! 앞부분(몸통)이 모든 일에 같아야 새 일이 앞 일의 캐시를 그대로 읽는다.
use crate::conf;
use crate::store::Row;
use crate::util::*;
use regex::{Regex, RegexBuilder};
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!-- part:(\w+) when=(.*?) about=(.*?) -->\n(.*?)<!-- /part -->\n?").unwrap());
/// 답의 꼴. 완주는 다 끝난 뒤에 따로 물으므로 일하는 동안에는 뺀다
static ANSWER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!-- answer -->\n(.*?)<!-- /answer -->\n").unwrap());
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<!-- /?part[^>]*-->\n?").unwrap());

/// 답의 꼴([답 쓰기]와 [끝맺는 줄])만.
pub fn answer(text: &str) -> String {
    ANSWER.captures_iter(text).map(|c| c[1].to_string()).collect::<String>().trim().into()
}

/// 이 일의 지시문. plain 이면 답의 꼴을 뺀다.
pub fn split(text: &str, j: &Row, plain: bool) -> String {
    let text = ANSWER.replace_all(text, if plain { "" } else { "$1" });
    let cfg = conf::get()["lean_prompt"].clone();
    if truthy(&cfg["off"]) {
        return MARK.replace_all(&text, "").into_owned();
    }
    let about = head(&["title", "raw", "body", "cat", "need", "followup", "uses"].map(|k| j.s(k)).join(" "), 6000);
    fit(&text, &about, &cfg["always"], &conf::data().join("run").join("work-parts"))
}

fn fit(text: &str, about: &str, always: &Value, dir: &Path) -> String {
    let (mut on, mut later) = (vec![], vec![]);
    for c in PART.captures_iter(text) {
        let (name, when, what, body) = (&c[1], &c[2], c[3].trim(), &c[4]);
        if body.trim().lines().count() < 2 {
            continue; // 윈도우에 없는 도구 이야기뿐이라 제목만 남은 덩이
        }
        let listed = always.as_array().into_iter().flatten().any(|a| a == name);
        // 틀린 정규식은 맞는 것으로 친다: 안내가 빠지는 것보다 하나 더 붙는 편이 낫다
        let hit = listed || RegexBuilder::new(when).case_insensitive(true).build().map(|r| r.is_match(about)).unwrap_or(true);
        let path = dir.join(format!("{name}.md"));
        if hit || !keep(&path, body) {
            on.push(body.trim().to_string());
        } else {
            later.push(format!("- {what}: `{name}.md`"));
        }
    }
    let mut out = PART.replace_all(text, "").trim_end().to_string();
    if !on.is_empty() {
        out += &format!("\n\n[이 일에 맞는 안내]\n{}", on.join("\n\n"));
    }
    if !later.is_empty() {
        out += &format!("\n\n[필요할 때만 읽을 안내] 해당할 때만 `{}` 폴더에서 읽는다.\n{}", dir.display(), later.join("\n"));
    }
    out + "\n"
}

/// 덩이를 파일로 둔다. 이미 같으면 그대로. 두지 못하면 false.
fn keep(path: &Path, body: &str) -> bool {
    std::fs::read_to_string(path).is_ok_and(|old| old == body) || write_file(path, body.as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_of_the_answer_is_left_out_while_the_work_goes_on() {
        let text = crate::prompts::read("work.md");
        let form = answer(&text);
        assert!(form.starts_with("<!-- resultlog") && form.contains("[끝맺는 줄]") && !form.contains("[고르기] "), "{form}");
        let (whole, plain) = (split(&text, &Row::default(), false), split(&text, &Row::default(), true));
        assert!(whole.contains("[답 쓰기]") && !whole.contains("answer -->"));
        assert!(!plain.contains("[답 쓰기]") && !plain.contains("answer -->") && plain.contains("[고르기] "));
    }

    #[test]
    fn a_found_thing_is_tried_on_my_own_work() {
        let text = crate::prompts::read("work.md");
        let of = |raw: &str| split(&text, &Row(serde_json::json!({"raw": raw}).as_object().unwrap().clone()), false);
        assert!(of("표지 바꾸기\n[참고 메모 #3 · 두 색 표지]").contains("[자료를 써 보기]"));
        assert!(!of("표지 바꾸기").contains("[자료를 써 보기]"));
    }

    #[test]
    fn hangul_instructions_travel_with_the_form() {
        let text = crate::prompts::read("work.md");
        assert!(!text.contains("{hangul_tool}"));
        for about in ["한글 문서", "내년 계획서 서식 그대로", "학교.HWPX"] {
            let out = fit(&text, about, &Value::Null, &crate::temp::folder("hangul"));
            assert!(out.contains("[한글 문서]") && out.contains("최초 원본"));
        }
    }

    #[test]
    fn only_parts_that_fit_are_kept() {
        let dir = crate::temp::folder("parts");
        let text = "몸통\n<!-- part:screen when=화면|ui about=화면을 고칠 때 -->\n[화면]\n화면 안내\n<!-- /part -->\n<!-- part:phone when=아이폰 about=폰 일 -->\n[폰]\n폰 안내\n<!-- /part -->\n<!-- part:tools when=도구 about=도구 만들기 -->\n[도구]\n<!-- /part -->\n끝";
        let out = fit(text, "UI 를 고쳐 줘", &Value::Null, &dir);
        assert!(out.starts_with("몸통\n끝\n\n[이 일에 맞는 안내]\n[화면]\n화면 안내\n\n[필요할 때만 읽을 안내]"), "{out}");
        assert!(out.contains("- 폰 일: `phone.md`") && !out.contains("폰 안내"));
        assert_eq!(out.matches(dir.to_str().unwrap()).count(), 1);
        assert!(!out.contains("도구"), "제목만 남은 덩이는 없는 것으로 친다");
        assert_eq!(std::fs::read_to_string(dir.join("phone.md")).unwrap(), "[폰]\n폰 안내\n");
    }
}

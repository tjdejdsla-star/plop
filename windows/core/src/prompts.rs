//! AI 에게 주는 지시문(server/prompts/*.md). 담긴 글에 설정값을 채워 준다.
//! 자료 폴더의 prompts/ 에 같은 이름이 있으면 그것을 먼저 쓴다(사람마다 다른 말투를 둘 자리).
use crate::util::*;
use crate::{conf, web};
use serde_json::Value;

/// 지시문 하나: `prompts::read("talk.md")`. 없으면 빈 글.
pub fn read(name: &str) -> String {
    let mine = std::fs::read_to_string(conf::data().join("prompts").join(name)).ok();
    let mut text = mine.or_else(|| web::text(&format!("prompts/{name}"))).unwrap_or_default();
    for (k, v) in fills() {
        text = text.replace(k, &v);
    }
    text
}

fn fills() -> Vec<(&'static str, String)> {
    let c = conf::get();
    let work = conf::work_dir().to_string_lossy().into_owned();
    let under = |key: &str| std::path::Path::new(&work).join(st(&c[key])).to_string_lossy().into_owned();
    let notes: Vec<String> =
        c["cats"].as_array().into_iter().flatten().filter(|x| truthy(&x["desc"])).map(|x| format!("{}={}", st(&x["name"]), st(&x["desc"]))).collect();
    let cats = if notes.is_empty() { String::new() } else { format!("({}, 그 밖은 {})", notes.join(", "), text_or(&c["default_cat"], "작업실")) };
    vec![
        ("{owner}", conf::owner_text()),
        ("{owner_name}", conf::owner_name()),
        ("{guide}", under("guide_file")),
        ("{guide_file}", st(&c["guide_file"]).into()),
        ("{workshop}", st(&c["workshop"]).into()),
        ("{drafts}", conf::drafts()),
        ("{trash}", under("trash")),
        ("{cat_notes}", cats),
        ("{report_rule}", crate::result::report_rule()),
        ("{work_dir}", work.clone()),
        ("{help}", String::new()),
        ("{here}", String::new()),
    ]
}

fn text_or(v: &Value, other: &str) -> String {
    match st(v) {
        "" => other.into(),
        s => s.into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn places_are_filled() {
        let t = super::read("talk.md");
        assert!(t.len() > 1000 && !t.contains("{owner") && !t.contains("{work_dir}"));
        assert_eq!(super::read("없는 것.md"), "");
    }
}

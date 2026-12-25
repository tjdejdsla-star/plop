//! AI 에게 주는 지시문(server/prompts/*.md). 담긴 글에 설정값을 채워 준다.
//! 자료 폴더의 prompts/ 에 같은 이름이 있으면 그것을 먼저 쓴다(사람마다 다른 말투를 둘 자리).
use crate::prelude::*;
use crate::web;
use std::path::PathBuf;

/// 지시문 하나: `prompts::read("talk.md")`. 없으면 빈 글.
pub fn read(name: &str) -> String {
    let mine = std::fs::read_to_string(conf::data().join("prompts").join(name)).ok();
    let mut text = mine.or_else(|| web::text(&format!("prompts/{name}"))).unwrap_or_default();
    for (k, v) in fills() {
        text = text.replace(k, &v);
    }
    text
}

const GUIDE: &str = "plop-쓰는-법.md";

/// plop 쓰는 법을 펴 둔 폴더. 대화 AI 는 이 글을 물을 때만 읽는다.
pub fn guide() -> PathBuf {
    let dir = conf::data().join("run").join("guide");
    let (file, text) = (dir.join(GUIDE), web::text("guide.md").unwrap_or_default());
    if std::fs::read_to_string(&file).map_or(true, |was| was != text) {
        if let Err(e) = write_file(&file, text.as_bytes()) {
            note!("plop 쓰는 법을 펴 두지 못했어요: {e}");
        }
    }
    dir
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
        ("{help}", guide().join(GUIDE).to_string_lossy().into_owned()),
        ("{here}", crate::toolkit::root().to_string_lossy().into_owned()),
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
        let guide = std::fs::read_to_string(super::guide().join(super::GUIDE)).unwrap();
        assert!(guide.starts_with("# plop 쓰는 법") && t.contains(super::GUIDE));
    }
}

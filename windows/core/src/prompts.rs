//! AI 에게 주는 지시문(server/prompts/*.md). 담긴 글에 설정값을 채워 준다.
//! 자료 폴더의 prompts/ 에 같은 이름이 있으면 그것을 먼저 쓴다(사람마다 다른 말투를 둘 자리).
use crate::prelude::*;
use crate::web;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^<!-- (\w+) -->\n").unwrap());

/// 지시문 하나: `prompts::read("talk.md")`. 없으면 빈 글.
pub fn read(name: &str) -> String {
    let mine = std::fs::read_to_string(conf::data().join("prompts").join(name)).ok();
    let mut text = mine.or_else(|| web::text(&format!("prompts/{name}"))).unwrap_or_default();
    for (k, v) in fills() {
        text = text.replace(k, &v);
    }
    text
}

/// `<!-- 이름 -->` 줄로 나눠 적은 지시문의 덩이 하나. 없으면 빈 글.
pub fn part(name: &str, part: &str) -> String {
    let text = read(name);
    let marks: Vec<_> = PART.captures_iter(&text).filter_map(|c| Some((c.get(0)?.range(), c.get(1)?.as_str()))).collect();
    let at = marks.iter().position(|m| m.1 == part);
    let end = |i: usize| marks.get(i + 1).map_or(text.len(), |m| m.0.start);
    at.map_or(String::new(), |i| text[marks[i].0.end..end(i)].trim().to_string())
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
        ("{hangul_tool}", crate::result::hwp::guide()),
        ("{help}", guide().join(GUIDE).to_string_lossy().into_owned()),
        ("python3 {here}/seek.py", format!("{} seek", crate::seek::program())),
        ("python3 {here}/listen.py", format!("{} listen", crate::seek::program())),
        ("사진, 주소, 지도는 plop 이", finds().into()),
        ("{here}", crate::toolkit::root().to_string_lossy().into_owned()),
    ]
}

/// 주소와 지도 그림은 곁의 프로그램이 있을 때만 붙는다. 없는데 붙는다고 하면 AI 가 주소를 말하지 않는다.
fn finds() -> &'static str {
    if crate::rich::knows_places() {
        "사진, 주소, 지도는 plop 이"
    } else {
        "사진과 지도로 가는 길은 plop 이"
    }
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
    fn a_prompt_in_parts_gives_one_part() {
        assert!(super::part("finish.md", "make").starts_with("[완주] 이 일은"));
        assert!(super::part("finish.md", "enough").ends_with("{rows}"));
        assert!(super::part("models.md", "more").lines().count() <= 4);
        assert_eq!(super::part("finish.md", "없는 덩이"), "");
    }

    #[test]
    fn places_are_filled() {
        let data = crate::temp::data("prompts");
        let t = super::read("talk.md");
        assert!(t.len() > 1000 && !t.contains("{owner") && !t.contains("{work_dir}"));
        assert_eq!(super::read("없는 것.md"), "");
        let file = super::guide().join(super::GUIDE);
        assert!(file.starts_with(data) && t.contains(file.to_string_lossy().as_ref()));
        let guide = std::fs::read_to_string(file).unwrap();
        assert!(guide.starts_with("# plop 쓰는 법"));
        assert!(t.contains("사진과 지도로 가는 길은 plop 이 찾아"), "주소를 찾을 수 없으면 찾는다고 하지 않는다");
    }
}

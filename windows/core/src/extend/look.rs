//! plop 에 딸린 스킬 "기본 디자인"(server/skills/look): 화면을 새로 만드는 일에 여백, 글자, 색, 단추의 바탕을 준다.
//!
//! 어느 AI 에게나 파일의 자리를 한 줄로 알린다. Claude 에게만 플러그인으로 붙이면 AI 마다 만드는 것이 달라진다.
//! 받은 꾸러미와 같은 폴더에 펴 둔다. 일이 묻지 않고 읽을 수 있는 자리다.
use super::{pack, servers};
use crate::prelude::*;
use crate::web;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

/// 폴더이자 번호(bundle:plop-look). 받은 꾸러미와 겹치지 않게 plop 을 붙였다
pub const ID: &str = "plop-look";
pub const NAME: &str = "기본 디자인";
pub const ABOUT: &str = "앱이나 웹 화면을 만들 때 여백, 글자, 색, 버튼의 바탕을 잡아요. 원하는 느낌을 말하면 그 느낌을 먼저 따라요.";
const FILES: [&str; 2] = ["SKILL.md", "look.css"];

/// 만들어 달라는 말이거나 화면 이야기. 넓게 잡고, 화면이 없는 일이면 AI 가 지나치게 한다
static FITS: LazyLock<Regex> = LazyLock::new(|| {
    let ko = r"만들|만드|짜\s?(줘|주)|그려|꾸며|디자인|시안|화면|앱|어플|웹|사이트|홈페이지|페이지|대시보드|게임|위젯";
    let en = r"\b(make|build|create|design|redesign|mock-?ups?|prototype|apps?|web\w*|sites?|pages?|screens?|dashboards?|games?|widgets?|ui|ux)\b";
    Regex::new(&format!("(?i){ko}|{en}")).unwrap()
});

pub fn dir() -> PathBuf {
    pack::root().join(ID)
}

/// 펴 둔다. 지워졌거나 판이 바뀌었거나 누가 고쳤으면 다시 편다.
fn lay() -> std::io::Result<()> {
    for name in FILES {
        let (at, text) = (dir().join(name), web::text(&format!("look/{name}")).unwrap_or_default());
        if std::fs::read_to_string(&at).map_or(true, |was| was != text) {
            write_file(&at, text.as_bytes())?;
        }
    }
    Ok(())
}

pub fn on() -> bool {
    !servers::words(&conf::get()["job_kit"]["skip"]).iter().any(|s| s == ID)
}

/// 이 일에 덧붙일 말. 꺼 두었거나 맞지 않는 일이면 빈 글.
pub fn told(text: &str) -> String {
    if !on() || !FITS.is_match(text) {
        return String::new();
    }
    if let Err(e) = lay() {
        note!("기본 디자인을 펴 두지 못했어요: {e}");
        return String::new();
    }
    let file = dir().join(FILES[0]);
    format!(
        "\n\n[만드는 화면의 바탕] 앱, 웹, 대시보드, 게임, 시안처럼 사람이 볼 화면을 새로 만드는 일이면 코드를 쓰기 전에 `{}` 를 읽고 따른다. \
         사용자가 말한 느낌이 그 글보다 먼저다. 화면이 없거나 있는 화면의 한 곳만 고치는 일이면 읽지 않는다.",
        file.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_that_makes_a_screen_is_told_where_the_base_is() {
        crate::temp::data("look");
        for text in ["요리 타이머 만들어 줘", "가게 홈페이지 시안", "가계부 짜줘", "Build me a habit tracker", "a landing page for my cafe"]
        {
            assert!(told(text).contains("SKILL.md"), "{text}");
        }
        for text in ["내일 비 와?", "이 메일 요약해 줘", "사진을 날짜로 정리해 줘", "Summarize this mail"] {
            assert_eq!(told(text), "", "{text}");
        }
        assert!(dir().join("look.css").is_file());
    }

    #[test]
    fn a_changed_file_is_put_back_and_is_not_a_received_pack() {
        crate::temp::data("look");
        told("앱 만들어 줘");
        let file = dir().join("SKILL.md");
        let first = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, "다른 말").unwrap();
        told("앱 만들어 줘");
        assert!(first.contains("# 만드는 화면의 바탕") && std::fs::read_to_string(&file).unwrap() == first);
        assert!(pack::packs().is_empty());
    }

    /// 값의 원본은 docs/디자인.md 하나다. 그쪽이 바뀌면 여기서 걸린다.
    #[test]
    fn the_values_are_the_ones_in_the_design_document() {
        let book = include_str!("../../../../server/docs/디자인.md");
        let css = web::text("look/look.css").unwrap();
        let skill = web::text("look/SKILL.md").unwrap();
        let hex = Regex::new("#[0-9A-F]{6}").unwrap();
        for text in [&css, &skill] {
            let strange: Vec<&str> = hex.find_iter(text).map(|m| m.as_str()).filter(|h| !book.contains(h)).collect();
            assert!(strange.is_empty(), "디자인.md 에 없는 색: {strange:?}");
        }
        for step in ["2 · 4 · 8 · 12 · 16 · 20 · 24 · 32 · 48", "22/28", "28/34"] {
            assert!(skill.contains(step), "{step}");
        }
    }
}

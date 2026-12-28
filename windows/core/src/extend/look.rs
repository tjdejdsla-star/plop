//! plop 에 딸린 스킬 "기본 디자인"(server/skills/look): 화면을 새로 만드는 일에 여백, 글자, 색, 단추의 바탕을 준다.
//!
//! 어느 AI 에게나 파일의 자리를 한 줄로 알린다. Claude 에게만 플러그인으로 붙이면 AI 마다 만드는 것이 달라진다.
//! 내장 서식만 캐시에 펴 둔다. 개인 기록과 같은 곳에 두면 서식을 읽고 결과를 쓰는 일까지 기록 변경으로 보인다.
use super::{pack, servers};
use crate::prelude::*;
use crate::web;
use regex::Regex;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 폴더이자 번호(bundle:plop-look). 받은 꾸러미와 겹치지 않게 plop 을 붙였다
pub const ID: &str = "plop-look";
pub const NAME: &str = "기본 디자인";
pub const ABOUT: &str = "HTML 문서는 무채색에 노랑으로 강조하고 앱과 웹은 용도에 맞춰 꾸며요. 원하는 느낌을 말하면 그 느낌을 먼저 따라요.";
const FILES: [&str; 4] = ["SKILL.md", "look.css", "document.css", "document.js"];

/// 만들어 달라는 말이거나 화면 이야기. 넓게 잡고, 화면이 없는 일이면 AI 가 지나치게 한다
static FITS: LazyLock<Regex> = LazyLock::new(|| {
    let ko = r"만들|만드|짜\s?(줘|주)|그려|꾸며|디자인|시안|화면|앱|어플|웹|사이트|홈페이지|페이지|대시보드|게임|위젯";
    let en = r"\b(make|build|create|design|redesign|mock-?ups?|prototype|apps?|web\w*|sites?|pages?|screens?|dashboards?|games?|widgets?|ui|ux)\b";
    Regex::new(&format!(r"(?i){ko}|{en}|html|\.htm\b|에이치티엠엘")).unwrap()
});

pub fn dir() -> PathBuf {
    // 따로 켠 사본은 평소 쓰는 plop의 캐시와 섞이지 않는다.
    if conf::is_copy() {
        return pack::root().join(ID);
    }
    let cache = if cfg!(target_os = "macos") { crate::toolkit::root() } else { conf::data().with_file_name("cache") };
    cache.join(ID)
}

/// 캐시가 다른 곳을 가리키면 그곳을 읽거나 서식을 덮어쓰지 않는다.
fn direct(path: &Path, folder: bool) -> io::Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::ErrorKind::InvalidInput.into()); // reparse point
        }
    }
    if (folder && meta.is_dir()) || (!folder && meta.is_file()) {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// 지워졌거나 판이 바뀌었거나 누가 고쳤으면 다시 편다.
fn lay() -> io::Result<()> {
    let dir = dir();
    if let Some(root) = dir.parent() {
        direct(root, true)?;
    }
    direct(&dir, true)?;
    for name in FILES {
        let at = dir.join(name);
        direct(&at, false)?;
        let text = web::text(&format!("look/{name}")).ok_or(io::ErrorKind::NotFound)?;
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
        "\n\n[만드는 화면의 바탕] HTML 문서나 앱, 웹, 대시보드, 게임, 시안을 새로 만들 때는 먼저 `{}` 를 읽는다. \
         사용자의 요청, 지정된 MCP·스킬 고유의 콘셉트와 기존 양식을 먼저 따른다. 모양이 정해진 결과에 기본 서식을 덧씌우지 않는다. 그 밖의 독립 HTML 문서와 직접 눌러 보는 HTML은 그 옆 document.css의 plop 양식(무채색, 노란 강조, 스쿼클)을 쓰고, document.js로 내용과 실제 너비에 맞춘다. 반복되는 설명은 빼고 읽을 내용과 첫 조작을 먼저 둔다. 후보의 내용만 비교할 때는 한 화면에서 바꿔 본다. 기본값은 배치와 조작에만 쓴다. 제목과 내용은 요청한 대상에 맞춘다. plop 자체를 위한 작업이나 명시한 요청이 아니면 plop 이름, 로고와 앱 틀을 넣지 않는다. \
         화면이나 HTML 문서를 만들지 않거나 기존 화면의 한 곳만 고치면 건너뛴다.",
        file.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_design_is_separate_from_private_records() {
        let sandbox = crate::temp::data("look-place");
        let usual = conf::usual_data();
        // 경로만 계산한다. 실제 캐시에는 쓰지 않는다.
        conf::use_data(&usual);
        let at = dir();
        conf::use_data(&sandbox);
        assert!(!at.starts_with(&usual));
        let cache = if cfg!(target_os = "macos") { conf::home().join("Library/Caches/plop") } else { usual.with_file_name("cache") };
        assert_eq!(at, cache.join(ID));
        assert!(dir().starts_with(sandbox));
    }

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

    #[cfg(unix)]
    #[test]
    fn a_link_never_becomes_a_design_file() {
        crate::temp::data("look-link");
        std::fs::create_dir_all(dir()).unwrap();
        let sample = conf::data().join("sample.txt");
        std::fs::write(&sample, "그대로").unwrap();
        std::os::unix::fs::symlink(&sample, dir().join("SKILL.md")).unwrap();
        assert!(told("HTML 만들어 줘").is_empty());
        assert_eq!(std::fs::read_to_string(sample).unwrap(), "그대로");
    }

    #[test]
    fn html_documents_get_the_same_sheet_as_the_reader() {
        crate::temp::data("look-html");
        for text in ["html출력양식", "표를 HTML로", "export a report as .htm"] {
            let note = told(text);
            assert!(note.contains("document.css") && note.contains("document.js") && note.contains("스쿼클"), "{text}");
        }
        let sheet = std::fs::read_to_string(dir().join("document.css")).unwrap();
        assert!(sheet.contains("ol.sequence") && sheet.contains(".sequence.across"));
        assert!(crate::result::page::page("", &[]).contains(&sheet));
        let fit = std::fs::read_to_string(dir().join("document.js")).unwrap();
        assert!(fit.contains("ResizeObserver") && fit == web::text("look/document.js").unwrap());
    }

    /// 값의 원본은 docs/디자인.md 하나다. 그쪽이 바뀌면 여기서 걸린다.
    #[test]
    fn the_values_are_the_ones_in_the_design_document() {
        let book = include_str!("../../../../server/docs/디자인.md");
        let css = web::text("look/look.css").unwrap();
        let document = web::text("look/document.css").unwrap();
        let skill = web::text("look/SKILL.md").unwrap();
        let hex = Regex::new("#[0-9A-F]{6}").unwrap();
        for text in [&css, &document, &skill] {
            let strange: Vec<&str> = hex.find_iter(text).map(|m| m.as_str()).filter(|h| !book.contains(h)).collect();
            assert!(strange.is_empty(), "디자인.md 에 없는 색: {strange:?}");
        }
        for step in ["2 · 4 · 8 · 12 · 16 · 20 · 24 · 32 · 48", "22/28", "28/34"] {
            assert!(skill.contains(step), "{step}");
        }
    }
}

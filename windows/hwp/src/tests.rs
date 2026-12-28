use super::*;
use std::path::PathBuf;

const SAID: &str = "가정통신문 12월 급식 안내";

/// 시험하는 동안만 있는 폴더.
struct Room(PathBuf);

impl Room {
    fn new(name: &str) -> Room {
        let at = std::env::temp_dir().join(format!("plop-hwp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        Room(at)
    }

    fn run(&self, how: &str, doc: &str, most: u32) -> Result<u32, String> {
        let at = |s: &str| self.0.join(s).to_string_lossy().into_owned();
        run(&[how.into(), at(doc), at(""), most.to_string()])
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 표가 있는 두 쪽짜리 안내문.
fn made() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    let lines = [SAID, "학부모님, 안녕하세요. 12월 급식을 다음과 같이 안내합니다.", "", "둘째 쪽: 알레르기가 있는 학생은 담임 선생님께 알려 주세요."];
    for (n, line) in lines.iter().enumerate() {
        doc.insert_text_native(0, n, 0, line).unwrap();
        if n + 1 < lines.len() {
            doc.split_paragraph_native(0, n, line.chars().count(), None).unwrap();
        }
    }
    doc.insert_page_break_native(0, 3, 0).unwrap();
    doc.create_table_native(0, 2, 0, 3, 2).unwrap();
    for (n, text) in ["날짜", "밥과 반찬", "12월 1일", "잡곡밥, 미역국, 불고기", "12월 2일", "비빔밥, 두부 된장국"].iter().enumerate()
    {
        doc.insert_text_in_cell_native(0, 2, 0, n, 0, 0, text).unwrap();
    }
    doc
}

/// 화면 점검(check/areas/hwp.mjs)이 쓰는 문서를 다시 만든다: cargo test -- --ignored samples
#[test]
#[ignore]
fn write_the_samples_again() {
    let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("../check/samples");
    std::fs::write(to.join("급식 안내.hwp"), made().export_hwp_native().unwrap()).unwrap();
    std::fs::write(to.join("급식 안내.hwpx"), made().export_hwpx_native().unwrap()).unwrap();
}

/// 그림 안의 글. 글자마다 자리가 있어 낱낱이 적힌다.
fn letters(svg: &str) -> String {
    svg.split('<').filter_map(|x| x.split_once('>')).map(|x| x.1.trim()).collect()
}

#[test]
fn both_kinds_of_documents_become_pictures_and_a_pdf() {
    let room = Room::new("both");
    std::fs::write(room.0.join("a.hwp"), made().export_hwp_native().unwrap()).unwrap();
    std::fs::write(room.0.join("a.hwpx"), made().export_hwpx_native().unwrap()).unwrap();
    for name in ["a.hwp", "a.hwpx"] {
        let all = room.run("svg", name, 40).unwrap();
        assert_eq!(all, 2, "{name}");
        let first = std::fs::read_to_string(room.0.join("r000.svg")).unwrap();
        assert!(letters(&first).contains(&SAID.replace(' ', "")) || letters(&first).contains(SAID), "{name}: {}", letters(&first));
        room.run("pdf", name, 40).unwrap();
        assert!(std::fs::read(room.0.join("preview.pdf")).unwrap().starts_with(b"%PDF-"), "{name}");
    }
}

#[test]
fn what_is_not_a_document_is_refused() {
    let room = Room::new("not");
    std::fs::write(room.0.join("a.hwp"), "한글 문서가 아니에요").unwrap();
    assert!(room.run("svg", "a.hwp", 40).is_err());
    assert!(room.run("svg", "없는 것.hwp", 40).is_err());
    assert!(run(&["svg".into()]).is_err());
}

#[test]
fn only_requested_words_change_in_the_original_form() {
    let room = Room::new("fill");
    for (kind, bytes) in [("hwp", made().export_hwp_native().unwrap()), ("hwpx", made().export_hwpx_native().unwrap())] {
        let name = format!("새 파일.{kind}");
        let src = room.0.join(format!("원본.{kind}"));
        let dst = room.0.join(&name);
        std::fs::write(&src, &bytes).unwrap();
        let fill = |s: &str| form::fill(src.to_str().unwrap(), dst.to_str().unwrap(), s.as_bytes());
        for wrong in [r#"[["12월","1월"]]"#, r#"[["없는 문구","문구"]]"#, r#"[["비빔밥","국"],["비빔","밥"]]"#] {
            assert!(fill(wrong).is_err() && !dst.exists());
        }
        let edits = r#"[["가정통신문 12월 급식 안내","겨울 급식 안내"],["미역국","감자국"],["비빔밥","밥 & 반찬"]]"#;
        assert_eq!(fill(edits).unwrap(), 2);
        let revised = std::fs::read(&dst).unwrap();
        assert!(fill(edits).is_err());
        assert_eq!(bytes, std::fs::read(&src).unwrap());
        assert_eq!(revised, std::fs::read(&dst).unwrap());
        let doc = DocumentCore::from_bytes(&revised).unwrap();
        let text = doc.extract_page_text_native(0).unwrap();
        assert!(text.contains("겨울 급식 안내") && text.contains("감자국") && text.contains("밥 & 반찬") && !text.contains("미역국"), "{kind}: {text}");
        assert!(doc.extract_page_text_native(1).unwrap().contains("알레르기"));
        assert_eq!(room.run("cover", &name, 1).unwrap(), 2);
        let png = std::fs::read(room.0.join("first.png")).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(part(kind, &bytes, "DocInfo", "Contents/header.xml"), part(kind, &revised, "DocInfo", "Contents/header.xml"));
        assert_eq!(part(kind, &revised, "PrvImage", "Preview/PrvImage.png"), png);
    }
}

fn part(kind: &str, bytes: &[u8], hwp: &str, hwpx: &str) -> Vec<u8> {
    use std::io::{Cursor, Read};
    let mut out = vec![];
    if kind == "hwp" {
        cfb::CompoundFile::open(Cursor::new(bytes)).unwrap().open_stream(hwp).unwrap().read_to_end(&mut out).unwrap();
    } else {
        zip::ZipArchive::new(Cursor::new(bytes)).unwrap().by_name(hwpx).unwrap().read_to_end(&mut out).unwrap();
    }
    out
}

#[test]
fn a_file_name_cannot_convert_a_document() {
    let room = Room::new("wrong");
    let (src, dst) = (room.0.join("첫 문서.hwpx"), room.0.join("결과.hwpx"));
    std::fs::write(&src, made().export_hwp_native().unwrap()).unwrap();
    let edits = r#"[["미역국","감자국"]]"#;
    assert!(form::fill(src.to_str().unwrap(), dst.to_str().unwrap(), edits.as_bytes()).is_err());
    assert!(!dst.exists());
}

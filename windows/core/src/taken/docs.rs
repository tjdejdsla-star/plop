//! 받은 문서에서 글만 뽑는다(server/dropin.py): 새 오피스 문서와 hwpx, odt(모두 zip 안의 XML), 옛 묶음 문서(old.rs), 글 파일.
//! 워드의 옛 문서(doc, rtf)는 macOS 의 도구가 읽는다. pdf 는 AI 가 직접 열어 읽는다.
use super::ole::Ole;
use super::{decode, front, is_utf8, old, xlsx};
use crate::os;
use crate::reading::html::signs;
use crate::util::*;
use regex::Regex;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 뽑은 글의 최대 글자 수
const MOST: usize = 200_000;
/// zip 안 파일 하나를 풀었을 때의 최대 크기. 표는 커도 읽는다
const PART: u64 = 8 << 20;
pub(super) const WIDE: u64 = 64 << 20;
const PLAIN: usize = 2 << 20;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    TAG = r"<[^>]+>";
    SLIDE_TEXT = r"<a:t>([^<]*)</a:t>";
    HWPX_TEXT = r"<hp:t(?:\s[^>]*)?>([^<]*)</hp:t>";
    ODT_LINE = r"</text:(?:p|h)>|</table:table-row>";
    TRAILING = r"[ \t]+\n";
    GAPS = r"\n{3,}";
}

/// 이름만 다른 같은 꼴의 문서.
fn same(ext: &str) -> &str {
    match ext {
        "docm" | "dotx" => "docx",
        "pptm" | "ppsx" | "potx" => "pptx",
        "xlsm" | "xltx" => "xlsx",
        "hwtx" => "hwpx",
        "hwt" => "hwp",
        "pps" => "ppt",
        "xlt" => "xls",
        "ods" | "odp" => "odt",
        "wps" => "doc",
        _ => ext,
    }
}

/// 글을 뽑을 줄 아는 문서인가.
pub(super) fn known(ext: &str) -> bool {
    matches!(same(ext), "docx" | "pptx" | "xlsx" | "hwpx" | "hwp" | "xls" | "ppt" | "msg" | "odt" | "doc" | "rtf")
}

fn is_plain(ext: &str) -> bool {
    matches!(ext, "txt" | "md" | "csv")
}

/// line 이 읽을 수 있게 해 줄 만한 것인가.
pub(super) fn readable(ext: &str) -> bool {
    known(ext) || is_plain(ext)
}

/// 글만 뽑는다. 못 뽑으면 빈 글.
pub(super) fn extract(path: &Path) -> String {
    let ext = ext(path);
    let text = match same(&ext) {
        "txt" | "md" | "csv" => front(path, PLAIN).map(|raw| decode(&raw, true).unwrap_or_else(|| String::from_utf8_lossy(&raw).into_owned())),
        kind @ ("docx" | "pptx" | "xlsx" | "hwpx" | "odt") => Pack::open(path).map(|mut z| office(&mut z, kind)),
        "hwp" | "xls" | "ppt" | "msg" => Ole::open(path).map(|o| old::text(&o)),
        "doc" | "rtf" => os::media::words(path),
        _ => None,
    };
    let text = TRAILING.replace_all(&text.unwrap_or_default().replace('\r', ""), "\n").into_owned();
    head(GAPS.replace_all(&text, "\n\n").trim(), MOST)
}

/// 문서 줄 아래에 붙일 말. 글을 뽑았으면 옆에 .txt 로 두고 그 자리를 알려 준다.
pub fn line(path: &Path) -> String {
    let ext = ext(path);
    if ext == "pdf" {
        return "\n  (PDF 는 그 파일을 직접 열어 읽는다.)".into();
    }
    let text = extract(path);
    let n = text.chars().count();
    if n == 0 {
        return "\n  뽑은 글: 없음 (이 형식에서는 글을 뽑지 못했다. 직접 열 수 있으면 열어 보고, 열 수 없으면 열지 못했다고 솔직히 말한다)".into();
    }
    if is_plain(&ext) && front(path, PLAIN).is_some_and(|raw| is_utf8(&raw)) {
        return format!("\n  뽑은 글: {} (약 {n}자)", path.display());
    }
    let cut = if n >= MOST { " 앞부분만 뽑았으니 나머지가 필요하면 원본을 다룬다." } else { "" };
    let side = PathBuf::from(format!("{}.txt", path.display()));
    match write_file(&side, text.as_bytes()) {
        Ok(()) => format!("\n  뽑은 글: {} (약 {n}자. 글만 뽑은 것이라 표와 그림의 모양은 빠져 있다.{cut})", side.display()),
        Err(_) => "\n  뽑은 글: 없음 (글을 뽑았지만 저장하지 못했다)".into(),
    }
}

/// 꼬리표를 걷어 낸 글. 줄이 끝나는 자리는 미리 바꿔 둔다.
fn bare(x: &str) -> String {
    signs(&TAG.replace_all(x, ""))
}

fn office(z: &mut Pack, kind: &str) -> String {
    match kind {
        "docx" => bare(&z.text("word/document.xml", PART).replace("</w:p>", "\n").replace("<w:tab/>", "\t")),
        "odt" => bare(&ODT_LINE.replace_all(&z.text("content.xml", WIDE), "\n").replace("<text:tab/>", "\t")),
        "xlsx" => xlsx::text(z),
        "pptx" => {
            let list = z.numbered("ppt/slides/slide", 200);
            let one = |(n, name): (u32, String)| {
                let x = z.text(&name, PART);
                let lines: Vec<String> = SLIDE_TEXT.captures_iter(&x).map(|c| signs(&c[1])).filter(|t| !t.trim().is_empty()).collect();
                format!("[슬라이드 {n}]\n{}", lines.join("\n"))
            };
            list.into_iter().map(one).collect::<Vec<_>>().join("\n\n")
        }
        _ => {
            let list = z.numbered("Contents/section", 100);
            let one = |(_, name): (u32, String)| {
                let x = z.text(&name, PART);
                let para = |p: &str| HWPX_TEXT.captures_iter(p).map(|c| signs(&c[1])).collect::<String>();
                x.split("</hp:p>").map(para).filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n")
            };
            list.into_iter().map(one).collect::<Vec<_>>().join("\n\n")
        }
    }
}

/// XML 이 든 zip.
pub(super) struct Pack(zip::ZipArchive<File>);

impl Pack {
    fn open(path: &Path) -> Option<Pack> {
        zip::ZipArchive::new(File::open(path).ok()?).ok().filter(|z| z.len() <= 5000).map(Pack)
    }

    /// 그 이름의 글. 없거나 most 보다 크면 빈 글.
    pub fn text(&mut self, name: &str, most: u64) -> String {
        let mut raw = vec![];
        if let Ok(f) = self.0.by_name(name) {
            if f.size() > most || f.take(most).read_to_end(&mut raw).is_err() {
                return String::new();
            }
        }
        String::from_utf8_lossy(&raw).into_owned()
    }

    /// "앞이름N.xml" 꼴의 파일을 번호 차례로.
    pub fn numbered(&self, stem: &str, most: usize) -> Vec<(u32, String)> {
        let number = |n: &str| n.strip_prefix(stem)?.strip_suffix(".xml")?.parse().ok();
        let mut l: Vec<(u32, String)> = self.0.file_names().flatten().filter_map(|n| Some((number(&n)?, n.to_string()))).collect();
        l.sort();
        l.truncate(most);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::zipped;
    use super::*;

    fn text_of(name: &str, raw: &[u8]) -> String {
        let p = crate::temp::folder("docs").join(name);
        std::fs::write(&p, raw).unwrap();
        extract(&p)
    }

    #[test]
    fn words_come_out_of_office_files() {
        let doc = zipped(&[("word/document.xml", b"<w:p><w:t>A &amp; B</w:t></w:p><w:p><w:t>C</w:t></w:p>")]);
        assert_eq!((text_of("a.docx", &doc).as_str(), text_of("a.docm", &doc).as_str()), ("A & B\nC", "A & B\nC"));
        let deck = zipped(&[("ppt/slides/slide2.xml", "<a:t>뒤</a:t>".as_bytes()), ("ppt/slides/slide1.xml", "<a:t>앞</a:t>".as_bytes())]);
        assert_eq!(text_of("a.pptx", &deck), "[슬라이드 1]\n앞\n\n[슬라이드 2]\n뒤");
        let odt = zipped(&[("content.xml", b"<text:h>A</text:h><text:p>B<text:tab/>C</text:p>")]);
        assert_eq!(text_of("a.odt", &odt), "A\nB\tC");
        let hwpx = zipped(&[("Contents/section0.xml", b"<hp:p><hp:t>A</hp:t><hp:t>B</hp:t></hp:p><hp:p><hp:t> </hp:t></hp:p><hp:p><hp:t>C</hp:t></hp:p>")]);
        assert_eq!(text_of("a.hwpx", &hwpx), "AB\nC");
        assert_eq!(text_of("a.docx", b"PK broken"), "");
        assert_eq!(text_of("a.txt", "\u{feff}메모\r\n둘".as_bytes()), "메모\n둘");
    }
}

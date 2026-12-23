//! 받은 문서에서 글만 뽑는다(server/dropin.py): docx, pptx, xlsx, hwpx(모두 zip 안의 XML)와 txt, md, csv.
//! pdf 는 AI 가 직접 열어 읽는다. 옛 한글(hwp)·doc·rtf 는 뽑지 못한다.
use crate::os;
use crate::util::*;
use flate2::read::DeflateDecoder;
use regex::Regex;
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

/// 뽑은 글의 최대 글자 수
const MOST: usize = 200_000;
/// zip 안 파일 하나를 풀었을 때의 최대 크기
const PART: u64 = 8 * 1024 * 1024;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    TAG = r"<[^>]+>";
    SLIDE_TEXT = r"<a:t>([^<]*)</a:t>";
    SHARED = r"(?s)<si>(.*?)</si>";
    PIECE = r"<t[^>]*>([^<]*)</t>";
    ROW = r"(?s)<row[^>]*>(.*?)</row>";
    CELL = r"(?s)<c\b([^>]*)>(.*?)</c>";
    VALUE = r"<v>([^<]*)</v>";
    HWPX_TEXT = r"<hp:t(?:\s[^>]*)?>([^<]*)</hp:t>";
    TRAILING = r"[ \t]+\n";
    GAPS = r"\n{3,}";
}

/// 글만 뽑는다. 못 뽑으면 빈 글.
pub(super) fn extract(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let Ok(raw) = std::fs::read(path) else { return String::new() };
    let text = match ext.as_str() {
        "txt" | "md" | "csv" => plain(&raw),
        "docx" | "pptx" | "xlsx" | "hwpx" => Zip::open(&raw).map(|z| office(&z, &ext)).unwrap_or_default(),
        _ => String::new(),
    };
    let text = TRAILING.replace_all(&text.replace('\r', ""), "\n").into_owned();
    head(GAPS.replace_all(&text, "\n\n").trim(), MOST)
}

/// 글 파일. UTF-8 이 아니면 메모장의 유니코드나 예전 한국어 글자표일 수 있다.
fn plain(raw: &[u8]) -> String {
    if let Some(units) = raw.strip_prefix(b"\xff\xfe") {
        let units: Vec<u16> = units.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => os::cp949(raw).unwrap_or_else(|| String::from_utf8_lossy(raw).into_owned()),
    }
}

fn office(z: &Zip, ext: &str) -> String {
    match ext {
        "docx" => {
            let x = z.text("word/document.xml").replace("</w:p>", "\n").replace("<w:tab/>", "\t");
            unescape(&TAG.replace_all(&x, ""))
        }
        "pptx" => {
            let one = |(n, name): (u32, String)| {
                let x = z.text(&name);
                let lines: Vec<String> = SLIDE_TEXT.captures_iter(&x).map(|c| unescape(&c[1])).filter(|t| !t.trim().is_empty()).collect();
                format!("[슬라이드 {n}]\n{}", lines.join("\n"))
            };
            z.numbered("ppt/slides/slide", 200).into_iter().map(one).collect::<Vec<_>>().join("\n\n")
        }
        "xlsx" => sheets(z),
        _ => {
            let one = |(_, name): (u32, String)| {
                let x = z.text(&name);
                let para = |p: &str| HWPX_TEXT.captures_iter(p).map(|c| unescape(&c[1])).collect::<String>();
                x.split("</hp:p>").map(para).filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n")
            };
            z.numbered("Contents/section", 100).into_iter().map(one).collect::<Vec<_>>().join("\n\n")
        }
    }
}

fn sheets(z: &Zip) -> String {
    let joined = |x: &str| PIECE.captures_iter(x).map(|c| unescape(&c[1])).collect::<String>();
    let shared: Vec<String> = SHARED.captures_iter(&z.text("xl/sharedStrings.xml")).map(|c| joined(&c[1])).collect();
    let cell = |attrs: &str, inner: &str| {
        let Some(v) = VALUE.captures(inner).map(|c| c[1].to_string()) else { return joined(inner) };
        match v.parse::<usize>().ok().filter(|_| attrs.contains("t=\"s\"")).and_then(|i| shared.get(i)) {
            Some(s) => s.clone(),
            None => unescape(&v),
        }
    };
    let mut out = vec![];
    for (n, name) in z.numbered("xl/worksheets/sheet", 5) {
        let x = z.text(&name);
        let rows: Vec<String> = ROW
            .captures_iter(&x)
            .take(500)
            .map(|r| CELL.captures_iter(&r[1]).map(|c| cell(&c[1], &c[2])).collect::<Vec<_>>().join("\t"))
            .filter(|r| !r.trim().is_empty())
            .collect();
        if !rows.is_empty() {
            out.push(format!("[시트 {n}]\n{}", rows.join("\n")));
        }
    }
    out.join("\n\n")
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#10;", "\n").replace("&amp;", "&")
}

/// 읽기만 하는 작은 zip. 차례표(central directory)를 읽고 그대로 담긴 것과 deflate 만 푼다.
struct Zip<'a> {
    raw: &'a [u8],
    files: Vec<Entry>,
}

struct Entry {
    name: String,
    deflated: bool,
    packed: usize,
    size: u64,
    at: usize,
}

fn le(raw: &[u8], at: usize, n: usize) -> Option<usize> {
    raw.get(at..at + n).map(|b| b.iter().rev().fold(0usize, |v, x| v << 8 | *x as usize))
}

impl<'a> Zip<'a> {
    fn open(raw: &'a [u8]) -> Option<Zip<'a>> {
        let end = raw.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let count = le(raw, end + 10, 2)?.min(5000);
        let mut at = le(raw, end + 16, 4)?;
        let mut files = vec![];
        for _ in 0..count {
            if raw.get(at..at + 4)? != b"PK\x01\x02" {
                break;
            }
            let (name, more, note) = (le(raw, at + 28, 2)?, le(raw, at + 30, 2)?, le(raw, at + 32, 2)?);
            files.push(Entry {
                name: String::from_utf8_lossy(raw.get(at + 46..at + 46 + name)?).into_owned(),
                deflated: le(raw, at + 10, 2)? == 8,
                packed: le(raw, at + 20, 4)?,
                size: le(raw, at + 24, 4)? as u64,
                at: le(raw, at + 42, 4)?,
            });
            at += 46 + name + more + note;
        }
        Some(Zip { raw, files })
    }

    fn text(&self, name: &str) -> String {
        self.files.iter().find(|f| f.name == name && f.size <= PART).and_then(|f| self.read(f)).unwrap_or_default()
    }

    fn read(&self, f: &Entry) -> Option<String> {
        let start = f.at + 30 + le(self.raw, f.at + 26, 2)? + le(self.raw, f.at + 28, 2)?;
        let packed = self.raw.get(start..start.checked_add(f.packed)?)?;
        if !f.deflated {
            return Some(String::from_utf8_lossy(packed).into_owned());
        }
        let mut out = vec![];
        DeflateDecoder::new(packed).take(PART).read_to_end(&mut out).ok()?;
        Some(String::from_utf8_lossy(&out).into_owned())
    }

    /// "앞이름N.xml" 꼴의 파일을 번호 차례로.
    fn numbered(&self, stem: &str, most: usize) -> Vec<(u32, String)> {
        let mut l: Vec<(u32, String)> =
            self.files.iter().filter_map(|f| Some((f.name.strip_prefix(stem)?.strip_suffix(".xml")?.parse().ok()?, f.name.clone()))).collect();
        l.sort();
        l.truncate(most);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 시험에 쓸 zip 한 개(모두 deflate).
    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut out, mut dir) = (vec![], vec![]);
        for (name, text) in files {
            let mut enc = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
            enc.write_all(text.as_bytes()).unwrap();
            let packed = enc.finish().unwrap();
            let at = out.len() as u32;
            let mut mid = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            mid.extend((packed.len() as u32).to_le_bytes());
            mid.extend((text.len() as u32).to_le_bytes());
            mid.extend((name.len() as u16).to_le_bytes());
            mid.extend([0, 0]);
            out.extend(b"PK\x03\x04");
            out.extend(&mid);
            out.extend(name.as_bytes());
            out.extend(&packed);
            dir.extend(b"PK\x01\x02\x14\x00");
            dir.extend(&mid);
            dir.extend([0u8; 10]);
            dir.extend(at.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        let size = dir.len() as u32;
        out.extend(&dir);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    fn text_of(name: &str, raw: &[u8]) -> String {
        let p = std::env::temp_dir().join(format!("plop-docs-{}-{name}", token(8)));
        std::fs::write(&p, raw).unwrap();
        let t = extract(&p);
        let _ = std::fs::remove_file(&p);
        t
    }

    #[test]
    fn words_come_out_of_office_files() {
        let doc = zip(&[("word/document.xml", "<w:p><w:t>첫 줄 &amp; 끝</w:t></w:p><w:p><w:t>둘째</w:t></w:p>")]);
        assert_eq!(text_of("a.docx", &doc), "첫 줄 & 끝\n둘째");
        let deck = zip(&[("ppt/slides/slide2.xml", "<a:t>뒤</a:t>"), ("ppt/slides/slide1.xml", "<a:t>앞</a:t>")]);
        assert_eq!(text_of("a.pptx", &deck), "[슬라이드 1]\n앞\n\n[슬라이드 2]\n뒤");
        let sheet = zip(&[
            ("xl/sharedStrings.xml", "<si><t>이름</t></si><si><t>값</t></si>"),
            ("xl/worksheets/sheet1.xml", "<row r=\"1\"><c t=\"s\"><v>0</v></c><c t=\"s\"><v>1</v></c></row><row><c><v>3</v></c></row>"),
        ]);
        assert_eq!(text_of("a.xlsx", &sheet), "[시트 1]\n이름\t값\n3");
        assert_eq!(text_of("a.docx", b"PK broken"), "");
        assert_eq!(text_of("a.txt", "\u{feff}메모\r\n둘".as_bytes()), "메모\n둘");
    }
}

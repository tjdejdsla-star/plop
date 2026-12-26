//! 새 엑셀(xlsx)의 시트를 표로: 시트마다 이름을 달고, 빈 칸도 자리를 지키고, 날짜로 보이게 해 둔 수는 날짜로 적는다.
use super::docs::{Pack, WIDE};
use super::sheet::{day, is_day, named, Cells};
use crate::reading::html::signs;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const SHEETS: usize = 40;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    SOUND = r"(?s)<rPh\b.*?</rPh>"; // 일본어 읽는 소리
    PIECE = r"<t(?:\s[^>]*)?>([^<]*)</t>";
    SHARED = r"(?s)<si\b[^>]*>(.*?)</si>";
    LINK = r"<Relationship\b[^>]*>";
    SHEET = r"<sheet\b[^>]*>";
    ATTR = r#"([\w:]+)="([^"]*)""#;
    SHAPE = r"<numFmt\b[^>]*>";
    LOOKS = r"(?s)<cellXfs\b.*?</cellXfs>";
    LOOK = r#"<xf\b[^>]*?numFmtId="(\d+)""#;
    ROW = r"(?s)<row\b([^>]*?)(?:/>|>(.*?)</row>)";
    CELL = r"(?s)<c\b([^>]*?)(?:/>|>(.*?)</c>)";
    VALUE = r"<v[^>]*>([^<]*)</v>";
    OLD_MAC = r#"date1904="(?:1|true)""#;
}

fn attrs(tag: &str) -> HashMap<&str, &str> {
    ATTR.captures_iter(tag).map(|c| (c.get(1).map_or("", |m| m.as_str()), c.get(2).map_or("", |m| m.as_str()))).collect()
}

fn words(x: &str) -> String {
    PIECE.captures_iter(&SOUND.replace_all(x, "")).map(|c| signs(&c[1])).collect()
}

/// "BC12" → 54. 칸의 자리가 적혀 있지 않으면 None.
fn column(at: &str) -> Option<u32> {
    let letters = at.bytes().take_while(u8::is_ascii_uppercase);
    let n = letters.take(3).fold(0, |n, b| n * 26 + (b - b'A') as u32 + 1);
    n.checked_sub(1)
}

/// 시트들이 함께 쓰는 것.
struct Book {
    words: Vec<String>,
    /// 칸의 모습마다 날짜로 보이는가
    dates: Vec<bool>,
    from1904: bool,
}

impl Book {
    fn value(&self, at: &HashMap<&str, &str>, inner: &str) -> String {
        let Some(v) = VALUE.captures(inner).map(|c| signs(&c[1])) else { return words(inner) };
        let shown = match at.get("t").copied().unwrap_or("n") {
            "s" => v.parse().ok().and_then(|i: usize| self.words.get(i).cloned()),
            "b" => Some(if v == "1" { "TRUE" } else { "FALSE" }.into()),
            "n" => {
                let look: Option<usize> = at.get("s").and_then(|s| s.parse().ok());
                look.filter(|i| self.dates.get(*i) == Some(&true)).and_then(|_| day(v.parse().ok()?, self.from1904))
            }
            _ => None,
        };
        shown.unwrap_or(v)
    }

    fn cells(&self, x: &str) -> Cells {
        let (mut cells, mut r) = (Cells::new(), 0);
        for row in ROW.captures_iter(x) {
            r = attrs(&row[1]).get("r").and_then(|n| n.parse().ok()).unwrap_or(r + 1);
            let mut next = 0;
            for cell in CELL.captures_iter(row.get(2).map_or("", |m| m.as_str())) {
                let at = attrs(&cell[1]);
                let c = at.get("r").and_then(|a| column(a)).unwrap_or(next);
                next = c + 1;
                cells.insert((r, c), self.value(&at, cell.get(2).map_or("", |m| m.as_str())));
            }
        }
        cells
    }
}

fn dates(styles: &str) -> Vec<bool> {
    let shape = |c: regex::Captures| {
        let at = attrs(c.get(0)?.as_str());
        Some((at.get("numFmtId")?.parse().ok()?, signs(at.get("formatCode")?)))
    };
    let shapes: HashMap<u32, String> = SHAPE.captures_iter(styles).filter_map(shape).collect();
    let looks = LOOKS.find(styles).map_or("", |m| m.as_str());
    let ids = LOOK.captures_iter(looks).map(|c| c[1].parse().unwrap_or(0));
    ids.map(|id| is_day(shapes.get(&id).map(String::as_str), id)).collect()
}

/// 시트의 (이름, 파일). 차례표가 없으면 파일의 번호대로.
fn sheets(z: &mut Pack, book: &str) -> Vec<(String, String)> {
    let links = z.text("xl/_rels/workbook.xml.rels", WIDE);
    let file = |tag: &str| {
        let at = attrs(tag);
        let to = at.get("Target")?.trim_start_matches('/');
        Some((at.get("Id")?.to_string(), format!("xl/{}", to.strip_prefix("xl/").unwrap_or(to))))
    };
    let files: HashMap<String, String> = LINK.find_iter(&links).filter_map(|m| file(m.as_str())).collect();
    let sheet = |tag: &str| {
        let at = attrs(tag);
        Some((signs(at.get("name")?), files.get(*at.get("r:id")?)?.clone()))
    };
    let all: Vec<_> = SHEET.find_iter(book).filter_map(|m| sheet(m.as_str())).collect();
    if all.is_empty() {
        return z.numbered("xl/worksheets/sheet", SHEETS).into_iter().map(|(n, name)| (n.to_string(), name)).collect();
    }
    all
}

pub(super) fn text(z: &mut Pack) -> String {
    let front = z.text("xl/workbook.xml", WIDE);
    let list = sheets(z, &front);
    let book = Book {
        words: SHARED.captures_iter(&z.text("xl/sharedStrings.xml", WIDE)).map(|c| words(&c[1])).collect(),
        dates: dates(&z.text("xl/styles.xml", WIDE)),
        from1904: OLD_MAC.is_match(&front),
    };
    let all: Vec<(String, Cells)> = list.into_iter().take(SHEETS).map(|(name, at)| (name, book.cells(&z.text(&at, WIDE)))).collect();
    named(all.iter().map(|(name, cells)| (name.as_str(), cells)))
}

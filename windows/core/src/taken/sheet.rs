//! 엑셀의 표를 글로: 옛 것(xls)을 여기서 읽고, 새 것(xlsx, docs.rs)과 칸 놓기, 날짜, 수 적기를 함께 쓴다.
use super::ole::{latin, le16, le32, utf16};
use chrono::{Duration, NaiveDate};
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// 한 시트에서 뽑는 줄
const ROWS: usize = 5000;
const DAY: f64 = 86400.0;

/// (줄, 칸) → 글
pub(super) type Cells = BTreeMap<(u32, u32), String>;

/// 탭으로 나눈 표. 빈 칸도 자리를 지켜 칸이 밀리지 않는다.
pub(super) fn grid(cells: &Cells) -> String {
    let mut rows: BTreeMap<u32, BTreeMap<u32, String>> = BTreeMap::new();
    for ((r, c), v) in cells {
        let v = crate::util::one_line(v);
        if !v.is_empty() {
            rows.entry(*r).or_default().insert(*c, v);
        }
    }
    let first = rows.values().filter_map(|x| x.keys().next()).min().copied().unwrap_or(0);
    let line = |x: &BTreeMap<u32, String>| {
        let last = *x.keys().next_back().unwrap_or(&first);
        (first..=last).map(|c| x.get(&c).map_or("", String::as_str)).collect::<Vec<_>>().join("\t")
    };
    let mut out: Vec<String> = rows.values().take(ROWS).map(line).collect();
    if rows.len() > ROWS {
        out.push(format!("(모두 {}줄 가운데 앞 {ROWS}줄만 뽑았다. 나머지는 원본에 있다)", rows.len()));
    }
    out.join("\n")
}

/// 엑셀의 날짜 수를 글로. 날짜로 볼 수 없는 수면 None. from1904 는 옛 맥에서 만든 문서.
pub(super) fn day(n: f64, from1904: bool) -> Option<String> {
    if !(0.0..2_958_466.0).contains(&n) {
        return None;
    }
    // 엑셀은 1900년 2월 29일이 있다고 센다
    let first = if from1904 { NaiveDate::from_ymd_opt(1904, 1, 1) } else { NaiveDate::from_ymd_opt(1899, 12, if n >= 60.0 { 30 } else { 31 }) };
    let at = first?.and_hms_opt(0, 0, 0)? + Duration::seconds((n * DAY).round() as i64);
    let how = match () {
        _ if n < 1.0 => "%H:%M",
        _ if n.fract() != 0.0 => "%Y-%m-%d %H:%M",
        _ => "%Y-%m-%d",
    };
    Some(at.format(how).to_string())
}

/// 이 표시 꼴이 날짜나 시각인가. 적어 둔 꼴이 없으면 정해진 번호로 안다.
pub(super) fn is_day(shape: Option<&str>, id: u32) -> bool {
    static QUIET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""[^"]*"|\\.|\[[^\]]*\]"#).unwrap());
    match shape {
        None => matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58),
        Some(s) => !s.contains("General") && QUIET.replace_all(s, "").contains(['y', 'm', 'd', 'h', 's', 'Y', 'M', 'D', 'H', 'S']),
    }
}

pub(super) fn number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", (v * 1e10).round() / 1e10)
    }
}

// ---------------------------------------------------------------- 엑셀 97~2003
/// (자리, 종류, 내용)
type Record<'a> = (usize, u16, &'a [u8]);

fn records(b: &[u8]) -> Vec<Record<'_>> {
    let (mut out, mut at) = (vec![], 0);
    while let (Some(kind), Some(n)) = (le16(b, at), le16(b, at + 2)) {
        let end = (at + 4 + n as usize).min(b.len());
        out.push((at, kind, &b[at + 4..end]));
        at = end;
    }
    out
}

fn is_locked(all: &[Record]) -> bool {
    all.iter().take(20).any(|r| r.1 == 0x2F)
}

pub(super) fn locked(b: &[u8]) -> bool {
    is_locked(&records(b))
}

fn chars(wide: bool, b: &[u8]) -> String {
    if wide {
        utf16(b)
    } else {
        latin(b)
    }
}

fn double(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// 네 바이트로 줄여 적은 수.
fn short(v: u32) -> f64 {
    let n = if v & 2 != 0 { ((v as i32) >> 2) as f64 } else { f64::from_bits(((v & !3) as u64) << 32) };
    if v & 1 != 0 {
        n / 100.0
    } else {
        n
    }
}

/// 시트를 읽기 앞에 알아 둘 것.
#[derive(Default)]
struct Book {
    sheets: HashMap<usize, String>,
    words: Vec<String>,
    shapes: HashMap<u32, String>,
    looks: Vec<u32>,
    from1904: bool,
}

impl Book {
    fn of(all: &[Record]) -> Book {
        let mut book = Book::default();
        for (i, (_, kind, d)) in all.iter().enumerate() {
            match kind {
                0x85 if d.len() > 8 => drop(book.sheets.insert(le32(d, 0).unwrap_or(0) as usize, chars(d[7] & 1 != 0, &d[8..]))),
                0xFC => {
                    let more = all[i + 1..].iter().take_while(|r| r.1 == 0x3C).map(|r| r.2);
                    book.words = words(&std::iter::once(*d).chain(more).collect::<Vec<_>>());
                }
                0x41E if d.len() > 5 => drop(book.shapes.insert(le16(d, 0).unwrap_or(0).into(), chars(d[4] & 1 != 0, &d[5..]))),
                0xE0 => book.looks.extend(le16(d, 2).map(u32::from)),
                0x22 => book.from1904 = d.first() == Some(&1),
                _ => {}
            }
        }
        book
    }

    fn show(&self, look: u16, v: f64) -> String {
        let id = self.looks.get(look as usize).copied().unwrap_or(0);
        let when = || day(v, self.from1904).filter(|_| is_day(self.shapes.get(&id).map(String::as_str), id));
        when().unwrap_or_else(|| number(v))
    }

    /// 기록 하나가 채우는 칸. last 는 답이 글이라 바로 뒤의 기록에 적히는 수식의 칸.
    fn fill(&self, kind: u16, d: &[u8], cells: &mut Cells, last: &mut Option<(u32, u32)>) -> Option<()> {
        let (r, c, look) = (le16(d, 0)?.into(), le16(d, 2)?.into(), le16(d, 4)?);
        let said = match kind {
            0xFD => self.words.get(le32(d, 6)? as usize).cloned().unwrap_or_default(),
            0x203 => self.show(look, double(d, 6)?),
            0x27E => self.show(look, short(le32(d, 6)?)),
            0xBD => {
                for (i, one) in d[4..].chunks_exact(6).enumerate() {
                    cells.insert((r, c + i as u32), self.show(le16(one, 0)?, short(le32(one, 2)?)));
                }
                return None;
            }
            0x06 => {
                *last = Some((r, c));
                match (d.get(12..14)?, d[6]) {
                    ([0xFF, 0xFF], 1) => if d[8] != 0 { "TRUE" } else { "FALSE" }.into(),
                    ([0xFF, 0xFF], _) => return None,
                    _ => self.show(look, double(d, 6)?),
                }
            }
            0x204 => chars(d.get(8)? & 1 != 0, &d[9..]),
            _ => return None,
        };
        cells.insert((r, c), said);
        Some(())
    }
}

pub(super) fn xls(b: &[u8]) -> String {
    let all = records(b);
    if is_locked(&all) {
        return String::new();
    }
    let book = Book::of(&all);
    let mut sheets: Vec<(&str, Cells)> = vec![];
    let mut last = None;
    for (at, kind, d) in all {
        if let Some(name) = book.sheets.get(&at).filter(|_| kind == 0x809) {
            sheets.push((name, Cells::new()));
            last = None;
        }
        let Some((_, cells)) = sheets.last_mut() else { continue };
        match (kind, last) {
            (0x207, Some(cell)) if d.len() > 3 => {
                let wide = d[2] & 1 != 0;
                let n = le16(d, 0).unwrap_or(0) as usize * if wide { 2 } else { 1 };
                cells.insert(cell, chars(wide, &d[3..(3 + n).min(d.len())]));
            }
            _ => drop(book.fill(kind, d, cells, &mut last)),
        }
    }
    named(sheets.iter().map(|(name, cells)| (*name, cells)))
}

/// 시트마다 이름을 달아 잇는다. 빈 시트는 뺀다.
pub(super) fn named<'a>(sheets: impl Iterator<Item = (&'a str, &'a Cells)>) -> String {
    let all = sheets.map(|(name, cells)| (name, grid(cells))).filter(|(_, t)| !t.is_empty());
    all.map(|(name, t)| format!("[시트 {name}]\n{t}")).collect::<Vec<_>>().join("\n\n")
}

/// 낱말 표를 읽는 자리. 덩어리가 끝나면 다음 덩어리로 넘어간다.
struct Walk<'a> {
    parts: &'a [&'a [u8]],
    k: usize,
    i: usize,
}

impl Walk<'_> {
    fn left(&self) -> usize {
        self.parts.get(self.k).map_or(0, |p| p.len().saturating_sub(self.i))
    }

    /// 다음 덩어리의 처음으로. 더 없으면 None.
    fn turn(&mut self) -> Option<()> {
        (self.k, self.i) = (self.k + 1, 0);
        (self.k < self.parts.len()).then_some(())
    }

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let got = self.parts.get(self.k)?.get(self.i..self.i + n)?;
        self.i += n;
        Some(got)
    }

    fn skip(&mut self, mut n: usize) -> Option<()> {
        while n > self.left() {
            n -= self.left();
            self.turn()?;
        }
        self.i += n;
        Some(())
    }

    /// 낱말 하나. 다음 덩어리로 넘어가면 글자 크기 표시가 다시 붙는다.
    fn word(&mut self) -> Option<String> {
        while self.left() == 0 {
            self.turn()?;
        }
        let mut n = le16(self.take(2)?, 0)? as usize;
        let mut flag = self.take(1)?[0];
        let runs = if flag & 8 != 0 { le16(self.take(2)?, 0)? as usize } else { 0 };
        let ext = if flag & 4 != 0 { le32(self.take(4)?, 0)? as usize } else { 0 };
        let mut out = String::new();
        while n > 0 {
            if self.left() == 0 {
                self.turn()?;
                flag = self.take(1)?[0];
            }
            let wide = flag & 1 != 0;
            let size = if wide { 2 } else { 1 };
            let some = n.min(self.left() / size);
            if some == 0 {
                self.i += self.left();
                continue;
            }
            out += &chars(wide, self.take(some * size)?);
            n -= some;
        }
        self.skip(runs * 4 + ext)?;
        Some(out)
    }
}

/// 모든 시트가 함께 쓰는 낱말 표.
fn words(parts: &[&[u8]]) -> Vec<String> {
    let total = parts.first().and_then(|p| le32(p, 4)).unwrap_or(0) as usize;
    let mut walk = Walk { parts, k: 0, i: 8 };
    let mut out = vec![];
    while out.len() < total {
        let Some(w) = walk.word() else { break };
        out.push(w);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_numbers_read_as_excel_shows_them() {
        assert_eq!(day(46081.0, false).as_deref(), Some("2026-02-28"));
        assert_eq!(day(46081.5, false).as_deref(), Some("2026-02-28 12:00"));
        assert_eq!((day(1.0, false).as_deref(), day(0.25, false).as_deref()), (Some("1900-01-01"), Some("06:00")));
        assert_eq!((day(0.0, true).as_deref(), day(-1.0, false)), (Some("00:00"), None));
        assert!(is_day(None, 14) && is_day(Some("yyyy\"년\""), 200) && !is_day(Some("#,##0\"days\""), 201) && !is_day(Some("General"), 0));
        assert_eq!((number(3.0), number(0.1 + 0.2)), ("3".into(), "0.3".into()));
        assert_eq!((short(0x0000_0C82 | 2), short(0x3FF0_0000)), (800.0, 1.0));
    }

    fn record(kind: u16, d: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &(d.len() as u16).to_le_bytes(), d].concat()
    }

    /// 낱말이 두 덩어리에 걸친 옛 엑셀 표 하나.
    #[test]
    fn an_old_sheet_is_read_even_when_a_word_is_split_in_two() {
        let words = [&1u32.to_le_bytes()[..], &1u32.to_le_bytes(), &4u16.to_le_bytes(), &[0], b"ab"].concat();
        let more = [&[1u8][..], &"가나".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat();
        let date = [&[0u8, 0][..], &14u16.to_le_bytes()].concat();
        let front = [record(0x809, &[0; 4]), record(0xE0, &date), record(0xFC, &words), record(0x3C, &more)].concat();
        let sheet = |at: usize| record(0x85, &[&(at as u32).to_le_bytes()[..], &[0, 0, 2, 0], b"S1"].concat());
        let at = front.len() + sheet(0).len();
        let cell = |r: u16, c: u16, rest: &[u8]| [&r.to_le_bytes()[..], &c.to_le_bytes(), &0u16.to_le_bytes(), rest].concat();
        let body = [
            record(0x809, &[0; 4]),
            record(0xFD, &cell(0, 1, &0u32.to_le_bytes())),
            record(0x203, &cell(1, 0, &46081f64.to_le_bytes())),
            record(0x06, &cell(1, 2, &[0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0, 0])),
            record(0x207, &[2, 0, 0, b'o', b'k']),
        ];
        let all = [front, sheet(at), body.concat()].concat();
        assert_eq!(xls(&all), "[시트 S1]\n\tab가나\n2026-02-28\t\tok");
        assert!(!locked(&all) && locked(&record(0x2F, &[0; 6])));
        for cut in 0..all.len() {
            xls(&all[..cut]);
        }
    }
}

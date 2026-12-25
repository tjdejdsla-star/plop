//! 받은 프로그램과 알 수 없는 파일을 실행하지 않고 읽기만 한다: 만든 곳, 판, 쓰는 윈도우 기능, 들어 있는 글.
use super::ole::{latin, le16, le32};
use crate::util::{fmt, now};
use regex::bytes::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const WORDS: usize = 400;
const LINKS: usize = 60;
const TOLD: [&str; 8] = ["FileDescription", "ProductName", "CompanyName", "FileVersion", "ProductVersion", "OriginalFilename", "LegalCopyright", "Comments"];

/// 파일 안에 든, 사람이 읽을 글. 주소가 앞에 온다.
pub(super) fn strings(b: &[u8]) -> Vec<String> {
    static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u)[\x20-\x7e]{8,200}|(?:[\x20-\x7e]\x00){8,200}").unwrap());
    let (mut seen, mut links, mut out) = (HashSet::new(), vec![], vec![]);
    for m in RUN.find_iter(b) {
        let s = latin(&m.as_bytes().iter().copied().filter(|c| *c != 0).collect::<Vec<_>>()).trim().to_string();
        let letters = s.bytes().filter(|c| c.is_ascii_alphabetic() || *c == b' ').count();
        if letters * 10 < s.len() * 6 || !seen.insert(s.clone()) {
            continue;
        }
        if s.contains("://") { &mut links } else { &mut out }.push(s);
        if out.len() >= WORDS {
            break;
        }
    }
    links.truncate(LINKS);
    links.extend(out);
    links
}

/// 윈도우 프로그램의 머리글.
struct Pe<'a> {
    b: &'a [u8],
    /// (메모리에서의 자리, 크기, 파일에서의 자리)
    parts: Vec<(u32, u32, u32)>,
}

impl Pe<'_> {
    /// 메모리에서의 자리 → 파일에서의 자리
    fn at(&self, rva: u32) -> Option<usize> {
        let (from, _, raw) = self.parts.iter().find(|(from, size, _)| (*from..from.saturating_add(*size)).contains(&rva))?;
        Some((rva - from) as usize + *raw as usize)
    }

    fn libraries(&self, rva: u32) -> Vec<String> {
        let Some(mut at) = self.at(rva) else { return vec![] };
        let mut out = vec![];
        while let Some(name) = le32(self.b, at + 12).and_then(|n| self.at(n)).filter(|_| out.len() < 200) {
            let text = self.b.get(name..).unwrap_or(&[]).iter().take(80).take_while(|c| **c != 0).copied().collect::<Vec<_>>();
            out.push(latin(&text));
            at += 20;
        }
        out
    }

    /// 판과 만든 곳은 "이름\0값\0" 으로 적혀 있다.
    fn told(&self, key: &str) -> Option<String> {
        let wide: Vec<u8> = key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        let at = self.b.windows(wide.len()).position(|w| w == wide)? + wide.len();
        let units = self.b[at..].chunks_exact(2).take(200).map(|c| u16::from_le_bytes([c[0], c[1]]));
        let said = String::from_utf16_lossy(&units.skip_while(|u| *u == 0).take_while(|u| *u != 0).collect::<Vec<_>>());
        Some(said.trim().to_string()).filter(|s| !s.is_empty() && !s.contains(|c: char| c.is_control() || c == '\u{fffd}'))
    }
}

/// (무엇인지, 알아낸 것). 머리글이 깨졌으면 None.
pub(super) fn windows(b: &[u8]) -> Option<(String, Vec<String>)> {
    let at = le32(b, 60)? as usize;
    if b.get(at..at + 4)? != b"PE\0\0" {
        return Some(("DOS 프로그램".into(), vec![]));
    }
    let (cpu, count, made) = (le16(b, at + 4)?, le16(b, at + 6)?, le32(b, at + 8)? as f64);
    let (long, flags, opt) = (le16(b, at + 20)? as usize, le16(b, at + 22)?, at + 24);
    let table = opt + if le16(b, opt)? == 0x20B { 112 } else { 96 };
    let part = |i: usize| {
        let s = opt + long + i * 40;
        Some((le32(b, s + 12)?, le32(b, s + 8)?.max(le32(b, s + 16)?), le32(b, s + 20)?))
    };
    let pe = Pe { b, parts: (0..count.min(96) as usize).map_while(part).collect() };
    let mut out = vec![];
    if (6e8..now()).contains(&made) {
        out.push(format!("만든 때(적힌 값): {}", fmt("%Y-%m-%d", made)));
    }
    out.push(format!("전자 서명: {}", if le32(b, table + 36)? == 0 { "없음" } else { "붙어 있음(맞는지는 확인하지 않음)" }));
    out.extend(TOLD.iter().filter_map(|k| Some(format!("{k}: {}", pe.told(k)?))));
    let used = pe.libraries(le32(b, table + 8)?);
    if !used.is_empty() {
        out.push(format!("쓰는 윈도우 기능(DLL): {}", used.join(", ")));
    }
    let what = if flags & 0x2000 != 0 { "라이브러리(DLL)" } else { "프로그램(exe)" };
    let bits = match cpu {
        0x14C => " 32비트",
        0x8664 => " 64비트",
        0xAA64 => " ARM 64비트",
        _ => "",
    };
    let net = if le32(b, table + 14 * 8)? != 0 { ", .NET 으로 만든 것" } else { "" };
    Some((format!("윈도우 {what}{bits}{net}"), out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_without_running_it() {
        let mut b = vec![0u8; 1024];
        let mut put = |at: usize, d: &[u8]| b[at..at + d.len()].copy_from_slice(d);
        put(0, b"MZ");
        put(60, &64u32.to_le_bytes());
        put(64, b"PE\0\0\x64\x86");
        put(72, &1_700_000_000u32.to_le_bytes());
        put(84, &[240, 0, 0x22, 0, 0x0B, 0x02]);
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        put(600, &wide("ProductName\0\0시간표 도우미\0"));
        put(800, b"https://example.com/update hello world setup");
        let (what, told) = windows(&b).unwrap();
        assert_eq!(what, "윈도우 프로그램(exe) 64비트");
        assert!(told.contains(&"ProductName: 시간표 도우미".into()) && told.contains(&"전자 서명: 없음".into()), "{told:?}");
        assert_eq!(strings(&b)[0], "https://example.com/update hello world setup");
        assert!(windows(b"MZ").is_none() && windows(&[&b"MZ"[..], &[0xFF; 200]].concat()).is_none());
        for cut in 0..b.len() {
            windows(&b[..cut]);
        }
    }
}

//! 옛 묶음 문서에서 글만 뽑는다: 한글 5.0, 파워포인트 97~2003, 아웃룩 메일. 옛 엑셀은 sheet.rs 가 맡는다.
use super::ole::{latin, le16, le32, utf16, Ole};
use super::sheet;
use crate::os;
use flate2::read::DeflateDecoder;
use std::io::Read;

const MOST: u64 = 200 * 1024 * 1024;

fn book(o: &Ole) -> Option<Vec<u8>> {
    ["Workbook", "Book"].into_iter().find(|n| o.has(n)).map(|n| o.read(n))
}

pub(super) fn text(o: &Ole) -> String {
    if o.has("FileHeader") {
        hwp(o)
    } else if let Some(b) = book(o) {
        sheet::xls(&b)
    } else if o.has("PowerPoint Document") {
        ppt(&o.read("PowerPoint Document"))
    } else if is_mail(o) {
        msg(o)
    } else {
        String::new()
    }
}

/// 비밀번호가 걸렸나. 새 오피스 문서도 비밀번호를 걸면 이 묶음에 싸인다.
pub(super) fn locked(o: &Ole) -> bool {
    o.has("EncryptedPackage") || o.has("FileHeader") && flags(o) & 2 != 0 || book(o).is_some_and(|b| sheet::locked(&b))
}

// ---------------------------------------------------------------- 한글 5.0
fn flags(o: &Ole) -> u32 {
    le32(&o.read("FileHeader"), 36).unwrap_or(0)
}

fn hwp(o: &Ole) -> String {
    const PACKED: u32 = 1;
    const SECRET: u32 = 2;
    /// 배포용 문서는 본문이 잠겨 있다
    const SEALED: u32 = 4;
    let flags = flags(o);
    if flags & SECRET != 0 {
        return String::new();
    }
    let mut parts: Vec<(u32, &str)> = o.names().filter_map(|n| Some((n.strip_prefix("BodyText/Section")?.parse().ok()?, n))).collect();
    parts.sort();
    let mut out = vec![];
    for (_, name) in parts.into_iter().filter(|_| flags & SEALED == 0) {
        let mut b = o.read(name);
        if flags & PACKED != 0 {
            let mut open = vec![];
            let _ = DeflateDecoder::new(&b[..]).take(MOST).read_to_end(&mut open); // 끝이 깨졌어도 푼 데까지 읽는다
            b = open;
        }
        out.extend(paragraphs(&b));
    }
    if out.is_empty() {
        utf16(&o.read("PrvText")) // 문서에 들어 있는 미리 보기 글(앞부분)
    } else {
        out.join("\n")
    }
}

fn paragraphs(b: &[u8]) -> Vec<String> {
    const TEXT: u32 = 67;
    let (mut out, mut at) = (vec![], 0);
    while let Some(h) = le32(b, at) {
        at += 4;
        let mut n = (h >> 20) as usize;
        if n == 0xFFF {
            let Some(long) = le32(b, at) else { break };
            (n, at) = (long as usize, at + 4);
        }
        let end = at.saturating_add(n).min(b.len());
        if h & 0x3FF == TEXT {
            out.push(paragraph(&b[at..end]));
        }
        at = end;
    }
    out.retain(|p| !p.trim().is_empty());
    out
}

fn paragraph(b: &[u8]) -> String {
    let codes: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let (mut out, mut i) = (Vec::<u16>::with_capacity(codes.len()), 0);
    while let Some(c) = codes.get(i) {
        let (say, wide) = match *c {
            c @ 32.. => (c, 1),
            10 => (b'\n'.into(), 1),
            24 => (b'-'.into(), 1),
            30 | 31 => (b' '.into(), 1),
            0 | 13 | 25..=29 => (0, 1),
            9 => (b'\t'.into(), 8),
            _ => (0, 8), // 표, 그림처럼 여덟 글자 자리를 차지하는 것
        };
        out.extend(Some(say).filter(|c| *c != 0));
        i += wide;
    }
    String::from_utf16_lossy(&out)
}

// ---------------------------------------------------------------- 파워포인트
fn ppt(b: &[u8]) -> String {
    const WIDE: u16 = 0xFA0;
    const NARROW: u16 = 0xFA8;
    // "제목을 입력하세요" 같은 바탕의 글이 든 곳
    let mold = |kind: u16, ver: u16| kind == 0x3F8 || kind == 0xFF0 && ver >> 4 == 1;
    let (mut out, mut at) = (vec![], 0);
    while let (Some(ver), Some(kind), Some(n)) = (le16(b, at), le16(b, at + 2), le32(b, at + 4)) {
        at += 8;
        if ver & 0xF == 0xF && !mold(kind, ver) {
            continue; // 담는 그릇이면 속으로 들어간다
        }
        let end = at.saturating_add(n as usize).min(b.len());
        match kind {
            WIDE => out.push(utf16(&b[at..end])),
            NARROW => out.push(latin(&b[at..end])),
            _ => {}
        }
        at = end;
    }
    let said = out.iter().map(|t| t.replace(['\r', '\x0b'], "\n")).filter(|t| !["", "*"].contains(&t.trim()));
    said.collect::<Vec<_>>().join("\n\n")
}

// ---------------------------------------------------------------- 아웃룩 메일
fn is_mail(o: &Ole) -> bool {
    o.names().any(|n| n.starts_with("__substg1.0_"))
}

/// 메일의 한 칸. 뒤의 001F 는 유니코드, 001E 는 그 PC 의 글자표로 적힌 것.
fn field(o: &Ole, dir: &str, tag: &str) -> String {
    let wide = o.read(&format!("{dir}__substg1.0_{tag}001F"));
    let text = if wide.is_empty() {
        let b = o.read(&format!("{dir}__substg1.0_{tag}001E"));
        String::from_utf8(b).unwrap_or_else(|e| os::cp949(e.as_bytes()).unwrap_or_else(|| latin(e.as_bytes())))
    } else {
        utf16(&wide)
    };
    text.trim_matches('\0').to_string()
}

fn msg(o: &Ole) -> String {
    let head = [("제목", "0037"), ("보낸 사람", "0C1A"), ("받는 사람", "0E04")].map(|(k, tag)| (k, field(o, "", tag)));
    let mut out: Vec<String> = head.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect();
    out.extend([String::new(), field(o, "", "1000")]);
    out.join("\n")
}

/// 메일에 붙은 파일: (이름, 내용)
pub(super) fn attachments(o: &Ole) -> Vec<(String, Vec<u8>)> {
    let mut dirs: Vec<&str> = o.names().filter(|n| n.starts_with("__attach_")).filter_map(|n| n.split_inclusive('/').next()).collect();
    dirs.dedup();
    let one = |dir: &str| {
        let name = ["3707", "3704"].iter().map(|tag| field(o, dir, tag)).find(|n| !n.is_empty())?;
        Some((name, o.read(&format!("{dir}__substg1.0_37010102"))))
    };
    dirs.into_iter().filter_map(one).collect()
}

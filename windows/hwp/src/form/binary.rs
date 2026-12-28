//! HWP 5 문단의 텍스트와 그 길이에 의존하는 위치만 바꾼다. 그림·글꼴·문단 모양은 원본 스트림을 그대로 둔다.
use super::{limited, Changes, Preview, Result, MAX_BODY};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::io::{Cursor, Write};

const BAD: &str = "한글 문서의 본문 구조를 확인할 수 없어요";

pub fn patch(data: Vec<u8>, changes: &mut Changes, preview: Option<&Preview>) -> Result<Vec<u8>> {
    let mut file = cfb::CompoundFile::open(Cursor::new(data))?;
    if let Some(preview) = preview {
        let bytes: Vec<u8> = preview.text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for (name, contents) in [("/PrvText", &bytes), ("/PrvImage", &preview.png)] {
            let mut stream = file.create_stream(name)?;
            stream.write_all(contents)?;
            stream.flush()?;
        }
    } else {
        let header = limited(file.open_stream("/FileHeader")?, 1024)?;
        let flags = number(&header, 36)?;
        if !header.starts_with(b"HWP Document File") || flags & 0x516 != 0 {
            return Err("편집할 수 있는 일반 한글 문서가 필요해요".into());
        }
        let paths: Vec<_> = file.walk_storage("/BodyText")?.filter(|p| p.is_stream() && p.name().starts_with("Section")).map(|p| p.path().to_owned()).collect();
        let mut budget = MAX_BODY;
        for path in paths {
            let stream = file.open_stream(&path)?;
            let raw = if flags & 1 == 1 { limited(DeflateDecoder::new(stream), budget)? } else { limited(stream, budget)? };
            budget -= raw.len() as u64;
            if let Some(after) = section(&raw, changes)? {
                let mut dest = file.create_stream(&path)?;
                if flags & 1 == 1 {
                    let mut deflate = DeflateEncoder::new(dest, Compression::default());
                    deflate.write_all(&after)?;
                    deflate.finish()?.flush()?;
                } else {
                    dest.write_all(&after)?;
                    dest.flush()?;
                }
            }
        }
    }
    file.flush()?;
    Ok(file.into_inner().into_inner())
}

fn number(data: &[u8], i: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(data.get(i..i + 4).ok_or(BAD)?.try_into()?))
}

struct Record {
    head: u32,
    data: Vec<u8>,
}

impl Record {
    fn tag(&self) -> u32 {
        self.head & 1023
    }

    fn write(&self, bytes: &mut Vec<u8>) {
        let n = self.data.len() as u32;
        bytes.extend(((self.head & 0xfffff) | (n.min(4095) << 20)).to_le_bytes());
        if n >= 4095 {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend(&self.data);
    }
}

fn section(raw: &[u8], changes: &mut Changes) -> Result<Option<Vec<u8>>> {
    let mut records = vec![];
    let mut pos = 0;
    while pos < raw.len() {
        let head = number(raw, pos)?;
        pos += 4;
        let mut len = (head >> 20) as usize;
        if len == 4095 {
            len = number(raw, pos)? as usize;
            pos += 4;
        }
        let data = raw.get(pos..pos + len).ok_or(BAD)?.to_vec();
        records.push(Record { head, data });
        pos += len;
    }
    let mut bytes = Vec::with_capacity(raw.len());
    let mut changed = false;
    let mut rest = records.as_mut_slice();
    while !rest.is_empty() {
        let n = 1 + rest[1..].iter().take_while(|r| (67..=70).contains(&r.tag())).count();
        let (part, tail) = rest.split_at_mut(n);
        let revised = part[0].tag() == 66 && paragraph(part, changes)?;
        changed |= revised;
        for rec in part {
            // 바뀐 문단의 줄 배치는 한글이 다시 계산한다.
            if !revised || rec.tag() != 69 {
                rec.write(&mut bytes);
            }
        }
        rest = tail;
    }
    Ok(changed.then_some(bytes))
}

// 한글의 위치는 제어 문자를 포함한 UTF-16 단위다.
struct Span {
    start: usize,
    end: usize,
    add: Vec<u16>,
}

fn spans(units: &[u16], changes: &mut Changes) -> Result<Vec<Span>> {
    let mut out = vec![];
    let mut pos = 0;
    while pos < units.len() {
        let start = pos;
        while pos < units.len() && units[pos] >= 32 {
            pos += 1;
        }
        if pos > start {
            let text = String::from_utf16_lossy(&units[start..pos]);
            for e in changes.find(&text)? {
                out.push(Span {
                    start: start + text[..e.from].encode_utf16().count(),
                    end: start + text[..e.to].encode_utf16().count(),
                    add: e.new.encode_utf16().collect(),
                });
            }
        }
        if let Some(ch) = units.get(pos) {
            pos += if matches!(*ch, 0 | 10 | 13 | 24..=31) { 1 } else { 8 };
        }
    }
    Ok(out)
}

fn mapped(pos: u32, edits: &[Span]) -> u32 {
    let mut shift = 0i64;
    for e in edits {
        let p = pos as usize;
        if p <= e.start {
            break;
        }
        if p < e.end {
            return (shift + (e.start + (p - e.start).min(e.add.len())) as i64) as u32;
        }
        shift += e.add.len() as i64 - (e.end - e.start) as i64;
    }
    (pos as i64 + shift) as u32
}

fn positions(record: &mut Record, edits: &[Span]) -> Result<()> {
    let width = if record.tag() == 68 { 8 } else { 12 };
    if !record.data.len().is_multiple_of(width) {
        return Err(BAD.into());
    }
    let mut out = vec![];
    let mut last = None;
    for piece in record.data.chunks_exact_mut(width) {
        let start = mapped(number(piece, 0)?, edits);
        piece[..4].copy_from_slice(&start.to_le_bytes());
        if width == 12 {
            let end = mapped(number(piece, 4)?, edits);
            piece[4..8].copy_from_slice(&end.to_le_bytes());
        } else if last == Some(start) {
            out.truncate(out.len() - width);
        }
        last = Some(start);
        out.extend_from_slice(piece);
    }
    record.data = out;
    Ok(())
}

fn paragraph(part: &mut [Record], changes: &mut Changes) -> Result<bool> {
    let (header, children) = part.split_first_mut().ok_or(BAD)?;
    let Some(body) = children.iter_mut().find(|r| r.tag() == 67) else { return Ok(false) };
    if !body.data.len().is_multiple_of(2) || header.data.len() < 18 {
        return Err(BAD.into());
    }
    let mut units: Vec<_> = body.data.as_chunks::<2>().0.iter().copied().map(u16::from_le_bytes).collect();
    let edits = spans(&units, changes)?;
    if edits.is_empty() {
        return Ok(false);
    }
    for e in edits.iter().rev() {
        units.splice(e.start..e.end, e.add.iter().copied());
    }
    let count = (number(&header.data, 0)? & 0x80000000) | units.len() as u32;
    header.data[..4].copy_from_slice(&count.to_le_bytes());
    header.data[16..18].fill(0);
    body.data = units.into_iter().flat_map(u16::to_le_bytes).collect();
    for rec in children.iter_mut().filter(|r| matches!(r.tag(), 68 | 70)) {
        positions(rec, &edits)?;
        if rec.tag() == 68 {
            header.data[12..14].copy_from_slice(&((rec.data.len() / 8) as u16).to_le_bytes());
        }
    }
    Ok(true)
}

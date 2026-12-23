//! 오가는 틀(link/docs/PROTOCOL.md). 중계와 주고받는 바깥 틀과, 잠긴 길 안에서 오가는 안쪽 틀.
use serde_json::{Map, Value};

// ---------------------------------------------------------------- 중계와 주고받는 바깥 틀
pub const OPEN: u8 = 1;
pub const DATA: u8 = 2;
pub const CLOSE: u8 = 3;

/// 종류 1바이트, 연결 번호 4바이트(큰 자리 먼저), 내용.
pub fn outer(kind: u8, cid: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + body.len());
    out.push(kind);
    out.extend(cid.to_be_bytes());
    out.extend(body);
    out
}

pub fn read_outer(raw: &[u8]) -> Option<(u8, u32, &[u8])> {
    let (kind, rest) = raw.split_first()?;
    let (cid, body) = rest.split_first_chunk::<4>()?;
    Some((*kind, u32::from_be_bytes(*cid), body))
}

// ---------------------------------------------------------------- 잠긴 길 안의 틀
const JSON: u8 = 1;
const PIECE: u8 = 2;

/// 큰 답은 이만큼씩 나눠 보낸다. 중계가 한 번에 받는 크기(70000)보다 작다.
pub const CHUNK: usize = 60_000;

/// 폰이 한 말.
#[derive(Debug, PartialEq)]
pub enum Said {
    Json(Map<String, Value>),
    /// 요청 번호와 몸의 한 조각
    Piece(u32, Vec<u8>),
    /// 모르는 꼴. 새 앱이 더 보낼 수 있어 넘어간다
    Other,
}

pub fn json(v: &Value) -> Vec<u8> {
    let mut out = vec![JSON];
    out.extend(v.to_string().as_bytes());
    out
}

pub fn piece(id: u32, body: &[u8]) -> Vec<u8> {
    outer(PIECE, id, body)
}

/// JSON 이라고 해 놓고 아니면 None. 그 연결은 끊는다.
pub fn read(plain: &[u8]) -> Option<Said> {
    match plain.first() {
        Some(&PIECE) => Some(read_outer(plain).map_or(Said::Other, |(_, id, b)| Said::Piece(id, b.to_vec()))),
        Some(&JSON) => serde_json::from_slice(&plain[1..]).ok().map(Said::Json),
        _ => Some(Said::Other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn outer_frames_carry_the_number_big_end_first() {
        let raw = outer(DATA, 0x0102_0304, b"hi");
        assert_eq!(raw, [2, 1, 2, 3, 4, b'h', b'i']);
        assert_eq!(read_outer(&raw), Some((DATA, 0x0102_0304, &b"hi"[..])));
        assert_eq!(read_outer(&[2, 0, 0]), None);
    }

    #[test]
    fn inner_frames_are_told_apart_by_the_first_byte() {
        let m = json!({"t": "ping"});
        assert_eq!(read(&super::json(&m)), Some(Said::Json(m.as_object().unwrap().clone())));
        assert_eq!(read(&piece(7, b"abc")), Some(Said::Piece(7, b"abc".to_vec())));
        assert_eq!(read(b"\x01not json"), None);
        assert_eq!(read(&[9, 1]), Some(Said::Other));
        assert_eq!(read(&[]), Some(Said::Other));
    }
}

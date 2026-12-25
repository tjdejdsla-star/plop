//! 옛 묶음 문서(OLE)를 읽는다(server/olebox.py): 한글 hwp, 옛 엑셀과 파워포인트, 아웃룩 메일이 모두 이 틀에 담겨 있다.
//! 깨진 파일이 와도 멈추지 않게, 이어진 조각을 따라가는 길이는 파일 크기를 넘지 못한다.
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

pub(super) const MAGIC: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";
const MOST: u64 = 200 * 1024 * 1024;
/// 이 값부터는 다음 조각이 없다는 표시
const END: u32 = 0xFFFF_FFFA;
const SMALL: usize = 64;

pub(super) fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

pub(super) fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn all32(b: &[u8]) -> impl Iterator<Item = u32> + '_ {
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

pub(super) fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units)
}

/// 한 바이트가 한 글자인 글.
pub(super) fn latin(b: &[u8]) -> String {
    b.iter().map(|c| *c as char).collect()
}

/// 디렉터리의 한 칸.
struct Entry {
    name: String,
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: usize,
}

pub(super) struct Ole {
    raw: Vec<u8>,
    sector: usize,
    next: Vec<u32>,
    next_small: Vec<u32>,
    /// 작은 것들을 모아 둔 곳
    pool: Vec<u8>,
    /// 이보다 작으면 pool 에 있다
    cut: usize,
    files: BTreeMap<String, (u32, usize)>,
}

impl Ole {
    pub fn open(path: &Path) -> Option<Ole> {
        let mut raw = vec![];
        std::fs::File::open(path).ok()?.take(MOST).read_to_end(&mut raw).ok()?;
        let sector = 1usize.checked_shl(le16(&raw, 30)? as u32)?;
        if !raw.starts_with(MAGIC) || ![512, 4096].contains(&sector) || le16(&raw, 32)? != 6 {
            return None;
        }
        let head = |at| le32(&raw, at);
        let (first, cut, small) = (head(48)?, head(56)? as usize, head(60)?);
        let mut ole = Ole { sector, next: vec![], next_small: vec![], pool: vec![], cut, files: BTreeMap::new(), raw: vec![] };
        let (mut table, mut more): (Vec<u32>, u32) = (all32(raw.get(76..512)?).collect(), head(68)?);
        ole.raw = raw;
        let most = ole.raw.len() / sector + 1;
        while more < END && table.len() <= most {
            let part: Vec<u32> = all32(&ole.at(more)).collect();
            let (last, some) = part.split_last()?;
            table.extend(some);
            more = *last;
        }
        ole.next = table.into_iter().filter(|s| *s < END).take(most).flat_map(|s| all32(&ole.at(s)).collect::<Vec<_>>()).collect();
        ole.next_small = all32(&ole.chain(small)).collect();
        let entries = entries(&ole.chain(first), sector);
        let root = entries.first()?;
        ole.pool = ole.chain(root.start);
        ole.pool.truncate(root.size);
        ole.files = walk(&entries);
        Some(ole)
    }

    fn at(&self, sector: u32) -> Vec<u8> {
        let from = (sector as usize + 1).saturating_mul(self.sector).min(self.raw.len());
        let mut part = self.raw[from..(from + self.sector).min(self.raw.len())].to_vec();
        part.resize(self.sector, 0);
        part
    }

    fn chain(&self, mut s: u32) -> Vec<u8> {
        let mut out = vec![];
        for _ in 0..=self.raw.len() / self.sector {
            if s >= END {
                break;
            }
            out.extend(self.at(s));
            s = self.next.get(s as usize).copied().unwrap_or(END);
        }
        out
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    /// 그 이름의 내용. 없으면 빈 것.
    pub fn read(&self, name: &str) -> Vec<u8> {
        let Some((mut s, size)) = self.files.get(name).copied() else { return vec![] };
        let mut out = vec![];
        if size >= self.cut {
            out = self.chain(s);
        } else {
            for _ in 0..=self.next_small.len() {
                let from = s as usize * SMALL;
                let Some(part) = self.pool.get(from..(from + SMALL).min(self.pool.len())).filter(|_| s < END) else { break };
                out.extend(part);
                s = self.next_small.get(s as usize).copied().unwrap_or(END);
            }
        }
        out.truncate(size);
        out
    }
}

fn entries(raw: &[u8], sector: usize) -> Vec<Entry> {
    let one = |b: &[u8]| {
        let long = (le16(b, 64)? as usize).clamp(2, 64) - 2;
        let high = if sector == 512 { 0 } else { le32(b, 124)? as usize };
        let size = high.checked_shl(32).unwrap_or(0) | le32(b, 120)? as usize;
        Some(Entry { name: utf16(&b[..long]), kind: b[66], left: le32(b, 68)?, right: le32(b, 72)?, child: le32(b, 76)?, start: le32(b, 116)?, size })
    };
    raw.chunks_exact(128).filter_map(one).collect()
}

/// 폴더를 따라가며 "폴더/이름" 으로 모은다.
fn walk(all: &[Entry]) -> BTreeMap<String, (u32, usize)> {
    let mut files = BTreeMap::new();
    let mut seen = vec![false; all.len()];
    let mut todo = vec![(all.first().map_or(END, |r| r.child), String::new())];
    while let Some((i, dir)) = todo.pop() {
        let Some(e) = all.get(i as usize).filter(|_| !std::mem::replace(&mut seen[i as usize], true)) else { continue };
        todo.extend([(e.left, dir.clone()), (e.right, dir.clone())]);
        match e.kind {
            1 => todo.push((e.child, format!("{dir}{}/", e.name))),
            2 => drop(files.insert(format!("{dir}{}", e.name), (e.start, e.size))),
            _ => {}
        }
    }
    files
}

//! 나온 글을 파일에 남긴다. 창을 닫았다 다시 열어도 이어서 보이고, 길어지면 앞을 버린다.
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// 이보다 길어지면 앞을 버리고
const MOST: u64 = 2 << 20;
/// 이만큼만 남긴다.
const KEEP: u64 = 1 << 20;
/// 한 번에 내주는 글의 최대.
const PIECE: u64 = 256 << 10;

/// 자리는 처음부터 센 바이트라, 앞을 버려도 보던 자리가 바뀌지 않는다.
pub struct Tape {
    file: File,
    /// 남아 있는 첫 자리
    pub base: u64,
    /// 다음 글이 적힐 자리
    pub end: u64,
}

impl Tape {
    pub fn open(path: &Path, base: u64) -> io::Result<Tape> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let end = base + file.metadata()?.len();
        Ok(Tape { file, base, end })
    }

    pub fn add(&mut self, b: &[u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(b)?;
        self.end += b.len() as u64;
        if self.end - self.base > MOST {
            self.trim()?;
        }
        Ok(())
    }

    /// 앞을 버린다. 글자나 색 표시의 가운데서 끊기지 않게 줄의 처음에 맞춘다.
    fn trim(&mut self) -> io::Result<()> {
        let mut keep = vec![];
        self.file.seek(SeekFrom::End(-(KEEP as i64)))?;
        self.file.read_to_end(&mut keep)?;
        let from = keep.iter().take(8192).position(|c| *c == b'\n').map_or(0, |i| i + 1);
        self.file.set_len(0)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&keep[from..])?;
        self.base = self.end - (keep.len() - from) as u64;
        Ok(())
    }

    /// since 부터의 글과 그다음 자리. 아직 반만 온 글자는 다음에 준다.
    pub fn read(&mut self, since: u64) -> (String, u64) {
        let since = since.max(self.base);
        if since >= self.end {
            return (String::new(), self.end);
        }
        let mut b = vec![];
        let got = self.file.seek(SeekFrom::Start(since - self.base)).and_then(|_| (&mut self.file).take(PIECE).read_to_end(&mut b));
        if got.is_err() {
            return (String::new(), self.end);
        }
        let n = whole(&b);
        (String::from_utf8_lossy(&b[..n]).into_owned(), since + n as u64)
    }
}

/// 끝에 반쯤 온 글자(UTF-8)가 있으면 그 앞까지의 길이.
fn whole(b: &[u8]) -> usize {
    for back in 1..=b.len().min(3) {
        let need = match b[b.len() - back] {
            0x80..=0xBF => continue,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xFF => 4,
            _ => 1,
        };
        return if need > back { b.len() - back } else { b.len() };
    }
    b.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room(std::path::PathBuf);
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn room() -> (Room, Tape) {
        let p = std::env::temp_dir().join(format!("plop-tape-{}", crate::util::token(8)));
        let t = Tape::open(&p, 0).unwrap();
        (Room(p), t)
    }

    #[test]
    fn half_a_letter_waits_for_its_other_half() {
        let (_room, mut t) = room();
        let word = "가나".as_bytes();
        t.add(&word[..4]).unwrap();
        assert_eq!(t.read(0), ("가".into(), 3));
        assert_eq!(t.read(3), (String::new(), 3));
        t.add(&word[4..]).unwrap();
        assert_eq!(t.read(3), ("나".into(), 6));
        assert_eq!(t.read(99), (String::new(), 6));
    }

    #[test]
    fn a_long_record_drops_its_beginning_but_keeps_its_place() {
        let (room, mut t) = room();
        let line = format!("{}\n", "ㄱ".repeat(99));
        let many = MOST as usize / line.len() + 2;
        for _ in 0..many {
            t.add(line.as_bytes()).unwrap();
        }
        assert_eq!(t.end, (many * line.len()) as u64);
        assert!(t.base > 0 && t.end - t.base <= KEEP + line.len() as u64);
        let (text, next) = t.read(0);
        assert!(text.starts_with('ㄱ') && next > t.base);
        // 다시 열어도 같은 자리에서 잇는다
        let again = Tape::open(&room.0, t.base).unwrap();
        assert_eq!((again.base, again.end), (t.base, t.end));
    }
}

//! 원본 문서 위에 요청한 글만 한 번씩 바꾼다. 통째로 읽었다 다시 쓰면 그림과 글꼴, 번호를 잃을 수 있다.
mod binary;
mod xml;

use crate::cover;
use rhwp::document_core::DocumentCore;
use std::io::{Read, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Patch = fn(Vec<u8>, &mut Changes, Option<&Preview>) -> Result<Vec<u8>>;
const MAX: u64 = 40 * 1024 * 1024;
const MAX_BODY: u64 = 96 * 1024 * 1024;
const LIMIT: u64 = 1024 * 1024;

#[derive(Default)]
struct Changes {
    body: String,
    pairs: Vec<[String; 2]>,
    hits: Vec<usize>,
}

struct Edit<'a> {
    from: usize,
    to: usize,
    new: &'a str,
}

impl Changes {
    fn read(input: impl Read) -> Result<Self> {
        let pairs: Vec<[String; 2]> = serde_json::from_slice(&limited(input, LIMIT)?)?;
        if pairs.is_empty() || pairs.len() > 256 || pairs.iter().any(|[a, b]| a.trim().is_empty() || a == b || a.chars().chain(b.chars()).any(char::is_control))
        {
            return Err("같은 줄에서 바꿀 원문과 새 문구를 한 쌍씩 적어 주세요".into());
        }
        Ok(Self { hits: vec![0; pairs.len()], pairs, ..Self::default() })
    }

    // 바꾼 글을 다시 바꾸지 않도록 모든 위치는 원문에서 찾는다.
    fn find(&mut self, text: &str) -> Result<Vec<Edit<'_>>> {
        let mut edits = vec![];
        for (i, [old, new]) in self.pairs.iter().enumerate() {
            if let Some(from) = text.find(old) {
                self.hits[i] += 1;
                if self.hits[i] > 1 || text[from + old.chars().next().ok_or("빈 문구")?.len_utf8()..].contains(old) {
                    return Err(format!("{}번째 문구가 여러 곳에 있어요. 앞뒤 말을 더 넣어 주세요", i + 1).into());
                }
                edits.push(Edit { from, to: from + old.len(), new });
            }
        }
        edits.sort_by_key(|e| e.from);
        if edits.windows(2).any(|w| w[0].to > w[1].from) {
            return Err("바꿀 문구가 겹쳐요. 한 쌍으로 합쳐 주세요".into());
        }
        // 눈에 보이는 줄 경계와 원래 문단 경계는 다르다. 실제로 바꿀 수 있는 문구를 보여 주고, 편집 뒤에도 같은 기준으로 대조한다.
        let mut revised = text.to_owned();
        for e in edits.iter().rev() {
            revised.replace_range(e.from..e.to, e.new);
        }
        if !revised.is_empty() {
            self.body.push_str(&revised);
            self.body.push_str("\r\n");
        }
        if self.body.len() > MAX_BODY as usize {
            return Err("본문이 너무 길어요".into());
        }
        Ok(edits)
    }
}

pub(super) fn limited(input: impl Read, max: u64) -> Result<Vec<u8>> {
    let mut data = vec![];
    input.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err("문서 크기가 처리 범위를 넘어요".into());
    }
    Ok(data)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    limited(std::fs::File::open(path)?, MAX)
}

fn open(data: &[u8]) -> Result<DocumentCore> {
    let doc = DocumentCore::from_bytes(data).map_err(|_| "한글 문서를 열지 못했어요")?;
    if doc.page_count() == 0 {
        return Err("본문을 확인할 수 없어요".into());
    }
    Ok(doc)
}

fn body(data: Vec<u8>) -> Result<String> {
    let mut scan = Changes::default();
    let (_, patch) = format_of(&data)?;
    patch(data, &mut scan, None)?;
    Ok(scan.body)
}

pub fn show(path: &str) -> Result<()> {
    print!("{}", body(read(Path::new(path))?)?);
    Ok(())
}

struct Preview {
    png: Vec<u8>,
    text: String,
}

fn format_of(data: &[u8]) -> Result<(&'static str, Patch)> {
    if data.starts_with(b"PK\x03\x04") {
        Ok(("hwpx", xml::patch))
    } else if data.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        Ok(("hwp", binary::patch))
    } else {
        Err("한글 파일의 형식을 읽지 못했어요".into())
    }
}

pub fn fill(src: &str, dst: &str, input: impl Read) -> Result<u32> {
    let dst = Path::new(dst);
    if dst.try_exists()? {
        return Err("이미 있는 파일이에요. 다른 이름으로 저장해 주세요".into());
    }
    let data = read(Path::new(src))?;
    let (format, patch) = format_of(&data)?;
    if !dst.extension().is_some_and(|x| x.eq_ignore_ascii_case(format)) {
        return Err(format!("원본과 같은 .{format} 확장자로 저장해 주세요").into());
    }
    let mut changes = Changes::read(input)?;
    let before = open(&data)?.page_count();
    let next = patch(data, &mut changes, None)?;
    if let Some(i) = changes.hits.iter().position(|n| *n == 0) {
        return Err(format!("{}번째 문구가 없어요. 원문을 확인해 주세요", i + 1).into());
    }
    let doc = open(&next)?;
    let pages = doc.page_count();
    let preview = Preview { png: cover::first(&doc)?, text: std::mem::take(&mut changes.body) };
    let bytes = patch(next, &mut changes, Some(&preview))?;
    if bytes.len() as u64 > MAX || open(&bytes)?.page_count() != pages || body(bytes.clone())? != preview.text {
        return Err("저장할 문서를 다시 열어 확인하지 못했어요".into());
    }
    create(dst, &bytes)?;
    println!("changed {} pages_before {before}", changes.hits.len());
    Ok(pages)
}

fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}

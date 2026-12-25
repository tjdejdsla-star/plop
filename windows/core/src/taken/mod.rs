//! 어떤 파일이든 받아, AI 가 바로 읽을 수 있는 것을 옆에 만들어 둔다(server/anyfile.py). 받은 파일은 절대 실행하지 않는다.
//!
//!   up       큰 파일을 나눠 받는다(POST /upload)
//!   look     모르는 파일을 살핀다: 무엇이고, 무엇이 들었나
//!   docs     문서에서 글만(xlsx·sheet: 엑셀, ole·old: 옛 한글·엑셀·파워포인트·아웃룩 메일)
//!   pack     묶음(zip, 7z, rar, tar, iso …)을 옆 폴더에 푼다
//!   mail     메일과 붙은 파일
//!   program  프로그램이 무엇인지, 안에 무슨 글이 들었는지
//!   base     데이터베이스(sqlite)의 표와 앞줄
//!   film     영상의 장면과 기록
mod base;
pub mod docs;
mod film;
mod look;
mod mail;
mod old;
mod ole;
mod pack;
mod program;
mod sheet;
#[cfg(test)]
mod tests;
pub mod up;
mod xlsx;
use crate::os::{self, media};
use crate::util::{head, one_line, tail, write_file};
use regex::Regex;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub use film::record;
pub use look::settle;
pub use up::PIECE;

/// 화면이 그대로는 못 보여 주는 사진
const PICS: [&str; 21] =
    ["heic", "heif", "avif", "tif", "tiff", "bmp", "psd", "ico", "icns", "jp2", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "tga", "exr", "jxl"];
/// 바꾼 사진의 긴 변
const SIDE: u32 = 2600;

/// 남이 지은 이름을 한 줄 글로(AI 에게 주는 덩어리의 꼴이 깨지지 않게). 길면 뒤를 남긴다: 확장자가 거기 있다.
fn flat(name: &str, most: usize) -> String {
    let safe = |c: char| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c };
    tail(&one_line(&name.chars().map(safe).collect::<String>()), most)
}

/// 받은 이름. 경로는 뗀다.
pub fn clean(name: &str, most: usize) -> String {
    let name = flat(name, usize::MAX);
    tail(name.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").trim(), most)
}

/// 저장할 확장자. 이름에 없으면 종류에서 짐작하고, 그래도 모르면 빈 글.
pub fn ext_of(name: &str, kind: &str) -> String {
    static EXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"((?:tar\.)?[a-z0-9]{1,10})$").unwrap());
    let name = clean(name, 120).to_lowercase();
    let dotted = EXT.find(&name).filter(|m| name[..m.start()].ends_with('.'));
    let guess = || match kind {
        "application/zip" | "application/x-zip-compressed" => "zip",
        "application/json" => "json",
        "text/html" => "html",
        "image/svg+xml" => "svg",
        _ => kind.strip_prefix("image/").filter(|k| PICS.contains(k)).unwrap_or(""),
    };
    dotted.map_or_else(|| guess().to_string(), |m| m.as_str().to_string())
}

pub fn size(n: u64) -> String {
    match n {
        0x4000_0000.. => format!("{:.1}GB", n as f64 / 1024f64.powi(3)),
        0x10_0000.. => format!("{:.1}MB", n as f64 / 1024f64.powi(2)),
        _ => format!("{}KB", (n / 1024).max(1)),
    }
}

/// 파일의 앞부분.
fn front(path: &Path, most: usize) -> Option<Vec<u8>> {
    let mut raw = vec![];
    File::open(path).ok()?.take(most as u64).read_to_end(&mut raw).ok()?;
    Some(raw)
}

/// 뽑은 글을 원본 옆에 `<이름>.txt` 로 둔다.
fn side(path: &Path, text: &str) -> Option<PathBuf> {
    let to = PathBuf::from(format!("{}.txt", path.display()));
    write_file(&to, text.as_bytes()).ok().map(|()| to)
}

/// UTF-8 글인가. 앞부분만 읽은 것이면 끝 글자가 잘렸을 수 있다.
fn is_utf8(raw: &[u8]) -> bool {
    match std::str::from_utf8(raw) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && raw.len() > e.valid_up_to() && e.valid_up_to() > 0,
    }
}

/// 글이면 글로, 아니면 None. cut: 파일 앞부분만 읽은 것.
fn decode(raw: &[u8], cut: bool) -> Option<String> {
    let units = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&raw[2..].chunks_exact(2).map(|b| of([b[0], b[1]])).collect::<Vec<_>>());
    match raw {
        [0xFF, 0xFE, ..] => return Some(units(u16::from_le_bytes)),
        [0xFE, 0xFF, ..] => return Some(units(u16::from_be_bytes)),
        _ if raw.contains(&0) => return None,
        _ => {}
    }
    let utf8 = |b: &[u8]| std::str::from_utf8(b).ok().map(|s| s.trim_start_matches('\u{feff}').to_string());
    let tails = || (0..if cut { 4 } else { 1 }).map(|n| &raw[..raw.len().saturating_sub(n)]);
    let text = tails().find_map(utf8).or_else(|| tails().find_map(os::cp949))?;
    let first = head(&text, 4000);
    let odd = first.chars().filter(|c| *c < ' ' && !"\t\n\r\u{c}\u{1b}".contains(*c)).count();
    (odd * 50 <= first.chars().count()).then_some(text)
}

/// 볼 수 있는 JPEG 사본을 만든다. 운영체제의 도구가 못 하면 plop 이 아는 형식(bmp, ico 속 png 등)만.
fn picture(path: &Path, to: &Path) -> bool {
    let here = || {
        let from = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
        let small = if from.width().max(from.height()) > SIDE { from.thumbnail(SIDE, SIDE) } else { from };
        small.to_rgb8().save_with_format(to, image::ImageFormat::Jpeg).ok()
    };
    media::jpeg(path, to, SIDE) || here().is_some()
}

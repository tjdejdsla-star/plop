//! 확장의 파일. Chrome 은 이 폴더에서 바로 읽으므로, 누가 바꾸었으면 되돌려 놓고 그 줄은 쓰지 않는다.
use crate::conf;
use crate::util::write_file;
use std::path::PathBuf;

const FILES: [(&str, &str); 5] = [
    ("manifest.json", include_str!("extension/manifest.json")),
    ("worker.js", include_str!("extension/worker.js")),
    ("page.js", include_str!("extension/page.js")),
    ("popup.html", include_str!("extension/popup.html")),
    ("popup.js", include_str!("extension/popup.js")),
];

/// 처음 깔릴 때 확장이 읽어 저절로 잇는 연결 글. 이어지면 지운다
const CODE: &str = "code.txt";

pub fn place() -> PathBuf {
    conf::data().join("chrome-plop")
}

/// 이 판의 번호(manifest.json).
pub fn version() -> &'static str {
    FILES[0].1.split_once("\"version\": \"").and_then(|(_, r)| r.split_once('"')).map_or("", |(v, _)| v)
}

/// 편 뒤로 손대지 않았나. 모르는 파일이 하나라도 더 있어도 아니다.
pub fn whole() -> bool {
    let names = std::fs::read_dir(place()).map(|d| d.flatten().filter(|f| f.file_name() != CODE).count()).unwrap_or(0);
    names == FILES.len() && FILES.iter().all(|(n, text)| std::fs::read(place().join(n)).is_ok_and(|b| b == text.as_bytes()))
}

pub fn lay() -> std::io::Result<()> {
    if whole() {
        return Ok(());
    }
    for (name, text) in FILES {
        write_file(&place().join(name), text.as_bytes())?;
    }
    Ok(())
}

pub fn leave(code: &str) -> std::io::Result<()> {
    write_file(&place().join(CODE), code.as_bytes())
}

pub fn forget_code() {
    let _ = std::fs::remove_file(place().join(CODE));
}

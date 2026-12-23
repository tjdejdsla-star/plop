//! 기록 한 파일(plop.log). 커지면 앞의 것을 plop.old.log 로 밀어 둔다.
use parking_lot::Mutex;
use std::io::Write;
use std::path::PathBuf;

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
const MOST: u64 = 2_000_000;

pub fn open(path: PathBuf) {
    *FILE.lock() = Some(path);
}

pub fn line(text: &str) {
    let guard = FILE.lock();
    let stamp = crate::util::fmt("%m-%d %H:%M:%S", crate::util::now());
    if std::env::var_os("PLOP_LOG").is_some() || guard.is_none() {
        eprintln!("[plop] {stamp} {text}");
    }
    let Some(path) = guard.as_ref() else { return };
    if std::fs::metadata(path).map(|m| m.len() > MOST).unwrap_or(false) {
        let _ = std::fs::rename(path, path.with_extension("old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{stamp} {text}");
    }
}

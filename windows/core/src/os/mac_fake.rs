//! 시험과 보기 plop 이 진짜 열쇠고리, 휴지통, 화면, 전원, 권한 창을 건드리지 않게 대신하는 것. 모두 그 자료 폴더 안에서 끝난다.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub mod secret {
    use super::*;

    fn dir() -> PathBuf {
        crate::conf::data().join("secrets")
    }

    fn file(name: &str) -> PathBuf {
        dir().join(crate::util::sha256_hex(name.as_bytes()))
    }

    pub fn set(name: &str, value: &[u8]) -> Result<(), String> {
        crate::util::write_file(&file(name), value).map_err(|e| e.to_string())
    }

    pub fn get(name: &str) -> Option<Vec<u8>> {
        std::fs::read(file(name)).ok()
    }

    pub fn del(name: &str) -> bool {
        std::fs::remove_file(file(name)).is_ok()
    }

    pub fn clear() {
        let _ = std::fs::remove_dir_all(dir());
    }
}

pub fn trash(path: &Path) -> Result<(), String> {
    let to = crate::conf::data().join("trash").join(format!("{}-{}", crate::util::token(6), path.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::create_dir_all(to.parent().unwrap()).and_then(|_| std::fs::rename(path, to)).map_err(|e| e.to_string())
}

pub fn open(_target: &str) -> Result<(), String> {
    Ok(())
}

pub fn reveal(path: &Path) -> Result<(), String> {
    path.exists().then_some(()).ok_or_else(|| "그 파일이 없어요".into())
}

static AWAKE: AtomicBool = AtomicBool::new(false);

pub fn keep_awake(on: bool) {
    AWAKE.store(on, Relaxed);
}

/// 처음에는 폴더만 아직 묻지 않았고 나머지는 꺼져 있다. 켜기를 누르면 사람이 켠 것으로 친다.
pub mod allow {
    use super::*;

    pub const GUARDED: [&str; 3] = ["Desktop", "Documents", "Downloads"];
    static FOLDERS: AtomicBool = AtomicBool::new(false);
    static CONTROL: AtomicBool = AtomicBool::new(false);
    static SCREEN: AtomicBool = AtomicBool::new(false);
    static APPS: AtomicBool = AtomicBool::new(false);

    pub fn disk() -> Option<bool> {
        Some(false)
    }

    pub fn folder(_name: &str) -> Option<bool> {
        FOLDERS.load(Relaxed).then_some(true)
    }

    pub fn ask_folders() -> [Option<bool>; GUARDED.len()] {
        FOLDERS.store(true, Relaxed);
        [Some(true); GUARDED.len()]
    }

    pub fn control() -> bool {
        CONTROL.load(Relaxed)
    }

    pub fn ask_control() {
        CONTROL.store(true, Relaxed);
    }

    pub fn screen() -> bool {
        SCREEN.load(Relaxed)
    }

    pub fn ask_screen() {
        SCREEN.store(true, Relaxed);
    }

    pub fn automate(_bundle: &str, ask: bool) -> Option<bool> {
        APPS.fetch_or(ask, Relaxed);
        APPS.load(Relaxed).then_some(true)
    }

    pub fn asked(request: fn()) -> bool {
        request();
        true
    }

    pub fn asking() -> bool {
        false
    }

    pub fn who() -> (u32, PathBuf) {
        (std::process::id(), std::env::current_exe().unwrap_or_default())
    }
}

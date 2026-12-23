//! 리눅스에서 시험할 때 쓰는 것. 모양만 같으면 되는 것은 간단히 둔다.
use super::Holder;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn memory() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |name: &str| text.lines().find(|l| l.starts_with(name))?.split_whitespace().nth(1)?.parse::<u64>().ok();
    Some((kb("MemAvailable:")? * 1024, kb("MemTotal:")? * 1024))
}

/// /proc/net/tcp 에서 그 연결의 자리(inode)를 찾고, 그것을 쥔 프로그램을 찾는다. 닫은 연결의 자리는 0 이다.
pub fn peer(port: u16, server: u16) -> Holder {
    let Ok(table) = std::fs::read_to_string("/proc/net/tcp") else { return Holder::Unknown };
    let inode = table.lines().skip(1).find_map(|l| {
        let c: Vec<&str> = l.split_whitespace().collect();
        let port_of = |s: &str| u16::from_str_radix(s.rsplit(':').next()?, 16).ok();
        (port_of(c.get(1)?)? == port && port_of(c.get(2)?)? == server).then(|| c.get(9).map(|s| s.to_string()))?
    });
    let Some(inode) = inode.filter(|i| i != "0") else { return Holder::Gone };
    let want = format!("socket:[{inode}]");
    let holds = |pid: &u32| {
        let files = std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten();
        files.into_iter().any(|f| std::fs::read_link(f.path()).is_ok_and(|p| p.as_os_str() == want.as_str()))
    };
    pids().find(holds).map_or(Holder::Gone, Holder::Program)
}

fn pids() -> impl Iterator<Item = u32> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub fn parent(pid: u32) -> Option<u32> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    text.rsplit(')').next()?.split_whitespace().nth(1)?.parse().ok()
}

pub fn started(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    text.rsplit(')').next()?.split_whitespace().nth(19)?.parse().ok()
}

pub fn processes() -> Vec<super::Process> {
    pids()
        .filter_map(|pid| {
            let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_string();
            Some(super::Process { pid, parent: parent(pid)?, name })
        })
        .collect()
}

pub fn keep_awake(_on: bool) {}

pub fn note_version(_version: &str) {}

pub mod secret {
    use std::path::PathBuf;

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

pub fn open(target: &str) -> Result<(), String> {
    Command::new("xdg-open").arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn reveal(path: &Path) -> Result<(), String> {
    open(&path.parent().unwrap_or(path).to_string_lossy())
}

pub fn trash(path: &Path) -> Result<(), String> {
    let to = crate::conf::data().join("trash").join(format!("{}-{}", crate::util::token(6), path.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::create_dir_all(to.parent().unwrap()).and_then(|_| std::fs::rename(path, to)).map_err(|e| e.to_string())
}

pub fn cp949(_raw: &[u8]) -> Option<String> {
    None
}

pub fn idle() -> Option<f64> {
    None
}

pub fn known_folders() -> [Option<PathBuf>; 3] {
    ["Documents", "Desktop", "Downloads"].map(|n| Some(crate::conf::home().join(n)))
}

pub fn stamp(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).ok()?;
    Some(format!("{:x}-{:x}", m.dev(), m.ino()))
}

pub fn drives() -> Vec<PathBuf> {
    vec![]
}

pub fn language() -> Option<String> {
    std::env::var("LANG").ok().map(|l| l.chars().take(2).collect())
}

pub fn version() -> String {
    std::env::consts::OS.into()
}

pub fn disk(_: &Path) -> Option<(u64, u64)> {
    None
}

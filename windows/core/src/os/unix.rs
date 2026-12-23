//! 리눅스에서 시험할 때 쓰는 것. 모양만 같으면 되는 것은 간단히 둔다.
use super::Holder;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn memory() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |name: &str| text.lines().find(|l| l.starts_with(name))?.split_whitespace().nth(1)?.parse::<u64>().ok();
    Some((kb("MemAvailable:")? * 1024, kb("MemTotal:")? * 1024))
}

/// /proc/net 의 tcp 나 tcp6 에 적힌 연결들: (내 포트, 상대 포트, 상태, 자리 번호). 볼 수 없으면 None.
fn sockets(kind: &str) -> Option<Vec<(u16, u16, String, String)>> {
    let table = std::fs::read_to_string(Path::new("/proc/net").join(kind)).ok()?;
    let port = |s: &str| u16::from_str_radix(s.rsplit(':').next()?, 16).ok();
    let row = |l: &str| {
        let c: Vec<&str> = l.split_whitespace().collect();
        Some((port(c.get(1)?)?, port(c.get(2)?)?, c.get(3)?.to_string(), c.get(9)?.to_string()))
    };
    Some(table.lines().skip(1).filter_map(row).collect())
}

/// 그 연결의 자리(inode)를 찾고, 그것을 쥔 프로그램을 찾는다. 닫은 연결의 자리는 0 이다.
pub fn peer(port: u16, server: u16) -> Holder {
    let Some(all) = sockets("tcp") else { return Holder::Unknown };
    let seat = all.into_iter().find(|s| s.0 == port && s.1 == server).filter(|s| s.3 != "0");
    seat.and_then(|s| holder(&s.3)).map_or(Holder::Gone, Holder::Program)
}

fn holder(inode: &str) -> Option<u32> {
    let want = format!("socket:[{inode}]");
    pids().find(|pid| {
        let files = std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten();
        files.into_iter().any(|f| std::fs::read_link(f.path()).is_ok_and(|p| p.as_os_str() == want.as_str()))
    })
}

pub fn windowed() -> std::collections::HashSet<u32> {
    Default::default()
}

pub fn end(pid: u32) -> Result<(), String> {
    let o = Command::new("kill").arg(pid.to_string()).output().map_err(|e| e.to_string())?;
    o.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&o.stderr).trim().to_string())
}

fn pids() -> impl Iterator<Item = u32> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub mod ports {
    use std::path::PathBuf;

    pub fn listeners() -> Vec<(u16, u32)> {
        const LISTEN: &str = "0A";
        let all = ["tcp", "tcp6"].into_iter().filter_map(super::sockets).flatten();
        all.filter(|s| s.2 == LISTEN).filter_map(|s| Some((s.0, super::holder(&s.3)?))).collect()
    }

    pub fn folder(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }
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

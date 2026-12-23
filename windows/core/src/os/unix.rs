//! 리눅스에서 시험할 때 쓰는 것. 모양만 같으면 되는 것은 간단히 둔다.
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn memory() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |name: &str| text.lines().find(|l| l.starts_with(name))?.split_whitespace().nth(1)?.parse::<u64>().ok();
    Some((kb("MemAvailable:")? * 1024, kb("MemTotal:")? * 1024))
}

/// 리눅스와 맥의 crontab, 맥의 LaunchAgents.
pub fn timetables() -> Vec<super::Timetable> {
    use super::Timetable::{Cron, Launchd};
    let read = |cmd: &mut Command| super::proc::output(cmd, None, std::time::Duration::from_secs(10)).ok().filter(|o| o.ok()).map(|o| o.out);
    let mut out: Vec<super::Timetable> = read(Command::new("crontab").arg("-l")).map(Cron).into_iter().collect();
    let dir = crate::conf::home().join("Library/LaunchAgents");
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "plist"));
    for p in files.take(80) {
        // 이진 plist 는 plutil 이 글로 바꿔 준다
        let text = std::fs::read_to_string(&p).ok().or_else(|| read(Command::new("plutil").args(["-convert", "xml1", "-o", "-"]).arg(&p)));
        out.extend(text.map(|t| Launchd(p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), t)));
    }
    out
}

fn pids() -> impl Iterator<Item = u32> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub mod ports {
    use crate::os::Holder;
    use std::path::PathBuf;

    /// 연결의 표 한 줄: 이쪽 포트, 저쪽 포트, 상태, 자리(inode). 볼 수 없으면 None.
    fn table(file: &str) -> Option<Vec<(u16, u16, String, String)>> {
        let text = std::fs::read_to_string(file).ok()?;
        let port = |s: &str| u16::from_str_radix(s.rsplit(':').next()?, 16).ok();
        let row = |l: &str| {
            let c: Vec<&str> = l.split_whitespace().collect();
            Some((port(c.get(1)?)?, port(c.get(2)?)?, c.get(3)?.to_string(), c.get(9)?.to_string()))
        };
        Some(text.lines().skip(1).filter_map(row).collect())
    }

    /// 그 자리(inode)를 쥔 프로그램.
    fn holder(inode: &str) -> Option<u32> {
        let want = format!("socket:[{inode}]");
        super::pids().find(|pid| {
            let files = std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten();
            files.into_iter().any(|f| std::fs::read_link(f.path()).is_ok_and(|p| p.as_os_str() == want.as_str()))
        })
    }

    /// 닫은 연결의 자리는 0 이다.
    pub fn peer(port: u16, server: u16) -> Holder {
        let Some(all) = table("/proc/net/tcp") else { return Holder::Unknown };
        let seat = all.into_iter().find(|r| r.0 == port && r.1 == server).filter(|r| r.3 != "0");
        seat.and_then(|r| holder(&r.3)).map_or(Holder::Gone, Holder::Program)
    }

    pub fn listening() -> Vec<(u16, u32)> {
        const LISTEN: &str = "0A";
        let rows = ["/proc/net/tcp", "/proc/net/tcp6"].into_iter().filter_map(table).flatten().filter(|r| r.2 == LISTEN);
        rows.filter_map(|r| Some((r.0, holder(&r.3)?))).collect()
    }

    pub fn folder(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }
}

pub fn windowed() -> std::collections::HashSet<u32> {
    Default::default()
}

pub fn end(pid: u32) -> Result<(), String> {
    let o = Command::new("kill").arg(pid.to_string()).output().map_err(|e| e.to_string())?;
    o.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&o.stderr).trim().to_string())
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
    use std::fs::{create_dir_all, set_permissions, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        crate::conf::data().join("secrets")
    }

    fn file(name: &str) -> PathBuf {
        dir().join(crate::util::sha256_hex(name.as_bytes()))
    }

    pub fn set(name: &str, value: &[u8]) -> Result<(), String> {
        // 같은 컴퓨터를 쓰는 다른 계정이 읽지 못하게 폴더부터 닫는다
        let closed = create_dir_all(dir()).and_then(|()| set_permissions(dir(), Permissions::from_mode(0o700)));
        closed.and_then(|()| crate::util::write_file(&file(name), value)).map_err(|e| e.to_string())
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

pub fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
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

/// 맥의 네트워크 설정에 있는 것. 리눅스에는 모두가 따르는 자리가 없어 환경 변수만 본다.
pub fn proxy() -> Option<super::Proxy> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let said = super::proc::output(Command::new("/usr/sbin/scutil").arg("--proxy"), None, std::time::Duration::from_secs(5));
    scutil(&said.ok()?.out)
}

/// `scutil --proxy` 가 말한 것 가운데 켜진 것.
fn scutil(text: &str) -> Option<super::Proxy> {
    let lines = || text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim(), v.trim()));
    let value = |name: String| lines().find(|(k, _)| *k == name).map(|(_, v)| v);
    let one = |kind: &str| {
        let on = value(format!("{kind}Enable")) == Some("1");
        let host = value(format!("{kind}Proxy")).filter(|_| on)?;
        Some(format!("{}={host}:{}", kind.to_lowercase(), value(format!("{kind}Port")).unwrap_or("80")))
    };
    let at: Vec<String> = ["HTTPS", "HTTP"].into_iter().filter_map(one).collect();
    // 목록의 줄은 이름 자리에 차례(0, 1, …)가 온다
    let except: Vec<&str> = lines().filter(|(k, _)| k.parse::<u32>().is_ok()).map(|(_, v)| v).collect();
    (!at.is_empty()).then(|| super::Proxy { at: at.join(";"), except: except.join(";") })
}

pub fn version() -> String {
    std::env::consts::OS.into()
}

pub fn disk(_: &Path) -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_proxy_that_is_on_is_read_from_the_mac() {
        let said = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n    1 : 169.254/16\n  }\n  HTTPEnable : 1\n  HTTPPort : 8080\n  HTTPProxy : a.example\n  HTTPSEnable : 0\n  HTTPSProxy : b.example\n}\n";
        let got = scutil(said).unwrap();
        assert_eq!((got.at.as_str(), got.except.as_str()), ("http=a.example:8080", "*.local;169.254/16"));
        assert_eq!(scutil(&said.replace("HTTPSEnable : 0", "HTTPSEnable : 1")).unwrap().at, "https=b.example:80;http=a.example:8080");
        assert_eq!(scutil(&said.replace("HTTPEnable : 1", "HTTPEnable : 0")), None);
    }

    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_secret_is_shut_to_other_accounts() {
        let data = crate::temp::data("secret");
        secret::set("a", b"b").unwrap();
        assert_eq!(secret::get("a").unwrap(), b"b");
        assert_eq!(std::fs::metadata(data.join("secrets")).unwrap().permissions().mode() & 0o777, 0o700);
    }
}

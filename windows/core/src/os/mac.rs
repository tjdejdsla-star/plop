//! macOS 의 것. 커널(sysctl, libproc)과 IOKit, Foundation 에 바로 묻는다: 명령을 띄워 묻지 않는다.
use super::mac_cf::{self as cf, Own, Raw};
use super::{mac_allow as allow, proc, Process, Timetable};
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCopyComputerName(store: cf::Raw, encoding: *mut u32) -> cf::Raw;
    fn SCDynamicStoreCopyProxies(store: cf::Raw) -> cf::Raw;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> Raw;
    fn IOServiceGetMatchingService(port: u32, matching: Raw) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: Raw, alloc: Raw, options: u32) -> Raw;
    fn IOObjectRelease(object: u32) -> c_int;
}

extern "C" {
    fn mach_host_self() -> u32;
    fn CFLocaleCopyPreferredLanguages() -> Raw;
}

// ---------------------------------------------------------------- 커널에 묻기
/// 이름으로 묻는 수 하나.
fn number(name: &CStr) -> Option<u64> {
    let (mut v, mut n) = (0u64, size_of::<u64>());
    // SAFETY: 자리와 그 크기를 준다. 네 바이트짜리 답은 앞쪽(작은 자리)에 적힌다
    let code = unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut v).cast(), &mut n, std::ptr::null_mut(), 0) };
    (code == 0).then_some(v)
}

/// 이름으로 묻는 글 하나.
fn words(name: &CStr) -> Option<String> {
    let mut buf = [0u8; 128];
    let mut n = buf.len();
    // SAFETY: 자리와 그 크기를 준다. 넘치면 오류를 주고 적지 않는다
    let code = unsafe { libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) };
    (code == 0).then(|| CStr::from_bytes_until_nul(&buf).ok()?.to_str().ok().map(String::from))?
}

/// launchd 는 한 프로그램이 함께 여는 파일을 256개로 묶어 둔다. 자식(개발 서버, 짓는 도구)도 물려받아 늘려 둔다.
pub fn more_files() {
    const WANT: u64 = 10_240;
    let mut now = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: 받을 자리를 주고, 받은 것을 허락된 끝까지만 올려 되돌려 준다
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut now) == 0 && now.rlim_cur < WANT {
            now.rlim_cur = WANT.min(now.rlim_max);
            libc::setrlimit(libc::RLIMIT_NOFILE, &now);
        }
    }
}

/// 바로 쓸 수 있는 것: 빈 쪽, 한동안 안 쓴 쪽, 버려도 되는 쪽.
pub fn memory() -> Option<(u64, u64)> {
    static HOST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let (total, page) = (number(c"hw.memsize")?, number(c"hw.pagesize")?);
    // SAFETY: 물을 때마다 쥔 수가 늘어 한 번만 받아 둔다
    let host = *HOST.get_or_init(|| unsafe { mach_host_self() });
    // SAFETY: 0 으로 채운 자리와 그 칸 수를 준다
    let got = unsafe {
        let mut v: libc::vm_statistics64 = std::mem::zeroed();
        let mut n = libc::HOST_VM_INFO64_COUNT;
        (libc::host_statistics64(host, libc::HOST_VM_INFO64, (&raw mut v).cast(), &mut n) == 0).then_some(v)
    }?;
    let spare = u64::from(got.free_count) + u64::from(got.inactive_count) + u64::from(got.purgeable_count);
    Some(((spare * page).min(total), total))
}

/// 메모리가 모자란지 볼 때 macOS 가 스스로 쓰는 값: 쓰지 않는 것을 압축하거나 버려서 낼 수 있는 몫까지 센 비율.
pub fn room() -> Option<(u64, u64)> {
    let total = number(c"hw.memsize")?;
    Some((total / 100 * number(c"kern.memorystatus_level")?.min(100), total))
}

/// 커널의 표(kinfo_proc) 한 줄에서 쓰는 것의 자리. 남의 프로그램(터미널을 연 login)도 보인다.
mod row {
    pub const SIZE: usize = 648;
    pub const STAT: usize = 36;
    pub const PID: usize = 40;
    pub const NAME: usize = 243;
    pub const PARENT: usize = 560;
    /// 끝났지만 아직 거두어지지 않은 것
    pub const GONE: u8 = 5;
}

fn table(what: c_int, id: c_int) -> Option<Vec<u8>> {
    let mut ask = [libc::CTL_KERN, libc::KERN_PROC, what, id];
    let (mut buf, mut n) = (vec![], 0usize);
    // SAFETY: 먼저 크기를 묻고, 그사이 늘어날 몫까지 마련한 자리와 그 크기를 준다
    unsafe {
        if libc::sysctl(ask.as_mut_ptr(), 4, std::ptr::null_mut(), &mut n, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        n += row::SIZE * 32;
        buf.resize(n, 0u8);
        if libc::sysctl(ask.as_mut_ptr(), 4, buf.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
    }
    buf.truncate(n);
    Some(buf)
}

fn int_at(r: &[u8], at: usize) -> i32 {
    r.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, i32::from_ne_bytes)
}

fn one(pid: u32) -> Option<Vec<u8>> {
    table(libc::KERN_PROC_PID, pid as c_int).filter(|r| r.len() == row::SIZE && int_at(r, row::PID) as u32 == pid)
}

pub fn parent(pid: u32) -> Option<u32> {
    one(pid).map(|r| int_at(&r, row::PARENT) as u32)
}

/// 켜진 때(백만분의 1초).
pub fn started(pid: u32) -> Option<u64> {
    let r = one(pid)?;
    let sec = i64::from_ne_bytes(r[..8].try_into().ok()?);
    Some(sec as u64 * 1_000_000 + int_at(&r, 8) as u64)
}

/// 지금 도는 것마다 한 줄씩.
fn rows<T>(look: impl Fn(u32, u32, &[u8]) -> T) -> Vec<T> {
    let all = table(libc::KERN_PROC_ALL, 0).unwrap_or_default();
    let live = all.chunks_exact(row::SIZE).filter(|r| r[row::STAT] != row::GONE && int_at(r, row::PID) > 0);
    live.map(|r| look(int_at(r, row::PID) as u32, int_at(r, row::PARENT) as u32, r)).collect()
}

/// (번호, 부모)만. 이름까지 알아보는 것보다 훨씬 빠르다.
pub fn pairs() -> Vec<(u32, u32)> {
    rows(|pid, parent, _| (pid, parent))
}

pub fn processes() -> Vec<Process> {
    rows(|pid, parent, r| {
        // 커널의 표에는 이름이 열여섯 글자까지만 있다
        let short = || CStr::from_bytes_until_nul(&r[row::NAME..row::NAME + 17]).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
        Process { pid, parent, name: program(pid).as_deref().and_then(name).unwrap_or_else(short) }
    })
}

/// 실행 파일의 자리.
pub fn program(pid: u32) -> Option<PathBuf> {
    let mut buf = [0u8; 4 * libc::PATH_MAX as usize];
    // SAFETY: 자리와 그 크기를 주고, 돌아온 길이만큼만 읽는다
    let n = unsafe { libc::proc_pidpath(pid as c_int, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| PathBuf::from(OsStr::from_bytes(&buf[..n as usize])))
}

/// 사람이 부르는 이름. Claude Code 는 실행 파일 이름이 판 번호라(…/claude/versions/2.1.0) 윗폴더의 이름을 쓴다.
fn name(p: &Path) -> Option<String> {
    let last = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let up = p.parent()?;
    if last(up).as_deref() == Some("versions") {
        return last(up.parent()?);
    }
    last(p)
}

/// 터미널에서 연 앱은 그 터미널의 무리에 들지 않아(launchd 가 띄운다) 따로 가릴 창이 없다.
pub fn windowed() -> std::collections::HashSet<u32> {
    Default::default()
}

/// 스스로 정리하고 끝낼 틈을 주고, 그래도 돌면 끝낸다.
pub fn end(pid: u32) -> Result<(), String> {
    const PATIENCE: Duration = Duration::from_secs(1);
    match proc::signal(pid as i32, libc::SIGTERM) {
        Ok(()) => {}
        Err(libc::ESRCH) => return Ok(()),
        Err(_) => return Err("다른 사용자나 macOS 의 프로그램이라 끌 수 없어요".into()),
    }
    let began = Instant::now();
    while began.elapsed() < PATIENCE {
        if one(pid).is_none_or(|r| r[row::STAT] == row::GONE) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = proc::signal(pid as i32, libc::SIGKILL);
    Ok(())
}

pub fn idle() -> Option<f64> {
    let key = Own::text("HIDIdleTime")?;
    // SAFETY: matching 은 찾기가 가져가고, 찾은 것은 다 읽고 돌려준다. 받은 값은 Own 이 놓는다
    let nanos = unsafe {
        let hid = IOServiceGetMatchingService(0, IOServiceMatching(c"IOHIDSystem".as_ptr()));
        if hid == 0 {
            return None;
        }
        let v = Own::new(IORegistryEntryCreateCFProperty(hid, key.raw(), std::ptr::null(), 0));
        IOObjectRelease(hid);
        v.and_then(|v| cf::int_of(v.raw()))
    }?;
    Some(nanos as f64 / 1e9)
}

/// 배터리가 몇 % 남았고, 전원에 꽂혀 있나.
pub fn battery() -> Option<(i64, bool)> {
    let keys = [Own::text("CurrentCapacity")?, Own::text("MaxCapacity")?, Own::text("ExternalConnected")?];
    // SAFETY: matching 은 찾기가 가져가고, 찾은 것은 다 읽고 돌려준다. 받은 값은 Own 이 놓는다
    let [now, full, plugged] = unsafe {
        let found = IOServiceGetMatchingService(0, IOServiceMatching(c"AppleSmartBattery".as_ptr()));
        if found == 0 {
            return None;
        }
        let got = keys.map(|k| Own::new(IORegistryEntryCreateCFProperty(found, k.raw(), std::ptr::null(), 0)));
        IOObjectRelease(found);
        got
    };
    let count = |v: Option<Own>| v.and_then(|v| cf::int_of(v.raw())).filter(|n| *n > 0);
    let full = count(full)?;
    Some(((count(now).unwrap_or(0) * 100 / full).clamp(0, 100), plugged.is_some_and(|v| cf::on(v.raw()))))
}

/// 이 로그인의 화면 상태에 적혀 있다. 화면이 없는 로그인(ssh)이면 아니라고 본다.
pub fn locked() -> bool {
    let Some(f) = allow::function(allow::APPS, c"CGSessionCopyCurrentDictionary") else { return false };
    // SAFETY: CFDictionaryRef CGSessionCopyCurrentDictionary(void). 받은 것은 Own 이 놓는다
    let now = Own::new(unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> Raw>(f)() });
    now.is_some_and(|now| cf::look(&now, "CGSSessionScreenIsLocked", cf::on))
}

// ---------------------------------------------------------------- 글자표, 자리, 판
pub fn cp949(raw: &[u8]) -> Option<String> {
    const KOREAN: u32 = 0x0422; // kCFStringEncodingDOSKorean
    cf::text_of(Own::coded(raw, KOREAN)?.raw())
}

/// iCloud Drive 에 올려 둔 것도 이 자리로 보인다.
pub fn known_folders() -> [Option<PathBuf>; 3] {
    ["Documents", "Desktop", "Downloads"].map(|n| Some(crate::conf::home().join(n)))
}

pub fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

pub fn stamp(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).ok()?;
    Some(format!("{:x}-{:x}", m.dev(), m.ino()))
}

/// 따로 꽂거나 나눠 둔 디스크. 네트워크 자리와 읽기만 되는 것(설치 이미지), 숨긴 것은 빼고, 멎은 것이 있어도 기다리지 않는다.
pub fn drives() -> Vec<PathBuf> {
    const MOST: usize = 64;
    // SAFETY: 0 으로 채운 자리와 그 크기를 주고, 돌아온 수만큼만 읽는다
    let mut all: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; MOST];
    // SAFETY: 위와 같다
    let n = unsafe { libc::getfsstat(all.as_mut_ptr(), size_of_val(&all[..]) as c_int, libc::MNT_NOWAIT) };
    all.truncate(n.max(0) as usize);
    let usable = |s: &libc::statfs| {
        let flags = s.f_flags as c_int;
        flags & libc::MNT_LOCAL != 0 && flags & (libc::MNT_RDONLY | libc::MNT_DONTBROWSE) == 0
    };
    let at = |s: &libc::statfs| {
        let raw: Vec<u8> = s.f_mntonname.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
        PathBuf::from(OsStr::from_bytes(&raw))
    };
    all.iter().filter(|s| usable(s)).map(at).filter(|p| p.starts_with("/Volumes")).collect()
}

pub fn language() -> Option<String> {
    // SAFETY: 받은 줄은 Own 이 놓는다
    let list = Own::new(unsafe { CFLocaleCopyPreferredLanguages() })?;
    cf::texts_of(list.raw()).first()?.split(['-', '_']).next().map(str::to_lowercase)
}

/// 시스템 설정 › 네트워크에 켜 둔 프록시.
pub fn proxy() -> Option<super::Proxy> {
    // SAFETY: 비워도 되고, 받은 묶음은 Own 이 놓는다
    let set = Own::new(unsafe { SCDynamicStoreCopyProxies(std::ptr::null()) })?;
    let one = |kind: &str| {
        let on = cf::look(&set, &format!("{kind}Enable"), cf::int_of) == Some(1);
        let host = cf::look(&set, &format!("{kind}Proxy"), cf::text_of).filter(|h| on && !h.is_empty())?;
        let port = cf::look(&set, &format!("{kind}Port"), cf::int_of).unwrap_or(80);
        Some(format!("{}={host}:{port}", kind.to_lowercase()))
    };
    let at: Vec<String> = ["HTTPS", "HTTP"].into_iter().filter_map(one).collect();
    (!at.is_empty()).then(|| super::Proxy { at: at.join(";"), except: cf::look(&set, "ExceptionsList", cf::texts_of).join(";") })
}

/// crontab 과, 이 사용자가 켜 둔 LaunchAgents.
pub fn timetables() -> Vec<Timetable> {
    const MOST: usize = 80;
    let dir = crate::conf::home().join("Library/LaunchAgents");
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let read = |p: PathBuf| {
        // 이진 plist 는 plutil 이 글로 바꿔 준다
        let text = std::fs::read_to_string(&p)
            .ok()
            .or_else(|| super::said("/usr/bin/plutil", &["-convert".as_ref(), "xml1".as_ref(), "-o".as_ref(), "-".as_ref(), p.as_os_str()]));
        Some(Timetable::Launchd(p.file_stem()?.to_string_lossy().into_owned(), text?))
    };
    let agents = files.filter(|p| p.extension().is_some_and(|e| e == "plist")).take(MOST).filter_map(read);
    super::cron().into_iter().chain(agents).collect()
}

/// 시스템 설정 › 일반 › 이름에 적힌 것.
pub fn computer() -> Option<String> {
    // SAFETY: 둘 다 비워도 된다. 받은 글은 Own 이 놓는다
    let name = Own::new(unsafe { SCDynamicStoreCopyComputerName(std::ptr::null(), std::ptr::null_mut()) })?;
    cf::text_of(name.raw())
}

pub fn host_name() -> Option<String> {
    let mut buf = [0u8; 256];
    // SAFETY: buf 의 길이를 함께 넘기고, 잘렸을 때를 위해 끝의 0 은 남긴다
    let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len() - 1) } == 0;
    ok.then(|| buf.split(|b| *b == 0).next().map(|n| String::from_utf8_lossy(n).into_owned())).flatten()
}

/// macOS 의 판: 27.3.1 → (27, 3)
pub fn release() -> (u32, u32) {
    let v = words(c"kern.osproductversion").unwrap_or_default();
    let mut n = v.split('.').map(|x| x.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

pub fn script_policy() -> bool {
    false
}

pub fn version() -> String {
    let (v, build) = (words(c"kern.osproductversion"), words(c"kern.osversion"));
    format!("macOS {} ({})", v.unwrap_or_default(), build.unwrap_or_default())
}

/// portable-pty 가 띄우기 전에 신호를 처음대로 돌려놓아 따로 할 것이 없다.
pub fn hear_ctrl_c() {}

pub fn behind() {
    // SAFETY: 이 스레드의 차례만 바꾼다
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) };
}

/// 판은 앱 묶음의 Info.plist 에 적혀 있어 따로 적어 둘 곳이 없다.
pub fn note_version(_version: &str) {}

/// 찍을 때 macOS 가 파일에 붙여 두는 쪽지가 있나.
pub fn is_screenshot(path: &Path) -> bool {
    const NOTE: &CStr = c"com.apple.metadata:kMDItemIsScreenCapture";
    let Ok(raw) = CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: 끝이 0 인 이름 둘을 주고, 받을 자리 없이 길이만 묻는다
    unsafe { libc::getxattr(raw.as_ptr(), NOTE.as_ptr(), std::ptr::null_mut(), 0, 0, 0) >= 0 }
}

pub fn disk(path: &Path) -> Option<(u64, u64)> {
    let raw = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: 끝이 0 인 자리 이름과 0 으로 채운 자리를 준다
    let s = unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        (libc::statfs(raw.as_ptr(), &mut s) == 0).then_some(s)
    }?;
    let each = u64::from(s.f_bsize);
    Some((s.f_bavail * each, s.f_blocks * each))
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;

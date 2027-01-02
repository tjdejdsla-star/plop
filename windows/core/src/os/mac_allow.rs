//! macOS 가 이 본체에게 켜 준 권한. 본체가 띄운 일도 본체의 권한으로 돈다.
//! 보는 것은 묻는 창을 띄우지 않는다. 묻는 것(ask_*)은 사람이 '켜기'를 눌렀을 때만 부른다.
#![cfg_attr(any(test, feature = "practice"), allow(dead_code))]
use super::mac_cf::{kCFBooleanTrue, Own, Raw};
use super::proc;
use std::ffi::{c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

pub(super) const APPS: &CStr = c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";
/// 공개된 함수는 아니지만, 폴더를 열어 보지 않고(열면 macOS 가 묻는다) 아는 길은 이것뿐이다. 없어지면 '모름'이 된다
const TCC: &CStr = c"/System/Library/PrivateFrameworks/TCC.framework/TCC";

/// 늘 켜 둘 것이 아니라 물을 때만 연다. 켜자마자 드는 램이 는다.
pub(super) fn function(library: &CStr, name: &CStr) -> Option<*mut c_void> {
    // SAFETY: 끝이 0 인 글 둘. 연 것은 닫지 않아 받은 자리가 늘 살아 있다
    let at = unsafe { libc::dlsym(libc::dlopen(library.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL), name.as_ptr()) };
    (!at.is_null()).then_some(at)
}

/// 앱을 대신 누르고 글자를 넣는 권한과 화면을 보는 권한의 이름. `plop-core allowed <이름>` 이 끝 번호로 답한다.
const CONTROL: &str = "control";
const SCREEN: &str = "screen";

/// 이 프로그램이 지금 아는 답.
fn known(what: &str) -> bool {
    let name = if what == CONTROL { c"AXIsProcessTrusted" } else { c"CGPreflightScreenCaptureAccess" };
    // SAFETY: Boolean AXIsProcessTrusted(void), bool CGPreflightScreenCaptureAccess(void)
    function(APPS, name).is_some_and(|f| unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u8>(f)() } != 0)
}

pub fn main(args: &[String]) -> i32 {
    i32::from(!args.first().is_some_and(|w| [CONTROL, SCREEN].contains(&w.as_str()) && known(w)))
}

/// 돌고 있는 프로그램에게 macOS 는 켜기 전의 답을 계속 줄 수 있다. 꺼졌다고 하면 새로 띄운 나에게 한 번 더 묻는다.
fn allowed(what: &str) -> bool {
    let again = |me| proc::output(Command::new(me).args(["allowed", what]), None, Duration::from_secs(5)).is_ok_and(|o| o.ok());
    known(what) || std::env::current_exe().is_ok_and(again)
}

/// 앱을 대신 누르고 글자를 넣어도 되나.
pub fn control() -> bool {
    allowed(CONTROL)
}

pub fn ask_control() {
    let key = Own::text("AXTrustedCheckOptionPrompt");
    let (Some(f), Some(key)) = (function(APPS, c"AXIsProcessTrustedWithOptions"), key) else { return };
    // SAFETY: kCFBooleanTrue 는 늘 있는 값이고, 사전은 부르는 동안 살아 있다
    unsafe {
        let Some(options) = Own::dict(&[(key.raw(), kCFBooleanTrue)]) else { return };
        std::mem::transmute::<*mut c_void, extern "C" fn(Raw) -> u8>(f)(options.raw());
    }
}

/// 화면을 봐도 되나.
pub fn screen() -> bool {
    allowed(SCREEN)
}

pub fn ask_screen() {
    if let Some(f) = function(APPS, c"CGRequestScreenCaptureAccess") {
        // SAFETY: bool CGRequestScreenCaptureAccess(void)
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u8>(f)() };
    }
}

/// 전체 디스크 접근: 그 권한이 있어야만 열리는 파일을 열어 본다(읽지는 않는다). 파일이 없으면 None.
pub fn disk() -> Option<bool> {
    match std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db") {
        Ok(_) => Some(true),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Some(false),
        Err(_) => None,
    }
}

/// macOS 가 따로 지키는 홈 아래의 폴더들.
pub const GUARDED: [&str; 3] = ["Desktop", "Documents", "Downloads"];

/// 그 가운데 하나를 읽어도 되나. 아직 묻지 않았으면 None. 전체 디스크 접근이면 모두 열린다.
pub fn folder(name: &str) -> Option<bool> {
    if disk() == Some(true) {
        return Some(true);
    }
    let f = function(TCC, c"TCCAccessPreflight")?;
    let service = Own::text(&format!("kTCCServiceSystemPolicy{name}Folder"))?;
    // SAFETY: int TCCAccessPreflight(CFStringRef, CFDictionaryRef). 둘째는 비워도 된다. 0 허용, 1 거절, 2 아직
    match unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(Raw, Raw) -> c_int>(f)(service.raw(), std::ptr::null()) } {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// 열면 묻는 창이 뜨고, 사람이 고를 때까지 돌아오지 않나. 거절한 폴더는 묻지 않고 바로 막히므로 아니다.
pub fn asks_first(dir: &Path) -> bool {
    /// 한 번 정해지면 끌 때까지 다시 묻지 않는다. 폴더를 둘러볼 때마다 시스템에 물으면 느리다
    static SETTLED: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
    let home = crate::conf::home();
    let Some(at) = GUARDED.iter().position(|name| dir.starts_with(home.join(name))) else { return false };
    if !SETTLED[at].load(Relaxed) && folder(GUARDED[at]).is_some() {
        SETTLED[at].store(true, Relaxed);
    }
    !SETTLED[at].load(Relaxed)
}

/// 아직 묻지 않은 폴더를 하나씩 열어 macOS 가 묻게 한다. 창마다 사람이 답할 때까지 돌아오지 않는다.
pub fn ask_folders() -> [Option<bool>; GUARDED.len()] {
    GUARDED.map(|name| {
        folder(name).or_else(|| match std::fs::read_dir(crate::conf::home().join(name)) {
            Ok(_) => Some(true),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Some(false),
            Err(_) => None,
        })
    })
}

/// Apple 이벤트를 받을 앱을 적는 값(AEDesc).
#[repr(C, packed(2))]
struct Target {
    kind: u32,
    data: *mut c_void,
}

/// 그 앱을 명령으로 다룰 수 있나. 아직 묻지 않았거나 앱이 꺼져 있으면 None. ask 면 macOS 가 묻고, 답할 때까지 돌아오지 않는다.
pub fn automate(bundle: &str, ask: bool) -> Option<bool> {
    const SERVICES: &CStr = c"/System/Library/Frameworks/CoreServices.framework/CoreServices";
    const ANY: u32 = u32::from_be_bytes(*b"****");
    const REFUSED: c_int = -1743;
    type Make = extern "C" fn(u32, *const u8, isize, *mut Target) -> i16;
    type Check = extern "C" fn(*const Target, u32, u32, u8) -> c_int;
    type Drop = extern "C" fn(*mut Target) -> i16;
    let (make, check, drop) =
        (function(SERVICES, c"AECreateDesc")?, function(SERVICES, c"AEDeterminePermissionToAutomateTarget")?, function(SERVICES, c"AEDisposeDesc")?);
    let mut to = Target { kind: 0, data: std::ptr::null_mut() };
    // SAFETY: 헤더에 적힌 모양 그대로 부른다. 이름은 베껴 가고, 만든 값은 다 쓰고 한 번 놓는다
    let said = unsafe {
        if std::mem::transmute::<*mut c_void, Make>(make)(u32::from_be_bytes(*b"bund"), bundle.as_ptr(), bundle.len() as isize, &raw mut to) != 0 {
            return None;
        }
        let said = std::mem::transmute::<*mut c_void, Check>(check)(&raw const to, ANY, ANY, u8::from(ask));
        std::mem::transmute::<*mut c_void, Drop>(drop)(&raw mut to);
        said
    };
    match said {
        0 => Some(true),
        REFUSED => Some(false),
        _ => None,
    }
}

/// 시스템 설정의 목록에 오르는 프로그램: macOS 가 이 본체의 권한을 물을 때 보는 번호와 자리. 다른 프로그램이 띄웠으면 그것이다.
pub fn who() -> (u32, PathBuf) {
    let me = std::process::id();
    let of = function(c"/usr/lib/libSystem.B.dylib", c"responsibility_get_pid_responsible_for_pid");
    // SAFETY: pid_t f(pid_t). 공개된 함수가 아니라 없을 수 있고, 그러면 나 자신으로 본다
    let pid = of.map_or(me as c_int, |f| unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(c_int) -> c_int>(f)(me as c_int) });
    let found = u32::try_from(pid).ok().and_then(|pid| Some((pid, super::imp::program(pid)?)));
    found.unwrap_or_else(|| (me, std::env::current_exe().unwrap_or_default()))
}

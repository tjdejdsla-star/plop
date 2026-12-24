//! macOS 가 이 본체에게 켜 준 권한. 본체가 띄운 일도 본체의 권한으로 돈다.
//! 보는 것은 묻는 창을 띄우지 않는다. 묻는 것(ask_*)은 사람이 '켜기'를 눌렀을 때만 부른다.
#![cfg_attr(any(test, feature = "practice"), allow(dead_code))]
use super::mac_cf::{kCFBooleanTrue, Own, Raw};
use std::ffi::{c_int, c_void, CStr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub(super) const APPS: &CStr = c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";
/// 공개된 함수는 아니지만, 폴더를 열어 보지 않고(열면 macOS 가 묻는다) 아는 길은 이것뿐이다. 없어지면 '모름'이 된다
const TCC: &CStr = c"/System/Library/PrivateFrameworks/TCC.framework/TCC";

/// 늘 켜 둘 것이 아니라 물을 때만 연다. 켜자마자 드는 램이 는다.
pub(super) fn function(library: &CStr, name: &CStr) -> Option<*mut c_void> {
    // SAFETY: 끝이 0 인 글 둘. 연 것은 닫지 않아 받은 자리가 늘 살아 있다
    let at = unsafe { libc::dlsym(libc::dlopen(library.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL), name.as_ptr()) };
    (!at.is_null()).then_some(at)
}

/// 앱을 대신 누르고 글자를 넣어도 되나.
pub fn control() -> bool {
    // SAFETY: Boolean AXIsProcessTrusted(void)
    function(APPS, c"AXIsProcessTrusted").is_some_and(|f| unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u8>(f)() } != 0)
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
    // SAFETY: bool CGPreflightScreenCaptureAccess(void)
    function(APPS, c"CGPreflightScreenCaptureAccess").is_some_and(|f| unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u8>(f)() } != 0)
}

pub fn ask_screen() {
    if let Some(f) = function(APPS, c"CGRequestScreenCaptureAccess") {
        // SAFETY: bool CGRequestScreenCaptureAccess(void)
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u8>(f)() };
    }
}

/// macOS 가 따로 지키는 홈 아래의 폴더들.
const GUARDED: [&str; 3] = ["Desktop", "Documents", "Downloads"];

/// 그 가운데 하나를 읽어도 되나. 아직 묻지 않았으면 None.
fn folder(name: &str) -> Option<bool> {
    let f = function(TCC, c"TCCAccessPreflight")?;
    let service = Own::text(&format!("kTCCServiceSystemPolicy{name}Folder"))?;
    // SAFETY: int TCCAccessPreflight(CFStringRef, CFDictionaryRef). 둘째는 비워도 된다. 0 허용, 1 거절, 2 아직
    match unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(Raw, Raw) -> c_int>(f)(service.raw(), std::ptr::null()) } {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// 데스크탑, 문서, 다운로드를 읽어도 되나. 아직 묻지 않은 폴더가 있으면 None.
pub fn folders() -> Option<bool> {
    GUARDED.into_iter().map(folder).try_fold(true, |all, one| Some(all && one?))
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

/// 폴더를 하나씩 열어 본다. macOS 가 처음 보는 것이면 그때 묻는다.
pub fn ask_folders() {
    for dir in super::known_folders().into_iter().flatten() {
        let _ = std::fs::read_dir(dir);
    }
}

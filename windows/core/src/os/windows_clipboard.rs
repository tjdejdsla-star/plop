//! 클립보드의 글. 다른 프로그램이 쥐고 있을 때가 잦아 잠깐씩 기다려 본다.
use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

/// 열어 둔 클립보드. 놓으면 닫는다.
struct Open;

impl Open {
    fn new() -> Option<Open> {
        const TRIES: usize = 20;
        (0..TRIES).find_map(|n| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(15));
            }
            // SAFETY: 창 없이 연다. 열렸으면 Drop 에서 닫는다
            (unsafe { OpenClipboard(null_mut()) } != 0).then_some(Open)
        })
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: 이 스레드가 연 것이다
        unsafe { CloseClipboard() };
    }
}

/// 글이 없으면(그림이나 파일이면) 빈 글.
pub fn read() -> Option<String> {
    let _open = Open::new()?;
    // SAFETY: 받은 자리는 클립보드의 것이라 읽기만 하고, 그 크기 안에서 0 까지만 읽는다
    unsafe {
        let held = GetClipboardData(CF_UNICODETEXT.into());
        if held.is_null() {
            return Some(String::new());
        }
        let at = GlobalLock(held).cast::<u16>();
        if at.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(at, GlobalSize(held) / 2);
        let text = String::from_utf16_lossy(units.split(|u| *u == 0).next().unwrap_or_default());
        GlobalUnlock(held);
        Some(text.replace("\r\n", "\n"))
    }
}

pub fn write(text: &str) -> bool {
    // 윈도우의 글은 줄 끝이 두 글자다
    let units: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    let Some(_open) = Open::new() else { return false };
    // SAFETY: 글의 크기만큼 마련한 자리에 옮긴다. 넘겨주면 클립보드의 것이 되고, 넘기지 못하면 여기서 돌려준다
    unsafe {
        let held = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        let at = if held.is_null() { null_mut() } else { GlobalLock(held).cast::<u16>() };
        if at.is_null() {
            return false;
        }
        at.copy_from_nonoverlapping(units.as_ptr(), units.len());
        GlobalUnlock(held);
        let given = EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT.into(), held).is_null();
        if !given {
            GlobalFree(held);
        }
        given
    }
}

//! 윈도우 창을 만드는 한 길. 창마다 그 창의 일을 하는 것(Face)을 붙여 두고, 윈도우가 보낸 말을 그리로 넘긴다.
//! 창은 모두 main 스레드에서 만들고 부른다.
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, GetMonitorInfoW, MonitorFromPoint, HFONT, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetSystemMetricsForDpi, SystemParametersInfoForDpi};
use windows::Win32::UI::WindowsAndMessaging::*;

pub trait Face {
    /// 답을 주면 그것으로 끝. None 이면 윈도우의 기본 동작을 한다.
    fn on(&self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
}

/// 창의 자리와 크기.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn instance() -> HINSTANCE {
    // SAFETY: 이 프로그램 자신의 손잡이를 묻기만 한다
    unsafe { GetModuleHandleW(None) }.map(Into::into).unwrap_or_default()
}

/// 숨긴 채로 만든다. 보이게 하는 것은 부르는 쪽이 한다.
pub fn make(class: PCWSTR, title: &str, (style, ex): (WINDOW_STYLE, WINDOW_EX_STYLE), at: Place, face: Rc<dyn Face>) -> Result<HWND> {
    // SAFETY: 이름과 구조체는 부르는 동안 살아 있다. face 는 상자에 담아 창에 맡기고 WM_NCDESTROY 에서 돌려받는다
    unsafe {
        let kind = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hear),
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&kind); // 두 번째부터는 이미 있다고 답한다
        let face = Box::into_raw(Box::new(face));
        CreateWindowExW(ex, class, &HSTRING::from(title), style, at.x, at.y, at.w, at.h, None, None, Some(instance()), Some(face.cast()))
    }
}

/// SAFETY: 윈도우만 부른다. 창에 맡긴 것은 WM_NCCREATE 와 WM_NCDESTROY 사이에만 있다.
unsafe extern "system" fn hear(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let made = l.0 as *const CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*made).lpCreateParams as isize);
    }
    let kept = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Rc<dyn Face>;
    if !kept.is_null() {
        let face = (*kept).clone(); // 말을 듣는 사이에 창이 없어져도 살아 있게
        if msg == WM_NCDESTROY {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(kept));
        }
        // 한 번 틀려도 창과 몸통은 계속 돈다
        match catch_unwind(AssertUnwindSafe(|| face.on(hwnd, msg, w, l))) {
            Ok(Some(answer)) => return answer,
            Ok(None) => {}
            Err(_) => plop_core::note!("창이 말({msg:#x})을 듣다 멈췄어요"),
        }
    }
    DefWindowProcW(hwnd, msg, w, l)
}

/// 끝내라는 말(PostQuitMessage)이 올 때까지 돈다. first 가 true 를 주면 그 말은 거기서 끝난다.
pub fn run(first: impl Fn(&MSG) -> bool) {
    let mut m = MSG::default();
    // SAFETY: 받은 말을 그대로 넘긴다
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if !first(&m) {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

/// 시험에서: done 이 true 를 줄 때까지만 말을 돌린다.
#[cfg(test)]
pub fn run_until(done: impl Fn(&MSG) -> bool) {
    run(|m| {
        let end = done(m);
        if end {
            // SAFETY: 이 스레드의 말 돌리기를 끝낸다
            unsafe { PostQuitMessage(0) };
        }
        end
    });
}

/// 실행 파일에 담긴 그림(resources/)을 화면 배율에 맞는 크기로. 놓으면 없어지므로 쓰는 동안 들고 있는다.
/// LR_SHARED 로 나눠 쓰지 않는다. 그러면 크기가 달라도 처음 부른 것이 그대로 온다.
pub struct Icon(pub HICON);

impl Icon {
    pub fn load(id: u16, small: bool, dpi: u32) -> Icon {
        let (w, h) = if small { (SM_CXSMICON, SM_CYSMICON) } else { (SM_CXICON, SM_CYICON) };
        // SAFETY: 담긴 그림의 번호와 크기를 준다
        unsafe {
            let (w, h) = (GetSystemMetricsForDpi(w, dpi), GetSystemMetricsForDpi(h, dpi));
            let got = LoadImageW(Some(instance()), PCWSTR(id as usize as *const u16), IMAGE_ICON, w, h, LR_DEFAULTCOLOR);
            Icon(got.map(|h| HICON(h.0)).unwrap_or_default())
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: 우리가 만든 그림
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// 윈도우가 쓰는 글꼴(한국어 윈도우면 맑은 고딕)을 이 크기로.
/// 쓰고 나면 부르는 쪽이 버린다.
///
/// SAFETY: 윈도우에 글꼴의 이름을 묻고 하나를 만든다.
pub unsafe fn font(size: i32, dpi: u32) -> HFONT {
    let mut m = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
    let _ = SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, m.cbSize, Some(std::ptr::from_mut(&mut m).cast()), 0, dpi);
    m.lfMessageFont.lfHeight = -super::window::scale(size, dpi);
    m.lfMessageFont.lfWeight = 400;
    CreateFontIndirectW(&m.lfMessageFont)
}

/// 그 점이 있는 화면에서 작업 표시줄을 뺀 자리.
pub fn work_area(at: POINT) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: 크기를 적은 구조체 하나를 채워 준다
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY), &mut m) };
    m.rcWork
}

/// 앞으로 가져온다. 접혀 있으면 편다.
pub fn front(hwnd: HWND) {
    // SAFETY: 우리 창의 손잡이
    unsafe {
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(hwnd);
    }
}

/// 창의 종류 이름.
pub fn kind(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: 받을 자리의 길이를 함께 준다
    let n = unsafe { GetClassNameW(hwnd, &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

/// 작업 표시줄의 숨은 아이콘 창인가. 앞의 창이 닫히면 누르지 않아도 저 혼자 되살아나 앞자리를 가져간다.
pub fn hidden_icons(hwnd: HWND) -> bool {
    kind(hwnd) == "TopLevelWindowForOverflowXamlIsland"
}

pub fn inside(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: 우리 창의 손잡이와 받을 자리
    let _ = unsafe { GetClientRect(hwnd, &mut r) };
    r
}

pub fn low(v: isize) -> i32 {
    (v & 0xFFFF) as i16 as i32
}

pub fn high(v: isize) -> i32 {
    (v >> 16 & 0xFFFF) as i16 as i32
}

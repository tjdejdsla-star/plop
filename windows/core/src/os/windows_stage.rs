//! 진짜 화면으로 하는 시험의 소품: 맨 앞에 뜨는 색종이와 글 쓰는 칸.
use super::super::imp::wide;
use super::imp::Physical;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// 색종이의 색(COLORREF 는 파랑이 위다)과, 그림에서의 색
pub const RED: (u32, u32) = (0x0000_20e0, 0xe0_2000);
pub const BLUE: (u32, u32) = (0x00e0_4000, 0x00_40e0);

pub struct Stage {
    paper: HWND,
    pub edit: HWND,
}

// SAFETY: 창 번호는 다른 스레드에서 써도 되는 것만 부른다(글 묻기, 그리기, 닫으라는 말)
unsafe impl Send for Stage {}

/// 화면의 (40, 40)에 색종이 300x200, 그 아래 (40, 260)에 글칸 600x200.
pub fn open() -> Stage {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let _physical = Physical::new();
        let make = |class: &str, at: (i32, i32, i32, i32), more: u32| {
            let (class, empty) = (wide(class), wide(""));
            let style = WS_POPUP | WS_VISIBLE | more;
            // SAFETY: 이름들은 부르는 동안 살아 있다
            unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    class.as_ptr(),
                    empty.as_ptr(),
                    style,
                    at.0,
                    at.1,
                    at.2,
                    at.3,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                )
            }
        };
        let stage = Stage {
            paper: make("STATIC", (40, 40, 300, 200), 0),
            edit: make("EDIT", (40, 260, 600, 200), WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL) as u32),
        };
        // SAFETY: 방금 만든 창이고, 이 스레드가 창의 말을 받는다
        unsafe {
            UpdateWindow(stage.paper); // 처음 그리기를 미루면 칠한 색을 나중에 덮는다
            SetForegroundWindow(stage.edit);
            SetFocus(stage.edit);
            tell.send(stage).unwrap();
            let mut said = MSG::default();
            while GetMessageW(&mut said, null_mut(), 0, 0) > 0 {
                TranslateMessage(&said);
                DispatchMessageW(&said);
            }
        }
    });
    told.recv().unwrap()
}

impl Stage {
    pub fn paint(&self, color: u32) {
        // SAFETY: 손잡이와 붓은 쓰고 바로 돌려준다
        unsafe {
            let (dc, brush) = (GetDC(self.paper), CreateSolidBrush(color));
            FillRect(dc, &RECT { left: 0, top: 0, right: 300, bottom: 200 }, brush);
            DeleteObject(brush);
            ReleaseDC(self.paper, dc);
            GdiFlush();
        }
    }

    pub fn text(&self) -> String {
        let mut buf = [0u16; 1024];
        // SAFETY: 마련한 자리와 그 길이를 준다
        let n = unsafe { SendMessageW(self.edit, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize) };
        String::from_utf16_lossy(&buf[..n as usize])
    }

    /// 휠이 닿은 만큼 내려간 줄.
    pub fn line(&self) -> isize {
        const FIRST_LINE: u32 = 0x00CE;
        // SAFETY: 값을 묻기만 한다
        unsafe { SendMessageW(self.edit, FIRST_LINE, 0, 0) }
    }
}

/// 모니터들을 이은 그림에서 마우스가 있는 점.
pub fn mouse() -> (usize, usize) {
    let _physical = Physical::new();
    let mut at = POINT::default();
    // SAFETY: 구조체 하나를 채우게 하고, 번호로 값을 묻는다
    unsafe {
        GetCursorPos(&mut at);
        ((at.x - GetSystemMetrics(SM_XVIRTUALSCREEN)) as usize, (at.y - GetSystemMetrics(SM_YVIRTUALSCREEN)) as usize)
    }
}

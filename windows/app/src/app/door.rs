//! 다른 스레드에서 창 쪽(main 스레드)으로 말을 보내는 문.
use super::toast::Notice;
use std::collections::VecDeque;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_DOOR: u32 = WM_APP + 1;

pub enum Word {
    /// 창을 열고 그 자리로 간다("ask:12". "" 이면 열기만)
    Open(String),
    /// 한 줄 보내기 창
    Line,
    Notice(Notice),
    /// 다른 곳에서 답했거나 읽은 알림을 거둔다
    Clear(Vec<String>),
    /// 내 차례가 몇인가
    Turns(i64),
    /// 한 줄을 보낸 결과. 안 됐으면 까닭
    Sent(Result<(), String>),
    /// 트레이만 있으면 된다
    Rest,
    Quit,
}

pub struct Door {
    hwnd: isize,
    words: Mutex<VecDeque<Word>>,
}

impl Door {
    pub fn new(hwnd: HWND) -> Door {
        Door { hwnd: hwnd.0 as isize, words: Mutex::default() }
    }

    pub fn send(&self, word: Word) {
        self.words.lock().unwrap_or_else(|e| e.into_inner()).push_back(word);
        // SAFETY: 창이 이미 없으면 거절될 뿐이다
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_DOOR, WPARAM(0), LPARAM(0)) };
    }

    pub fn take(&self) -> Option<Word> {
        self.words.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }
}

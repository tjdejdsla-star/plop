//! 다른 스레드에서 창 쪽(main 스레드)으로 말을 보내는 문.
use super::toast::Notice;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, MutexGuard};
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
    /// 이 PC 의 화면을 보고 있는 폰들
    Watched(Vec<String>),
    /// 한 줄을 보낸 결과. 안 됐으면 까닭
    Sent(Result<(), String>),
    /// 창이 없다. 몸통만 남기고 쉰다
    Rest,
    Quit,
}

#[derive(Default)]
pub struct Door {
    /// 듣는 창. 아직 없으면 0
    hwnd: AtomicIsize,
    words: Mutex<VecDeque<Word>>,
}

impl Door {
    /// 이 창이 듣는다. 그사이 쌓인 말이 있으면 바로 알린다.
    pub fn open(&self, hwnd: HWND) {
        self.hwnd.store(hwnd.0 as isize, Ordering::Release);
        self.ring();
    }

    pub fn send(&self, word: Word) {
        self.words().push_back(word);
        self.ring();
    }

    pub fn take(&self) -> Option<Word> {
        self.words().pop_front()
    }

    fn ring(&self) {
        let hwnd = self.hwnd.load(Ordering::Acquire);
        if hwnd != 0 {
            // SAFETY: 창이 이미 없으면 거절될 뿐이다
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_DOOR, WPARAM(0), LPARAM(0)) };
        }
    }

    fn words(&self) -> MutexGuard<'_, VecDeque<Word>> {
        self.words.lock().unwrap_or_else(|e| e.into_inner())
    }
}

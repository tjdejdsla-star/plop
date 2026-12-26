//! 트레이. 왼쪽을 누르면 창, 오른쪽을 누르면 메뉴. 내 차례가 있으면 그림에 점이 붙는다.
use super::door::Word;
use super::spot::{Spot, HOME};
use super::win::Icon;
use super::{boot, say, win, ICON, ICON_TURN};
use plop_core::app::A;
use plop_core::{i18n, peers};
use std::cell::Cell;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 2;
const ID: u32 = 1;
/// 글자판으로 고름(shellapi.h 의 NIN_SELECT | NINF_KEY). 크레이트에 없다
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

#[derive(Default)]
pub struct Tray {
    hwnd: Cell<HWND>,
    turns: Cell<i64>,
    /// 한 줄 창을 부르는 단축키가 걸렸나
    pub hotkey: Cell<bool>,
}

impl Tray {
    /// 올린다. 작업 표시줄이 새로 떴을 때(탐색기가 다시 켜짐)도 부른다.
    pub fn put(&self, hwnd: HWND) {
        self.hwnd.set(hwnd);
        let icon = self.icon();
        let mut d = self.data(&icon);
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: 크기를 적은 구조체를 준다
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &d);
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }

    pub fn turns(&self, n: i64) {
        if self.turns.replace(n) != n {
            // SAFETY: 크기를 적은 구조체를 준다. 그림은 윈도우가 베껴 간다
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data(&self.icon())) };
        }
    }

    pub fn remove(&self) {
        // SAFETY: 크기를 적은 구조체를 준다
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(&self.icon())) };
    }

    fn icon(&self) -> Icon {
        // SAFETY: 우리 창의 배율을 묻는다
        let dpi = unsafe { GetDpiForWindow(self.hwnd.get()) }.max(96);
        Icon::load(if self.turns.get() > 0 { ICON_TURN } else { ICON }, true, dpi)
    }

    fn data(&self, icon: &Icon) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd.get(),
            uID: ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: icon.0,
            ..Default::default()
        };
        let tip = match self.turns.get() {
            0 => "plop".to_string(),
            n => format!("plop · {}", i18n::note(&format!("내 차례 {n}"))),
        };
        for (to, c) in d.szTip.iter_mut().zip(tip.encode_utf16()) {
            *to = c;
        }
        d
    }

    /// WM_TRAY 를 듣고 할 일을 고른다.
    pub fn heard(&self, w: WPARAM, l: LPARAM, core: &A) -> Option<Word> {
        match win::low(l.0) as u32 {
            NIN_SELECT | NIN_KEYSELECT => Some(Word::Open(String::new())),
            WM_CONTEXTMENU => self.menu((win::low(w.0 as isize), win::high(w.0 as isize)), core),
            _ => None,
        }
    }

    fn menu(&self, (x, y): (i32, i32), core: &A) -> Option<Word> {
        const OPEN: usize = 1;
        const LINE: usize = 2;
        const BOOT: usize = 3;
        const QUIT: usize = 4;
        const PLACE: usize = 10;
        let hwnd = self.hwnd.get();
        let boot = boot::on();
        let (far, shown) = (peers::names(core), peers::watch::shown(core));
        // SAFETY: 만든 메뉴를 쓰고 끝에서 버린다
        let picked = unsafe {
            let m = CreatePopupMenu().ok()?;
            let item = |flags, id, text: HSTRING| {
                let _ = AppendMenuW(m, flags, id, &text);
            };
            let gap = || {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            };
            let key = if self.hotkey.get() { "\tCtrl+Shift+Space" } else { "" };
            item(MF_STRING, OPEN, say("열기"));
            item(MF_STRING, LINE, HSTRING::from(i18n::note("한 줄 보내기") + key));
            gap();
            let tick = |on| MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
            if !far.is_empty() {
                item(tick(shown.is_none()), PLACE, say("이 PC"));
                for (i, name) in far.iter().enumerate() {
                    item(tick(shown.as_ref() == Some(name)), PLACE + 1 + i, HSTRING::from(name.replace('&', "&&")));
                }
                gap();
            }
            item(tick(boot), BOOT, say("PC 를 켤 때 함께 켜기"));
            gap();
            item(MF_STRING, QUIT, say("끝내기"));
            let _ = SetMenuDefaultItem(m, OPEN as u32, 0);
            let _ = SetForegroundWindow(hwnd); // 이래야 메뉴 밖을 누르면 닫힌다
            let picked = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY).0, x, y, hwnd, None);
            let _ = DestroyMenu(m);
            picked.0 as usize
        };
        match picked {
            OPEN => Some(Word::Open(String::new())),
            LINE => Some(Word::Line),
            BOOT => {
                if !boot::set(!boot) {
                    plop_core::note!("시작 프로그램 목록을 고치지 못했어요");
                }
                None
            }
            QUIT => Some(Word::Quit),
            PLACE => Some(Word::Open(HOME.into())),
            n if n > PLACE => far.get(n - PLACE - 1).map(|name| Word::Open(Spot::far(name, ""))),
            _ => None,
        }
    }
}

/// 메뉴도 윈도우의 어두움을 따르게 한다. 문서에 없는 함수(uxtheme 의 135 번)지만 탐색기가 쓰는 것이고, 없으면 밝은 메뉴로 남는다.
pub fn follow_dark() {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    const ALLOW: i32 = 1;
    // SAFETY: 윈도우 10 1903 부터 이 번호의 함수는 숫자 하나를 받고 앞의 값을 준다
    unsafe {
        let Ok(lib) = LoadLibraryExW(&HSTRING::from("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        if let Some(f) = GetProcAddress(lib, windows::core::PCSTR(135 as *const u8)) {
            let prefer: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            prefer(ALLOW);
        }
    }
}

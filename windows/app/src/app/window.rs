//! 큰 창. 웹 화면 하나를 가장자리까지 채운다. 닫으면 화면은 메모리에서 내려가고 몸통만 남는다.
use super::door::{Door, Word};
use super::look::Look;
use super::view::{Said, View};
use super::win::{self, Face, Icon, Place};
use super::{ICON, TITLE};
use plop_core::app::A;
use plop_core::util::{int, truthy};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

const PLACE: &str = "window_place";
const LOOK: &str = "window_look";
/// 처음 여는 크기와 가장 작은 크기(배율 100% 일 때)
const FIRST: (i32, i32) = (1180, 780);
const LEAST: (i32, i32) = (400, 480);

pub struct Window {
    core: A,
    door: Arc<Door>,
    me: Weak<Window>,
    hwnd: Cell<HWND>,
    view: RefCell<Option<Rc<View>>>,
    look: Cell<Look>,
    /// 제목 막대와 작업 막대의 그림. 창이 쓰는 동안 들고 있는다
    icons: RefCell<Vec<Icon>>,
    born: Instant,
}

impl Window {
    /// 창을 열고 그 자리(key)로 간다.
    pub fn open(core: &A, door: Arc<Door>, key: &str) -> windows::core::Result<Rc<Window>> {
        let look = Look::read(&core.store.get(LOOK)).unwrap_or_else(Look::system);
        let window = Rc::new_cyclic(|me| Window {
            core: core.clone(),
            door,
            me: me.clone(),
            hwnd: Cell::default(),
            view: RefCell::default(),
            look: Cell::new(look),
            icons: RefCell::default(),
            born: Instant::now(),
        });
        let any = Place { x: CW_USEDEFAULT, y: CW_USEDEFAULT, w: FIRST.0, h: FIRST.1 };
        let hwnd = win::make(w!("plop.window"), TITLE, (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, WINDOW_EX_STYLE(0)), any, window.clone())?;
        window.hwnd.set(hwnd);
        window.dress();
        window.place();
        win::front(hwnd);
        window.load(key);
        Ok(window)
    }

    /// 아직 열려 있나.
    pub fn alive(&self) -> bool {
        !self.hwnd.get().is_invalid()
    }

    /// 사람이 지금 보고 있나.
    pub fn watched(&self) -> bool {
        // SAFETY: 묻기만 한다
        self.alive() && unsafe { GetForegroundWindow() } == self.hwnd.get()
    }

    pub fn go(&self, key: &str) {
        win::front(self.hwnd.get());
        if let Some(v) = self.view.borrow().as_ref().filter(|_| !key.is_empty()) {
            v.go(key);
        }
    }

    pub fn close(&self) {
        if self.alive() {
            // SAFETY: 우리 창
            let _ = unsafe { DestroyWindow(self.hwnd.get()) };
        }
    }

    fn load(&self, key: &str) {
        let me = self.me.clone();
        let view = View::open(self.hwnd.get(), self.core.url(), key, self.look.get(), move |s| {
            if let Some(w) = me.upgrade() {
                w.heard(s)
            }
        });
        if self.alive() {
            *self.view.borrow_mut() = Some(view);
        }
    }

    fn heard(&self, s: Said) {
        let hwnd = self.hwnd.get();
        match s {
            Said::Ready(steps) => plop_core::note!("화면이 떴어요: {}ms({steps})", self.born.elapsed().as_millis()),
            Said::Look(look) if look != self.look.get() => {
                self.look.set(look);
                look.wear(hwnd);
                self.keep(LOOK, look.keep());
            }
            Said::Look(_) => {}
            // 부른 화면이 아직 말하는 중이라, 없애는 것은 다음 차례에 한다
            Said::Close => post(hwnd, WM_CLOSE),
            Said::Gone => post(hwnd, WM_AGAIN),
            Said::Broken(why) => {
                plop_core::note!("화면을 띄우지 못했어요: {why}");
                post(hwnd, WM_BROKEN);
            }
        }
    }

    /// 그림과 빛깔을 입힌다.
    fn dress(&self) {
        let hwnd = self.hwnd.get();
        // SAFETY: 우리 창. 그림은 icons 가 들고 있다
        let icons = unsafe {
            let dpi = GetDpiForWindow(hwnd);
            [(ICON_SMALL, true), (ICON_BIG, false)].map(|(which, small)| {
                let icon = Icon::load(ICON, small, dpi);
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(which as usize)), Some(LPARAM(icon.0 .0 as isize)));
                icon
            })
        };
        *self.icons.borrow_mut() = icons.into();
        self.look.get().wear(hwnd);
    }

    /// 지난번 자리에 둔다. 처음이면 화면 가운데에.
    fn place(&self) {
        let hwnd = self.hwnd.get();
        let was = self.core.store.get(PLACE);
        // SAFETY: 우리 창의 자리를 묻고 정한다
        unsafe {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(hwnd, &mut p);
            p.rcNormalPosition = remembered(&was).unwrap_or_else(|| middle(GetDpiForWindow(hwnd)));
            p.showCmd = SW_HIDE.0 as u32;
            let _ = SetWindowPlacement(hwnd, &p); // 화면 밖이면 윈도우가 안으로 들인다
            if truthy(&was["max"]) {
                let _ = ShowWindow(hwnd, SW_SHOWMAXIMIZED);
            }
        }
    }

    fn remember(&self) {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: 우리 창의 자리를 묻는다
        if unsafe { GetWindowPlacement(self.hwnd.get(), &mut p) }.is_ok() {
            let r = p.rcNormalPosition;
            let max = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || p.flags.contains(WPF_RESTORETOMAXIMIZED);
            self.keep(PLACE, json!({"x": r.left, "y": r.top, "w": r.right - r.left, "h": r.bottom - r.top, "max": max}));
        }
    }

    /// 저장소를 기다리느라 창이 멈추지 않게 다른 스레드에서 적는다.
    fn keep(&self, key: &'static str, value: Value) {
        let core = self.core.clone();
        self.core.rt.spawn_blocking(move || core.store.set(key, value));
    }

    /// 화면 부품(WebView2)이 없거나 망가졌다. 쓰던 브라우저로 열어 준다.
    fn without_view(&self) {
        let text = w!("화면을 띄우는 Microsoft Edge WebView2 를 찾지 못해 브라우저로 열어요.\nplop 설치 파일을 다시 실행하면 함께 깔려요.");
        self.close();
        // SAFETY: 글은 프로그램에 담겨 있다
        unsafe { MessageBoxW(None, text, w!("plop"), MB_OK | MB_ICONINFORMATION) };
        if let Err(e) = plop_core::os::open(&self.core.url()) {
            plop_core::note!("브라우저를 열지 못했어요: {e}");
        }
    }
}

/// 화면을 새로 띄운다
const WM_AGAIN: u32 = WM_APP + 1;
/// 화면을 띄울 수 없다
const WM_BROKEN: u32 = WM_APP + 2;

fn post(hwnd: HWND, msg: u32) {
    // SAFETY: 우리 창. 이미 없으면 거절될 뿐이다
    let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)) };
}

fn remembered(v: &Value) -> Option<RECT> {
    let (x, y, w, h) = (int(&v["x"]) as i32, int(&v["y"]) as i32, int(&v["w"]) as i32, int(&v["h"]) as i32);
    (w >= 200 && h >= 200).then_some(RECT { left: x, top: y, right: x + w, bottom: y + h })
}

fn middle(dpi: u32) -> RECT {
    let area = win::work_area(POINT::default());
    let (aw, ah) = (area.right - area.left, area.bottom - area.top);
    let (w, h) = (scale(FIRST.0, dpi).min(aw * 9 / 10), scale(FIRST.1, dpi).min(ah * 9 / 10));
    let (x, y) = (area.left + (aw - w) / 2, area.top + (ah - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn scale(v: i32, dpi: u32) -> i32 {
    v * dpi as i32 / 96
}

impl Face for Window {
    fn on(&self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let view = self.view.borrow().clone();
        let done = Some(LRESULT(0));
        match msg {
            WM_SIZE => {
                if let Some(v) = view {
                    v.show(w.0 != SIZE_MINIMIZED as usize);
                    v.fit(win::inside(hwnd));
                }
                done
            }
            WM_MOVE => {
                if let Some(v) = view {
                    v.moved();
                }
                None
            }
            WM_SETFOCUS => {
                if let Some(v) = view {
                    v.focus();
                }
                done
            }
            WM_ERASEBKGND => {
                self.look.get().fill(HDC(w.0 as *mut _), &win::inside(hwnd));
                Some(LRESULT(1))
            }
            WM_GETMINMAXINFO => {
                // SAFETY: 이 말에는 채울 구조체가 딸려 온다
                unsafe {
                    let dpi = GetDpiForWindow(hwnd);
                    (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: scale(LEAST.0, dpi), y: scale(LEAST.1, dpi) };
                }
                done
            }
            WM_DPICHANGED => {
                // SAFETY: 이 말에는 새 자리가 딸려 온다
                unsafe {
                    let r = *(l.0 as *const RECT);
                    let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.dress();
                done
            }
            WM_AGAIN => {
                if let Some(v) = self.view.take() {
                    v.close();
                }
                self.load("");
                done
            }
            WM_BROKEN => {
                self.without_view();
                done
            }
            WM_CLOSE => {
                self.close();
                done
            }
            WM_DESTROY => {
                self.remember();
                self.hwnd.set(HWND::default());
                if let Some(v) = self.view.take() {
                    v.close();
                }
                self.door.send(Word::Rest);
                done
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_place_is_not_used() {
        assert!(remembered(&Value::Null).is_none());
        assert!(remembered(&json!({"x": 10, "y": 10, "w": 0, "h": 900})).is_none());
        assert_eq!(remembered(&json!({"x": -5, "y": 10, "w": 900, "h": 600})), Some(RECT { left: -5, top: 10, right: 895, bottom: 610 }));
    }
}

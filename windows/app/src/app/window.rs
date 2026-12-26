//! 큰 창. 웹 화면 하나를 가장자리까지 채운다. 화면이 뜨기 앞에는 물방울이 맺혀 있다. 닫으면 화면은 메모리에서 내려가고 몸통만 남는다.
use super::bead::Bead;
use super::door::{Door, Word};
use super::drop::Seat;
use super::look::Look;
use super::spot::{self, At, Spot};
use super::strip::{self, Strip};
use super::view::{Said, View};
use super::win::{self, Face, Icon, Place};
use super::{say, toast, zoom, ICON, TITLE};
use plop_core::app::A;
use plop_core::peers::{screen, watch};
use plop_core::util::{int, truthy};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, GetDC, ReleaseDC, UpdateWindow, HDC, PAINTSTRUCT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

const PLACE: &str = "window_place";
const LOOK: &str = "window_look";
const ZOOM: &str = "window_zoom";
/// 홈의 물방울이 있던 자리
const DROP: &str = "window_drop";
/// 처음 여는 크기와 가장 작은 크기(배율 100% 일 때)
const FIRST: (i32, i32) = (1180, 780);
const LEAST: (i32, i32) = (400, 480);

pub struct Window {
    core: A,
    door: Arc<Door>,
    me: Weak<Window>,
    hwnd: Cell<HWND>,
    view: RefCell<Option<Rc<View>>>,
    /// 화면에 보이는 다른 컴퓨터의 이름. 이 PC 의 plop 이면 없다
    far: RefCell<Option<String>>,
    /// 다른 컴퓨터의 화면일 때만 있다
    strip: RefCell<Option<Strip>>,
    /// 화면이 뜨기를 기다리는 동안에만 있다
    bead: RefCell<Option<Bead>>,
    look: Cell<Look>,
    /// 제목 막대와 작업 표시줄의 그림. 창이 쓰는 동안 들고 있는다
    icons: RefCell<Vec<Icon>>,
}

impl Window {
    /// 창을 열고 그 자리(key, 적는 법은 spot.rs)로 간다.
    pub fn open(core: &A, door: Arc<Door>, key: &str) -> windows::core::Result<Rc<Window>> {
        let look = Look::read(&core.store.get(LOOK)).unwrap_or_else(Look::system);
        let window = Rc::new_cyclic(|me| Window {
            core: core.clone(),
            door,
            me: me.clone(),
            hwnd: Cell::default(),
            view: RefCell::default(),
            far: RefCell::default(),
            strip: RefCell::default(),
            bead: RefCell::default(),
            look: Cell::new(look),
            icons: RefCell::default(),
        });
        let any = Place { x: CW_USEDEFAULT, y: CW_USEDEFAULT, w: FIRST.0, h: FIRST.1 };
        let hwnd = win::make(w!("plop.window"), TITLE, (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, WINDOW_EX_STYLE(0)), any, window.clone())?;
        window.hwnd.set(hwnd);
        window.wait();
        window.dress();
        window.place();
        win::front(hwnd);
        // SAFETY: 우리 창. 브라우저를 부르는 동안 이 스레드가 잠깐 멈추므로 물방울을 먼저 그린다
        let _ = unsafe { UpdateWindow(hwnd) };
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

    /// 어느 컴퓨터의 plop 을 보고 있나. 이 PC 면 None.
    pub fn far(&self) -> Option<String> {
        self.far.borrow().clone()
    }

    pub fn go(&self, key: &str) {
        win::front(self.hwnd.get());
        if let (Some(v), Some(to)) = (self.view.borrow().as_ref(), self.address(&Spot::read(key))) {
            v.go(&to);
        }
    }

    /// 그 자리의 주소. 이미 그 화면이라 갈 것이 없으면 None.
    fn address(&self, spot: &Spot) -> Option<String> {
        let open = self.view.borrow().is_some();
        let name = match &spot.at {
            At::Far(name) => Some(name.clone()),
            At::Here => None,
            At::Same if open => self.far(),
            At::Same => watch::shown(&self.core),
        };
        let there = open && self.far() == name;
        if there && spot.key.is_empty() {
            return None;
        }
        let far = |name: String| if there { screen::home(&self.core, &name).map(|h| h + "/") } else { screen::open(&self.core, &name) };
        let home = name.and_then(|n| far(n).ok()).unwrap_or_else(|| self.core.url() + "/");
        Some(if spot.key.is_empty() { home } else { format!("{home}#open={}", spot.key) })
    }

    /// 다른 컴퓨터의 화면으로, 또는 이 PC 로 바뀌었다. 띠와 창의 이름을 맞추고, 알림을 낼 컴퓨터도 바꾼다.
    fn moved_to(&self, name: Option<String>) {
        let hwnd = self.hwnd.get();
        if self.far() != name {
            let strip = name.as_ref().and_then(|n| Strip::hang(hwnd, n).ok());
            let on = strip.is_some();
            drop(self.strip.replace(strip)); // 빌린 채로 단추를 없애면 창이 되불려 멈춘다
            strip::reframe(hwnd, on);
            let title = name.as_ref().map_or(TITLE.into(), |n| format!("{TITLE} · {n}"));
            // SAFETY: 우리 창. 글은 부르는 동안 살아 있다
            let _ = unsafe { SetWindowTextW(hwnd, &HSTRING::from(title)) };
            *self.far.borrow_mut() = name.clone();
            self.fit();
        }
        let (core, door) = (self.core.clone(), self.door.clone());
        self.core.rt.spawn_blocking(move || {
            watch::show(&core, name.as_deref());
            door.send(Word::Turns(toast::turns(&core)));
        });
    }

    /// 화면이 쓸 자리. 띠가 있으면 그 아래다.
    fn room(&self) -> RECT {
        let all = win::inside(self.hwnd.get());
        RECT { top: self.strip.borrow().as_ref().map_or(0, |s| s.room().bottom), ..all }
    }

    fn fit(&self) {
        if let Some(s) = self.strip.borrow().as_ref() {
            s.fit();
        }
        if let Some(v) = self.view.borrow().as_ref() {
            v.fit(self.room());
        }
    }

    pub fn close(&self) {
        if self.alive() {
            // SAFETY: 우리 창
            let _ = unsafe { DestroyWindow(self.hwnd.get()) };
        }
    }

    fn wait(&self) {
        *self.bead.borrow_mut() = Some(Bead::hang(self.hwnd.get(), self.core.store.get(DROP)));
    }

    /// 화면이 첫 그림을 그렸다. 홈이면 물방울을 화면의 것과 같은 자리에 맞춘 뒤 넘겨준다.
    fn drawn(&self, seat: Option<Seat>) {
        let Some(seat) = seat else { return self.reveal() };
        let room = self.room();
        // SAFETY: 묻기만 한다
        let scale = unsafe { GetDpiForWindow(self.hwnd.get()) } as f32 / 96.0;
        self.keep(DROP, seat.keep(((room.right - room.left) as f32, (room.bottom - room.top) as f32), scale));
        if self.bead.borrow().as_ref().is_none_or(|b| b.land(seat, room)) {
            self.reveal();
        }
    }

    /// 물방울을 걷고 화면을 드러낸다.
    fn reveal(&self) {
        let view = self.view.borrow().clone();
        if let Some((view, bead)) = view.and_then(|v| Some((v, self.bead.take()?))) {
            let steps = view.reveal(self.room());
            if self.watched() {
                view.focus(); // 글을 읽기 앞에 준 초점은 빈 화면에 갔다. 여기서 주어야 열자마자 쓸 수 있다
            }
            plop_core::note!("화면이 떴어요: {}ms({steps})", bead.age().as_millis());
        }
    }

    fn load(&self, key: &str) {
        let me = self.me.clone();
        let zoom = zoom::read(&self.core.store.get(ZOOM));
        let to = self.address(&Spot::read(key)).unwrap_or_default();
        let view = View::open(self.hwnd.get(), Some(&self.core), to, (self.look.get(), zoom), move |s| {
            if let Some(w) = me.upgrade() {
                w.heard(s)
            }
        });
        if self.alive() {
            *self.view.borrow_mut() = Some(view);
        }
    }

    fn unload(&self) {
        self.far.take(); // 새로 뜨는 화면은 열쇠부터 다시 받는다
        if let Some(v) = self.view.take() {
            v.close();
        }
    }

    /// 크기, 자리, 글자판 초점이 바뀐 것을 화면에도 전한다.
    fn tell_view(&self, msg: u32, w: WPARAM) {
        if msg == WM_SIZE {
            self.with_bead(Bead::again);
        }
        let Some(v) = self.view.borrow().clone() else { return };
        match msg {
            WM_SIZE => {
                v.show(w.0 != SIZE_MINIMIZED as usize);
                self.fit();
            }
            WM_MOVE => v.moved(),
            _ => v.focus(),
        }
    }

    fn heard(&self, s: Said) {
        let hwnd = self.hwnd.get();
        match s {
            Said::Loaded => self.with_bead(Bead::hurry),
            Said::Drawn(seat) => self.drawn(seat),
            Said::At(name) => self.moved_to(name),
            Said::Look(look) if look != self.look.get() => {
                self.look.set(look);
                look.wear(hwnd);
                self.with_bead(Bead::again);
                self.fit(); // 띠도 그 빛깔로 다시 그린다
                self.keep(LOOK, look.keep());
            }
            Said::Look(_) => {}
            Said::Zoom(z) => self.keep(ZOOM, json!(z)),
            // 부른 화면이 아직 말하는 중이라, 없애는 것은 다음 차례에 한다
            Said::Close => post(hwnd, WM_CLOSE),
            Said::Gone => post(hwnd, WM_AGAIN),
            Said::Broken(why) => {
                plop_core::note!("화면을 띄우지 못했어요: {why}");
                post(hwnd, WM_BROKEN);
            }
        }
    }

    fn paint(&self, hwnd: HWND) {
        let (look, strip) = (self.look.get(), self.strip.borrow());
        // SAFETY: 받은 자리에 그리고 돌려준다
        unsafe {
            if self.bead.borrow().is_some() {
                self.with_bead(|b| b.paint(look, self.room())); // 물방울은 그릴 자리를 스스로 받는다
                if let Some(s) = strip.as_ref() {
                    let dc = GetDC(Some(hwnd));
                    s.paint(dc, look);
                    ReleaseDC(Some(hwnd), dc);
                }
                return;
            }
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut p);
            if let Some(s) = strip.as_ref() {
                s.paint(dc, look);
            }
            let _ = EndPaint(hwnd, &p);
        }
    }

    fn with_bead(&self, f: impl FnOnce(&Bead)) {
        if let Some(b) = self.bead.borrow().as_ref() {
            f(b)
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
        let text = say("화면을 띄우는 Microsoft Edge WebView2 를 찾지 못해 브라우저로 열어요. plop 설치 파일을 다시 실행하면 함께 깔려요.");
        self.close();
        // SAFETY: 글은 닫을 때까지 살아 있다
        unsafe { MessageBoxW(None, &text, w!("plop"), MB_OK | MB_ICONINFORMATION) };
        let to = self.address(&Spot::read("")).unwrap_or_else(|| self.core.url());
        if let Err(e) = plop_core::os::open(&to) {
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
        let far = self.strip.try_borrow().is_ok_and(|s| s.is_some());
        if let Some(answer) = far.then(|| strip::frame(hwnd, msg, w, l)).flatten() {
            return Some(answer);
        }
        match msg {
            WM_SIZE | WM_MOVE | WM_SETFOCUS => self.tell_view(msg, w),
            WM_ERASEBKGND => {
                self.look.get().fill(HDC(w.0 as *mut _), &self.room()); // 제목 막대에 둔 것은 WM_PAINT 에서 그린다
                return Some(LRESULT(1));
            }
            WM_PAINT => self.paint(hwnd),
            WM_DRAWITEM => {
                if let Some(s) = self.strip.borrow().as_ref() {
                    s.draw(l, self.look.get());
                }
                return Some(LRESULT(1));
            }
            WM_COMMAND if self.strip.borrow().as_ref().is_some_and(|s| s.pressed(l)) => {
                if win::high(w.0 as isize) == BN_CLICKED as i32 {
                    self.go(spot::HOME);
                }
            }
            WM_TIMER => {
                let late = self.bead.borrow().as_ref().is_some_and(|b| b.beat(self.room()));
                if late {
                    self.reveal();
                }
            }
            WM_GETMINMAXINFO => {
                // SAFETY: 이 말에는 채울 구조체가 딸려 온다
                unsafe {
                    let dpi = GetDpiForWindow(hwnd);
                    (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: scale(LEAST.0, dpi), y: scale(LEAST.1, dpi) };
                }
            }
            WM_DPICHANGED => {
                // SAFETY: 이 말에는 새 자리가 딸려 온다
                unsafe {
                    let r = *(l.0 as *const RECT);
                    let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.dress();
                if let Some(s) = self.strip.borrow().as_ref() {
                    s.dress();
                }
            }
            WM_AGAIN => {
                self.unload();
                self.wait();
                self.load("");
            }
            WM_BROKEN => self.without_view(),
            WM_CLOSE => self.close(),
            WM_DESTROY => {
                self.remember();
                self.bead.take();
                self.strip.take();
                self.hwnd.set(HWND::default());
                self.unload();
                self.door.send(Word::Rest);
            }
            _ => return None,
        }
        Some(LRESULT(0))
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

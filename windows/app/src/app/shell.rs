//! 껍데기의 가운데. 보이지 않는 창 하나가 트레이, 단축키, 다른 스레드와 다른 plop 이 보낸 말을 듣고 나눠 준다.
use super::door::{Door, Word, WM_DOOR};
use super::line::Line;
use super::mark::Mark;
use super::toast::Notice;
use super::tray::{Tray, WM_TRAY};
use super::win::{self, Face, Place};
use super::window::Window;
use super::{once, toast};
use plop_core::app::A;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Shell {
    core: A,
    hwnd: Cell<HWND>,
    pub door: Arc<Door>,
    window: RefCell<Option<Rc<Window>>>,
    line: RefCell<Option<Rc<Line>>>,
    mark: RefCell<Option<Rc<Mark>>>,
    tray: Tray,
    /// 못 낸 알림. 조금 뒤에 다시 낸다
    late: RefCell<Vec<Notice>>,
    /// 작업 표시줄이 새로 떴다는 말의 번호
    taskbar: u32,
}

const REST: usize = 1;
const LATE: usize = 2;
/// 못 낸 알림을 다시 내 보는 사이(ms)와 한꺼번에 들고 있을 수. 넘치면 오래된 것을 버린다
const PAUSE: u32 = 3000;
const KEPT: usize = 8;

impl Shell {
    pub fn start(core: &A) -> windows::core::Result<Rc<Shell>> {
        // SAFETY: 이름만 준다
        let taskbar = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let s = Rc::new(Shell {
            core: core.clone(),
            hwnd: Cell::default(),
            door: Arc::default(),
            window: RefCell::default(),
            line: RefCell::default(),
            mark: RefCell::default(),
            tray: Tray::default(),
            late: RefCell::default(),
            taskbar,
        });
        let nowhere = Place { x: 0, y: 0, w: 0, h: 0 };
        let hwnd = win::make(once::CLASS, &once::name(), (WS_POPUP, WS_EX_TOOLWINDOW), nowhere, s.clone())?;
        s.hwnd.set(hwnd);
        s.door.open(hwnd);
        s.tray.put(hwnd);
        // 다른 프로그램이 이미 쓰는 단축키면 없이 지낸다. 트레이 메뉴에서도 할 수 있다
        // SAFETY: 우리 창에 단축키 하나를 건다
        let key = unsafe { RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE.0 as u32) };
        s.tray.hotkey.set(key.is_ok());
        if key.is_err() {
            plop_core::note!("Ctrl+Shift+Space 는 다른 프로그램이 쓰고 있어요");
        }
        Ok(s)
    }

    /// 창 안의 글자판 말을 먼저 본다(한 줄 창의 Enter 와 Esc).
    pub fn first(&self, m: &MSG) -> bool {
        self.quick().is_some_and(|l| l.key(m))
    }

    pub fn hear(&self, word: Word) {
        match word {
            Word::Open(key) => self.open(&key),
            Word::Line => self.line(),
            Word::Notice(n) => {
                // 보고 있는 창에 이미 보이는 것은 또 알리지 않는다
                if !self.window().is_some_and(|w| w.watched() && w.far() == n.place) {
                    self.notify(n);
                }
            }
            Word::Clear(ids) => {
                self.late.borrow_mut().retain(|n| !ids.contains(&n.id));
                toast::clear(&ids);
            }
            Word::Turns(n) => self.tray.turns(n),
            Word::Watched(names) => self.watched(&names),
            Word::Sent(r) => {
                if let Some(l) = self.quick() {
                    l.sent(r);
                }
            }
            Word::Rest => self.rest_later(),
            Word::Quit => self.quit(),
        }
    }

    // 빌린 채로 창을 부르면 그 창이 되부를 때 이 칸을 못 바꾼다. 그래서 꺼내는 일은 이 둘만 한다
    fn window(&self) -> Option<Rc<Window>> {
        self.window.borrow().clone().filter(|w| w.alive())
    }

    /// 한 줄 창.
    fn quick(&self) -> Option<Rc<Line>> {
        self.line.borrow().clone().filter(|l| l.alive())
    }

    fn open(&self, key: &str) {
        if let Some(w) = self.window() {
            return w.go(key);
        }
        match Window::open(&self.core, self.door.clone(), key) {
            Ok(w) => *self.window.borrow_mut() = Some(w),
            Err(e) => plop_core::note!("창을 열지 못했어요: {e}"),
        }
    }

    fn line(&self) {
        if let Some(l) = self.quick() {
            return l.front();
        }
        match Line::open(&self.core, self.door.clone()) {
            Ok(l) => *self.line.borrow_mut() = Some(l),
            Err(e) => plop_core::note!("한 줄 창을 열지 못했어요: {e}"),
        }
    }

    /// 아무도 보지 않으면 표시를 없앤다.
    fn watched(&self, names: &[String]) {
        let mark = self.mark.take().filter(|m| m.alive());
        if names.is_empty() {
            return mark.into_iter().for_each(|m| m.close());
        }
        match mark.map_or_else(|| Mark::open(&self.core), Ok) {
            Ok(m) => {
                m.show(names);
                *self.mark.borrow_mut() = Some(m);
            }
            Err(e) => plop_core::note!("화면을 보고 있다는 표시를 띄우지 못했어요: {e}"),
        }
    }

    fn notify(&self, n: Notice) {
        if toast::show(&n) {
            return;
        }
        let mut late = self.late.borrow_mut();
        late.push(n);
        let over = late.len().saturating_sub(KEPT);
        late.drain(..over);
        // SAFETY: 우리 창의 시계
        unsafe { SetTimer(Some(self.hwnd.get()), LATE, PAUSE, None) };
    }

    fn notify_again(&self) {
        // SAFETY: 우리 창의 시계를 멈춘다. 또 못 내면 notify 가 다시 건다
        let _ = unsafe { KillTimer(Some(self.hwnd.get()), LATE) };
        for n in self.late.take() {
            self.notify(n);
        }
    }

    /// 브라우저 프로그램이 다 내려간 뒤에 쉬러 간다.
    fn rest_later(&self) {
        // SAFETY: 우리 창의 시계
        unsafe { SetTimer(Some(self.hwnd.get()), REST, 4000, None) };
    }

    /// 창이 닫혀 있으면 화면을 띄우느라 쓴 메모리를 윈도우에 돌려준다.
    fn rest(&self) {
        // SAFETY: 우리 창의 시계를 멈추고, 이 프로그램이 안 쓰는 자리를 비운다
        unsafe {
            let _ = KillTimer(Some(self.hwnd.get()), REST);
            if self.window().is_some() {
                return;
            }
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn quit(&self) {
        if let Some(w) = self.window() {
            w.close();
        }
        if let Some(l) = self.quick() {
            l.close();
        }
        self.watched(&[]);
        self.tray.remove();
        // SAFETY: 우리 창
        let _ = unsafe { DestroyWindow(self.hwnd.get()) };
    }
}

impl Face for Shell {
    fn on(&self, _hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_DOOR => {
                while let Some(word) = self.door.take() {
                    self.hear(word);
                }
            }
            WM_TRAY => {
                if let Some(word) = self.tray.heard(w, l, &self.core) {
                    self.hear(word);
                }
            }
            WM_HOTKEY => match self.quick().filter(|l| l.shown()) {
                Some(l) => l.hide(),
                None => self.line(),
            },
            WM_COPYDATA => {
                let word = super::asked(&once::heard(l)?);
                self.door.send(word); // 보낸 쪽을 기다리게 하지 않는다
                return Some(LRESULT(1));
            }
            WM_TIMER if w.0 == REST => self.rest(),
            WM_TIMER if w.0 == LATE => self.notify_again(),
            // PC 를 끄거나 로그아웃한다. 돌려주면 곧 꺼지므로 여기서 마무리한다
            WM_ENDSESSION if w.0 != 0 => self.core.stop(),
            WM_DESTROY => {
                // SAFETY: 말 돌리기(win::run)를 끝낸다
                unsafe { PostQuitMessage(0) }
            }
            m if m == self.taskbar => self.tray.put(self.hwnd.get()),
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

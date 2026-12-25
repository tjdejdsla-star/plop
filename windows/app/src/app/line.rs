//! 한 줄 보내기. 어디서든 Ctrl+Shift+Space 로 뜨는 작은 창이다. 웹 화면을 띄우지 않으므로 누르자마자 뜬다.
//! Enter 로 보내고 Esc 로 닫는다. 다른 곳을 누르면 숨지만 쓰던 글은 남는다.
use super::door::{Door, Word};
use super::look::{rgb, set, Look};
use super::say;
use super::win::{self, Face, Place};
use super::window::scale;
use plop_core::app::A;
use plop_core::peers::{self, watch};
use plop_core::{i18n, talk};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Controls::{EM_REPLACESEL, EM_SETCUEBANNER};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetAsyncKeyState, GetLastInputInfo, SendInput, SetFocus, INPUT, INPUT_MOUSE, LASTINPUTINFO, VIRTUAL_KEY, VK_ESCAPE, VK_LBUTTON, VK_LWIN,
    VK_MENU, VK_RBUTTON, VK_RETURN, VK_RWIN, VK_SNAPSHOT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 배율 100% 일 때의 크기
const WIDE: i32 = 600;
const TALL: i32 = 56;
const EDGE: i32 = 16;
const LETTER: i32 = 15;
/// 아래에 한 줄 더 알릴 때 늘어나는 높이
const MORE: i32 = 28;
const HIDE: usize = 1;
const BACK: usize = 2;
/// 막 뜬 뒤 이만큼은, 누르지 않았는데 앞자리를 잃으면 되찾는다
const FRESH: Duration = Duration::from_millis(400);
/// 느린 PC 에서는 앞의 창이 이만큼까지 늦게 앞자리를 가져간다. 그때는 다른 곳에 아무 입력이 없었을 때만 되찾는다
const LATE: Duration = Duration::from_millis(1500);
/// 같은 글쇠라도 윈도우가 적은 때와 창이 받은 때는 조금 다르다(밀리초)
const NEAR: i32 = 100;
/// 다른 창으로 가려고 누르는 글쇠
const AWAY: [VIRTUAL_KEY; 4] = [VK_LWIN, VK_RWIN, VK_MENU, VK_SNAPSHOT];

pub struct Line {
    core: A,
    door: Arc<Door>,
    hwnd: Cell<HWND>,
    edit: Cell<HWND>,
    font: Cell<HFONT>,
    small: Cell<HFONT>,
    brush: Cell<HBRUSH>,
    look: Cell<Look>,
    since: Cell<Instant>,
    /// 앞자리를 잃어 되찾기 시작한 때
    lost: Cell<Instant>,
    /// 여기에 한 마지막 입력의 때(윈도우의 시계)
    heard: Cell<u32>,
    /// 뜨기 앞서 쓰던 창. 닫히면 그리로 돌아간다
    from: Cell<HWND>,
    /// 글 아래에 알리는 말(보내지 못한 까닭)
    say: RefCell<String>,
}

impl Line {
    pub fn open(core: &A, door: Arc<Door>) -> windows::core::Result<Rc<Line>> {
        let line = Rc::new(Line {
            core: core.clone(),
            door,
            hwnd: Cell::default(),
            edit: Cell::default(),
            font: Cell::default(),
            small: Cell::default(),
            brush: Cell::default(),
            look: Cell::new(Look::system()),
            since: Cell::new(Instant::now()),
            lost: Cell::new(Instant::now()),
            heard: Cell::default(),
            from: Cell::default(),
            say: RefCell::default(),
        });
        let nowhere = Place { x: 0, y: 0, w: 0, h: 0 };
        // 테두리(THICKFRAME)가 있어야 윈도우가 그림자를 드리운다. 테두리 자리는 WM_NCCALCSIZE 에서 없앤다
        let kind = (WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN, WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let hwnd = win::make(w!("plop.line"), "plop 한 줄 보내기", kind, nowhere, line.clone())?;
        line.hwnd.set(hwnd);
        // SAFETY: 우리 창 안에 글 칸 하나를 만든다. 글은 프로그램에 담겨 있다
        unsafe {
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            let edit = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), PCWSTR::null(), style, 0, 0, 0, 0, Some(hwnd), None, Some(win::instance()), None)?;
            let _ = SetWindowSubclass(edit, Some(pasted), 0, 0);
            line.edit.set(edit);
        }
        line.front();
        Ok(line)
    }

    pub fn alive(&self) -> bool {
        !self.hwnd.get().is_invalid()
    }

    /// 지금 떠 있나.
    pub fn shown(&self) -> bool {
        // SAFETY: 우리 창에 묻는다
        unsafe { IsWindowVisible(self.hwnd.get()) }.as_bool()
    }

    pub fn close(&self) {
        // SAFETY: 우리 창
        let _ = unsafe { DestroyWindow(self.hwnd.get()) };
    }

    /// 마우스가 있는 화면의 위쪽 가운데에 띄운다.
    pub fn front(&self) {
        let hwnd = self.hwnd.get();
        if !self.shown() {
            // SAFETY: 지금 앞에 있는 창을 묻는다
            self.from.set(unsafe { GetForegroundWindow() });
        }
        self.tell("");
        self.hint();
        self.look.set(Look::system());
        self.place();
        self.dress();
        self.since.set(Instant::now());
        self.heard.set(last_input());
        win::front(hwnd);
        // SAFETY: 우리 창과 글 칸
        unsafe {
            let _ = KillTimer(Some(hwnd), HIDE);
            let _ = EnableWindow(self.edit.get(), true);
            let _ = SetFocus(Some(self.edit.get()));
        }
    }

    /// 빈 칸에 누구에게 가는지 적는다. 창에서 다른 컴퓨터를 쓰고 있으면 그 컴퓨터다.
    fn hint(&self) {
        let hint = match watch::shown(&self.core) {
            Some(name) => HSTRING::from(i18n::note(&format!("{name} 의 plop 에게 한 줄 보내기"))),
            None => say("plop 에게 한 줄 보내기"),
        };
        // SAFETY: 우리 글 칸. 글은 윈도우가 베껴 간다
        unsafe { SendMessageW(self.edit.get(), EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.as_ptr() as isize))) };
    }

    fn place(&self) {
        let hwnd = self.hwnd.get();
        let mut at = POINT::default();
        // SAFETY: 우리 창의 자리를 정한다. 먼저 그 화면으로 옮겨야 그 화면의 배율을 안다
        unsafe {
            let _ = GetCursorPos(&mut at);
            let area = win::work_area(at);
            let _ = SetWindowPos(hwnd, None, area.left, area.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let dpi = GetDpiForWindow(hwnd);
            let (w, h) = (scale(WIDE, dpi).min(area.right - area.left), scale(TALL, dpi));
            let (x, y) = (area.left + (area.right - area.left - w) / 2, area.top + (area.bottom - area.top) / 4);
            let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// 글꼴과 빛깔. 배율과 밝음·어두움이 그사이 바뀌었을 수 있어 뜰 때마다 새로 입힌다.
    fn dress(&self) {
        let (hwnd, look) = (self.hwnd.get(), self.look.get());
        set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &(look.dark as i32));
        set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
        set(hwnd, DWMWA_BORDER_COLOR, &rgb(look.paper().edge()));
        // SAFETY: 새로 만든 것을 쓰고 앞의 것은 버린다
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            drop_old(self.font.replace(win::font(LETTER, dpi)).into());
            drop_old(self.small.replace(win::font(13, dpi)).into());
            drop_old(self.brush.replace(CreateSolidBrush(look.paper().color())).into());
            SendMessageW(self.edit.get(), WM_SETFONT, Some(WPARAM(self.font.get().0 as usize)), Some(LPARAM(1)));
            let (edge, tall, letter) = (scale(EDGE, dpi), scale(TALL, dpi), scale(LETTER + 8, dpi));
            let wide = win::inside(hwnd).right - edge * 2;
            let _ = SetWindowPos(self.edit.get(), None, edge, (tall - letter) / 2, wide, letter, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }

    /// 글자판 말을 먼저 본다. 여기서 끝난 것이면 true.
    pub fn key(&self, m: &MSG) -> bool {
        if matches!(m.message, WM_KEYDOWN | WM_KEYUP) && m.hwnd == self.edit.get() && !AWAY.contains(&VIRTUAL_KEY(m.wParam.0 as u16)) {
            self.heard.set(m.time);
        }
        if m.message != WM_KEYDOWN || m.hwnd != self.edit.get() || !self.alive() {
            return false;
        }
        match m.wParam.0 as u16 {
            k if k == VK_RETURN.0 => self.send(),
            k if k == VK_ESCAPE.0 => self.hide(),
            _ => return false,
        }
        true
    }

    /// 숨고, 쓰던 창으로 돌아간다. 윈도우에 맡기면 닫혀 있던 숨은 아이콘 창을 골라 되살리기도 한다.
    pub fn hide(&self) {
        let (hwnd, from) = (self.hwnd.get(), self.from.get());
        // SAFETY: 우리 창을 숨긴다. 쓰던 창은 그사이 없어졌을 수 있어 먼저 묻는다
        unsafe {
            // 앞자리는 갖고 있을 때만 내줄 수 있어 숨기 앞서 넘긴다
            if GetForegroundWindow() == hwnd && IsWindowVisible(from).as_bool() && !IsIconic(from).as_bool() && !win::hidden_icons(from) {
                let _ = SetForegroundWindow(from);
            }
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    /// 앞자리를 다른 창에 내줌. 다른 곳을 눌렀으면 숨는다.
    /// 메뉴나 앞의 창이 닫히며 윈도우가 늦게 앞자리를 돌려주는 때와 겹치면, 누르지도 않았는데 뜨자마자 사라지므로 되찾는다.
    fn left(&self) {
        // SAFETY: 단추가 눌려 있는지 묻고, 우리 창에 시계를 건다
        unsafe {
            let pressed = [VK_LBUTTON, VK_RBUTTON].iter().chain(&AWAY).any(|k| GetAsyncKeyState(k.0 as i32) < 0);
            let (age, still) = (self.since.get().elapsed(), last_input().wrapping_sub(self.heard.get()) as i32 <= NEAR);
            let stolen = age <= FRESH || age <= LATE && still || win::hidden_icons(GetForegroundWindow());
            if pressed || !stolen {
                if !pressed && age <= LATE {
                    plop_core::note!("한 줄 창이 뜬 지 {}ms 만에 앞자리를 내줌: {}", age.as_millis(), win::kind(GetForegroundWindow()));
                }
                self.hide();
            } else {
                self.lost.set(Instant::now());
                SetTimer(Some(self.hwnd.get()), BACK, 50, None);
            }
        }
    }

    /// 잠깐 동안 거듭 되찾아 보고, 그래도 안 되면 숨는다. 앞에 있지 않은 창은 다른 곳을 눌러도 닫히지 않는다.
    fn back(&self) {
        let hwnd = self.hwnd.get();
        // SAFETY: 우리 창과 글 칸
        unsafe {
            if self.shown() && GetForegroundWindow() != hwnd {
                // 윈도우는 마지막 입력을 받은 프로그램에만 앞자리를 준다. 움직임이 없는 마우스 입력이면 된다
                SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(hwnd);
                self.heard.set(last_input());
            }
            let mine = GetForegroundWindow() == hwnd;
            if self.shown() && !mine && self.lost.get().elapsed() < FRESH * 2 {
                return;
            }
            let _ = KillTimer(Some(hwnd), BACK);
            if mine {
                let _ = SetFocus(Some(self.edit.get()));
            } else if self.shown() {
                plop_core::note!("한 줄 창이 앞자리를 되찾지 못함: {}", win::kind(GetForegroundWindow()));
                self.hide();
            }
        }
    }

    fn text(&self) -> String {
        // SAFETY: 길이를 묻고 그만큼 마련한 자리에 받는다
        unsafe {
            let mut buf = vec![0u16; GetWindowTextLengthW(self.edit.get()) as usize + 1];
            let n = GetWindowTextW(self.edit.get(), &mut buf);
            String::from_utf16_lossy(&buf[..n as usize])
        }
    }

    fn send(&self) {
        let text = self.text().trim().to_string();
        if text.is_empty() {
            return;
        }
        // SAFETY: 우리 글 칸. 보내는 동안은 고치지 못하게
        let _ = unsafe { EnableWindow(self.edit.get(), false) };
        let (core, door) = (self.core.clone(), self.door.clone());
        self.core.rt.spawn_blocking(move || {
            let sent = match watch::shown(&core) {
                Some(name) => peers::hand(&core, &json!({"mac": name, "text": text, "from": "windows"})).map(|_| ()),
                None => talk::take(&core, talk::Line { text, src: "windows".into(), mode: "auto".into(), ..Default::default() }).map(|_| ()),
            };
            door.send(Word::Sent(sent.map_err(|e| e.msg)));
        });
    }

    /// 보낸 결과. 잘 갔으면 비우고 닫고, 아니면 글을 둔 채 까닭을 보인다.
    pub fn sent(&self, r: Result<(), String>) {
        let edit = self.edit.get();
        // SAFETY: 우리 글 칸과 창의 시계
        unsafe {
            let _ = EnableWindow(edit, true);
            match r {
                Ok(()) => {
                    let _ = SetWindowTextW(edit, PCWSTR::null());
                    self.tell(&i18n::note("보냈어요"));
                    SetTimer(Some(self.hwnd.get()), HIDE, 700, None);
                }
                Err(why) => {
                    self.tell(&i18n::note(&why));
                    let _ = SetFocus(Some(edit));
                }
            }
        }
    }

    /// 글 아래에 한 줄 알린다. "" 이면 그 줄을 없앤다.
    fn tell(&self, text: &str) {
        *self.say.borrow_mut() = text.into();
        let hwnd = self.hwnd.get();
        // SAFETY: 우리 창의 높이만 바꾼다
        unsafe {
            let tall = TALL + if text.is_empty() { 0 } else { MORE };
            let _ = SetWindowPos(hwnd, None, 0, 0, win::inside(hwnd).right, scale(tall, GetDpiForWindow(hwnd)), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }

    fn paint(&self, hwnd: HWND) {
        let look = self.look.get();
        let mut p = PAINTSTRUCT::default();
        // SAFETY: BeginPaint 로 받은 자리에 그리고 EndPaint 로 돌려준다
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            let dc = BeginPaint(hwnd, &mut p);
            let all = win::inside(hwnd);
            FillRect(dc, &all, self.brush.get());
            // 그림자를 꺼 둔 PC 에서도 흰 화면 위에서 테두리가 보이게
            let edge = CreateSolidBrush(rgb(look.paper().edge()));
            FrameRect(dc, &all, edge);
            let _ = DeleteObject(edge.into());
            let mut say: Vec<u16> = self.say.borrow().encode_utf16().collect();
            if !say.is_empty() {
                SelectObject(dc, self.small.get().into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, rgb(look.quiet()));
                let edge = scale(EDGE, dpi);
                let mut r = RECT { left: edge, top: scale(TALL - 6, dpi), right: all.right - edge, bottom: all.bottom };
                DrawTextW(dc, &mut say, &mut r, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            }
            let _ = EndPaint(hwnd, &p);
        }
    }
}

/// 글 칸이 듣는 말. 여러 줄을 붙여 넣으면 한 줄로 이어 넣는다: 한 줄짜리 글 칸은 첫 줄만 받고 나머지를 말없이 버린다.
///
/// SAFETY: 윈도우만 부른다.
unsafe extern "system" fn pasted(edit: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    let many = if msg == WM_PASTE { copied(edit).filter(|t| t.trim().lines().count() > 1) } else { None };
    match many {
        Some(text) => {
            let one = HSTRING::from(text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "));
            SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(one.as_ptr() as isize)))
        }
        None => DefSubclassProc(edit, msg, w, l),
    }
}

/// 복사해 둔 글.
unsafe fn copied(hwnd: HWND) -> Option<String> {
    OpenClipboard(Some(hwnd)).ok()?;
    let text = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
        let at = HGLOBAL(h.0);
        let p = GlobalLock(at) as *const u16;
        let text = (!p.is_null()).then(|| PCWSTR(p).to_string().ok()).flatten();
        let _ = GlobalUnlock(at);
        text
    });
    let _ = CloseClipboard();
    text
}

/// 이 PC 에 마지막으로 입력이 있던 때(윈도우의 시계).
fn last_input() -> u32 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: 크기를 적은 자리에 받는다
    let _ = unsafe { GetLastInputInfo(&mut last) };
    last.dwTime
}

pub unsafe fn drop_old(o: HGDIOBJ) {
    if !o.is_invalid() {
        let _ = DeleteObject(o);
    }
}

impl Face for Line {
    fn on(&self, hwnd: HWND, msg: u32, w: WPARAM, _l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => self.paint(hwnd),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCCALCSIZE if w.0 != 0 => {}                          // 창 모두를 안쪽으로 쓴다
            WM_NCHITTEST => return Some(LRESULT(HTCLIENT as isize)), // 끌어서 크기를 바꾸지 않는다
            // 앞자리를 잃거나 되찾을 때 윈도우가 옛날식 회색 테두리를 글 칸 둘레에 덧그린다. 그림자와 둥근 모서리는 이 말과 상관없이 남는다
            WM_NCPAINT => {}
            WM_NCACTIVATE => return Some(LRESULT(1)),
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let look = self.look.get();
                // SAFETY: 글 칸이 그릴 자리에 빛깔을 정한다
                unsafe {
                    let dc = HDC(w.0 as *mut _);
                    SetTextColor(dc, rgb(look.strong()));
                    SetBkColor(dc, look.paper().color());
                }
                return Some(LRESULT(self.brush.get().0 as isize));
            }
            WM_ACTIVATE if win::low(w.0 as isize) == WA_INACTIVE as i32 => self.left(),
            WM_TIMER if w.0 == BACK => self.back(),
            WM_TIMER if w.0 == HIDE => {
                // SAFETY: 우리 창의 시계
                let _ = unsafe { KillTimer(Some(hwnd), HIDE) };
                self.hide();
            }
            WM_CLOSE => self.hide(),
            WM_DESTROY => self.hwnd.set(HWND::default()),
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

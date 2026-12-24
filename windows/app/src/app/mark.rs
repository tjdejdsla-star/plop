//! 폰에서 이 PC 의 화면을 보는 동안 맨 위에 떠 있는 표시. plop 창이 닫혀 있어도 뜨고, 그 자리에서 끊는다.
//! 폰에도 그대로 보인다. 가리면 폰에서 보이지 않는 단추를 누르게 된다.
use super::door::{Door, Word};
use super::line::{drop_old, font, paper, rim};
use super::look::{rgb, set, Look};
use super::say;
use super::win::{self, Face, Place};
use super::window::scale;
use plop_core::app::A;
use plop_core::{i18n, macview};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// 배율 100% 일 때의 크기
const TALL: i32 = 44;
const EDGE: i32 = 16;
const LETTER: i32 = 13;
const BUTTON: (i32, i32) = (56, 28);
/// 작업 표시줄과의 틈
const LIFT: i32 = 12;
/// 이름이 길어도 화면을 가로지르지 않게
const WIDEST: i32 = 420;

pub struct Mark {
    core: A,
    hwnd: Cell<HWND>,
    cut: Cell<HWND>,
    font: Cell<HFONT>,
    look: Cell<Look>,
    text: RefCell<String>,
}

/// 보고 있는 폰이 달라질 때마다 창 쪽에 알린다.
pub fn hook(core: &A, door: Arc<Door>) {
    macview::follow(core, move |names| door.send(Word::Watched(names)));
}

impl Mark {
    pub fn open(core: &A) -> windows::core::Result<Rc<Mark>> {
        let mark = Rc::new(Mark {
            core: core.clone(),
            hwnd: Cell::default(),
            cut: Cell::default(),
            font: Cell::default(),
            look: Cell::new(Look::system()),
            text: RefCell::default(),
        });
        // 하던 일의 글쇠를 빼앗지 않게 눌러도 앞으로 나오지 않는다
        let kind = (WS_POPUP | WS_CLIPCHILDREN, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let hwnd = win::make(w!("plop.mark"), "plop", kind, Place { x: 0, y: 0, w: 0, h: 0 }, mark.clone())?;
        mark.hwnd.set(hwnd);
        // SAFETY: 우리 창 안에 단추 하나를 만든다
        unsafe {
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32);
            let cut = CreateWindowExW(WINDOW_EX_STYLE(0), w!("BUTTON"), &say("끊기"), style, 0, 0, 0, 0, Some(hwnd), None, Some(win::instance()), None)?;
            mark.cut.set(cut);
        }
        set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
        Ok(mark)
    }

    pub fn alive(&self) -> bool {
        !self.hwnd.get().is_invalid()
    }

    pub fn close(&self) {
        // SAFETY: 우리 창
        let _ = unsafe { DestroyWindow(self.hwnd.get()) };
    }

    /// 이미 떠 있으면 글만 바꾼다. 사람이 옮겨 둔 자리는 그대로다.
    pub fn show(&self, names: &[String]) {
        let hwnd = self.hwnd.get();
        let mut names = names.to_vec();
        names.dedup();
        let text = format!("{} · {}", names.join(", "), i18n::note("이 PC 화면을 보는 중"));
        // SAFETY: 우리 창에 묻고 이름을 적는다. 이름은 화면을 읽어 주는 도구가 읽는다
        let shown = unsafe {
            let _ = SetWindowTextW(hwnd, &windows::core::HSTRING::from(text.as_str()));
            IsWindowVisible(hwnd).as_bool()
        };
        *self.text.borrow_mut() = text;
        self.look.set(Look::system());
        set(hwnd, DWMWA_BORDER_COLOR, &rgb(rim(self.look.get())));
        if !shown {
            // SAFETY: 먼저 그 화면으로 옮겨야 그 화면의 배율을 안다
            unsafe {
                let area = win::work_area(POINT::default());
                let _ = SetWindowPos(hwnd, None, area.left, area.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        self.fit(shown);
        // SAFETY: 우리 창
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    }

    /// 글에 맞춰 크기를 정한다. 처음이면 주 모니터의 아래 가운데에 놓는다.
    fn fit(&self, stay: bool) {
        let hwnd = self.hwnd.get();
        // SAFETY: 새로 만든 글꼴로 바꾸고 앞의 것은 버린다. 나머지는 우리 창과 단추의 자리다
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            drop_old(self.font.replace(font(LETTER, dpi)).into());
            let (edge, gap) = (scale(EDGE, dpi), scale(8, dpi));
            let (cut_w, cut_h, h) = (scale(BUTTON.0, dpi), scale(BUTTON.1, dpi), scale(TALL, dpi));
            let w = (self.measure() + 1).min(scale(WIDEST, dpi)) + edge * 2 + cut_w + gap;
            let area = win::work_area(POINT::default());
            let (x, y) = (area.left + (area.right - area.left - w) / 2, area.bottom - h - scale(LIFT, dpi));
            let keep = if stay { SWP_NOMOVE } else { SET_WINDOW_POS_FLAGS(0) };
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, keep | SWP_NOACTIVATE);
            let _ = SetWindowPos(self.cut.get(), None, w - gap - cut_w, (h - cut_h) / 2, cut_w, cut_h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }

    fn measure(&self) -> i32 {
        let text: Vec<u16> = self.text.borrow().encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: 빌린 자리에서 재고 바로 돌려준다
        unsafe {
            let dc = GetDC(Some(self.hwnd.get()));
            SelectObject(dc, self.font.get().into());
            let _ = GetTextExtentPoint32W(dc, &text, &mut size);
            ReleaseDC(Some(self.hwnd.get()), dc);
        }
        size.cx
    }

    fn paint(&self, hwnd: HWND) {
        let look = self.look.get();
        let mut p = PAINTSTRUCT::default();
        let mut cut = RECT::default();
        // SAFETY: BeginPaint 로 받은 자리에 그리고 EndPaint 로 돌려준다
        unsafe {
            let _ = GetClientRect(self.cut.get(), &mut cut);
            let dc = BeginPaint(hwnd, &mut p);
            let (all, edge) = (win::inside(hwnd), scale(EDGE, GetDpiForWindow(hwnd)));
            Look { back: paper(look), ..look }.fill(dc, &all);
            let words = RECT { left: edge, right: all.right - cut.right - edge, ..all };
            self.write(dc, &self.text.borrow(), words, DT_LEFT);
            let _ = EndPaint(hwnd, &p);
        }
    }

    unsafe fn write(&self, dc: HDC, text: &str, mut at: RECT, side: DRAW_TEXT_FORMAT) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        SelectObject(dc, self.font.get().into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, rgb(if self.look.get().dark { (0xEC, 0xEC, 0xEC) } else { (0x1A, 0x1A, 0x1A) }));
        DrawTextW(dc, &mut text, &mut at, side | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
    }

    /// 끊기 단추. 누르는 동안은 한 단계 짙다.
    unsafe fn button(&self, d: &DRAWITEMSTRUCT) {
        let look = self.look.get();
        let down = d.itemState.0 & ODS_SELECTED.0 != 0;
        let back = match (look.dark, down) {
            (true, false) => (0x33, 0x33, 0x33),
            (true, true) => (0x48, 0x48, 0x48),
            (false, false) => (0xEE, 0xEE, 0xEE),
            (false, true) => (0xDC, 0xDC, 0xDC),
        };
        Look { back: paper(look), ..look }.fill(d.hDC, &d.rcItem);
        let (brush, round) = (CreateSolidBrush(rgb(back)), scale(12, GetDpiForWindow(d.hwndItem)));
        let was = (SelectObject(d.hDC, brush.into()), SelectObject(d.hDC, GetStockObject(NULL_PEN)));
        let r = d.rcItem;
        let _ = RoundRect(d.hDC, r.left, r.top, r.right + 1, r.bottom + 1, round, round);
        SelectObject(d.hDC, was.0);
        SelectObject(d.hDC, was.1);
        let _ = DeleteObject(brush.into());
        self.write(d.hDC, &i18n::note("끊기"), r, DT_CENTER);
    }
}

impl Face for Mark {
    fn on(&self, hwnd: HWND, msg: u32, _w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => self.paint(hwnd),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(LRESULT(HTCAPTION as isize)), // 단추 밖은 어디든 잡아 옮긴다
            WM_DRAWITEM => {
                // SAFETY: 이 말에는 그릴 자리를 적은 구조체가 함께 온다
                unsafe { self.button(&*(l.0 as *const DRAWITEMSTRUCT)) };
                return Some(LRESULT(1));
            }
            WM_COMMAND => {
                let core = self.core.clone();
                self.core.rt.spawn_blocking(move || macview::cut(&core));
            }
            WM_DPICHANGED => self.fit(true),
            // 모니터가 바뀌어 화면 밖에 남지 않게 제자리로
            WM_DISPLAYCHANGE => self.fit(false),
            WM_DESTROY => {
                self.hwnd.set(HWND::default());
                // SAFETY: 우리가 만든 글꼴
                unsafe { drop_old(self.font.take().into()) };
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

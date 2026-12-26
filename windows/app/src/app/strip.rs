//! 다른 컴퓨터의 plop 을 쓰는 동안 제목 막대에 두는 것: 어느 컴퓨터인지와, 이 PC 로 돌아오는 단추.
//! 그 화면은 그 컴퓨터가 보낸 것이라, 돌아오는 길은 화면 밖에 두어야 닿지 않을 때도 남는다.
//! 제목 막대까지 창 안으로 넓혀(WM_NCCALCSIZE) 그 자리에 그린다. 접기·키우기·닫기 단추는 그대로 윈도우가 그린다.
use super::look::{rgb, Look};
use super::say;
use super::win;
use super::window::scale;
use plop_core::i18n;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmDefWindowProc, DwmExtendFrameIntoClientArea, DwmGetWindowAttribute, DWMWA_CAPTION_BUTTON_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 배율 100% 일 때의 크기
const EDGE: i32 = 16;
const GAP: i32 = 10;
const LETTER: i32 = 13;
const KEY_TALL: i32 = 24;
/// 윈도우가 답하지 않을 때 창 단추 셋의 너비로 치는 것
const BUTTONS: i32 = 138;

pub struct Strip {
    window: HWND,
    key: HWND,
    name: String,
    font: Cell<HFONT>,
}

impl Strip {
    pub fn hang(window: HWND, name: &str) -> windows::core::Result<Strip> {
        // SAFETY: 우리 창 안에 단추 하나를 만든다. 글은 부르는 동안 살아 있다
        unsafe {
            let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
            let key = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                &say("이 PC 로 돌아가기"),
                style,
                0,
                0,
                0,
                0,
                Some(window),
                None,
                Some(win::instance()),
                None,
            )?;
            let _ = BufferedPaintInit();
            let s = Strip { window, key, name: name.into(), font: Cell::default() };
            s.dress();
            Ok(s)
        }
    }

    /// 제목 막대의 자리.
    pub fn room(&self) -> RECT {
        let all = win::inside(self.window);
        RECT { bottom: bar(self.window).min(all.bottom), ..all }
    }

    /// 글꼴을 배율에 맞추고 단추를 제자리에 둔다.
    pub fn dress(&self) {
        // SAFETY: 우리 창과 단추. 앞의 글꼴은 새것을 입힌 뒤에 버린다
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let old = self.font.replace(win::font(LETTER, dpi));
            SendMessageW(self.key, WM_SETFONT, Some(WPARAM(self.font.get().0 as usize)), Some(LPARAM(0)));
            let _ = DeleteObject(old.into());
        }
        self.fit();
    }

    /// 이름 바로 옆에 단추를 둔다. 창 단추 곁에 두면 접으려다 잘못 누른다.
    pub fn fit(&self) {
        let room = self.room();
        // SAFETY: 우리 창과 단추. 글의 너비를 재고 자리를 정한다
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let _ = DwmExtendFrameIntoClientArea(self.window, &MARGINS { cyTopHeight: room.bottom, ..Default::default() });
            let (wide, tall) = (self.width(&words(self.key)) + scale(22, dpi), scale(KEY_TALL, dpi).min(room.bottom - 2));
            let name = self.name_room(wide, dpi);
            let _ = SetWindowPos(self.key, None, name.right + scale(GAP, dpi), (room.bottom - tall) / 2, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.window), Some(&room), false);
            let _ = InvalidateRect(Some(self.key), None, false);
        }
    }

    /// 이름이 쓸 자리. 좁은 창에서는 단추(key 만큼 넓다)가 들어갈 만큼 이름을 줄인다.
    unsafe fn name_room(&self, key: i32, dpi: u32) -> RECT {
        let room = self.room();
        let left = scale(EDGE, dpi);
        let most = buttons(self.window).0 - key - scale(GAP, dpi) * 2;
        RECT { left, right: (left + self.width(&self.title())).min(most).max(left), ..room }
    }

    fn title(&self) -> Vec<u16> {
        i18n::note(&format!("{} 의 plop", self.name)).encode_utf16().collect()
    }

    unsafe fn width(&self, text: &[u16]) -> i32 {
        let dc = GetDC(Some(self.window));
        let was = SelectObject(dc, self.font.get().into());
        let mut size = Default::default();
        let _ = GetTextExtentPoint32W(dc, text, &mut size);
        SelectObject(dc, was);
        ReleaseDC(Some(self.window), dc);
        size.cx
    }

    /// 단추가 눌렸나(WM_COMMAND 가 준 손잡이).
    pub fn pressed(&self, l: LPARAM) -> bool {
        l.0 == self.key.0 as isize
    }

    pub fn paint(&self, dc: HDC, look: Look) {
        let room = self.room();
        // SAFETY: 받은 자리에 글을 그린다. 창 단추가 놓일 자리는 검게 비워 두어야 윈도우가 그린 것이 비친다
        unsafe {
            let ours = RECT { right: buttons(self.window).0, ..room };
            FillRect(dc, &RECT { left: ours.right, ..room }, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            let mut key = RECT::default();
            let _ = GetClientRect(self.key, &mut key);
            let name = self.name_room(key.right, GetDpiForWindow(self.window));
            solid(dc, &ours, |dc| {
                look.fill(dc, &ours);
                self.write(dc, &mut self.title(), name, look.text(), DT_LEFT | DT_END_ELLIPSIS);
            });
        }
    }

    unsafe fn write(&self, dc: HDC, text: &mut [u16], mut r: RECT, ink: (u8, u8, u8), how: DRAW_TEXT_FORMAT) {
        let was = SelectObject(dc, self.font.get().into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, rgb(ink));
        DrawTextW(dc, text, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, was);
    }

    /// 단추를 그린다(WM_DRAWITEM). 옅은 회색 알약이고, 누르고 있으면 짙어지고, 글자판으로 왔으면 테두리가 짙다.
    pub fn draw(&self, l: LPARAM, look: Look) {
        // SAFETY: 이 말에는 그릴 것이 적힌 구조체가 딸려 온다. 만든 붓은 바로 버린다
        unsafe {
            let d = &*(l.0 as *const DRAWITEMSTRUCT);
            if d.hwndItem != self.key {
                return;
            }
            let on = |s| d.itemState.0 & s != 0;
            let lit = on(ODS_FOCUS.0) && !on(ODS_NOFOCUSRECT.0);
            let fill = if on(ODS_SELECTED.0) { look.edge() } else { look.face() };
            solid(d.hDC, &d.rcItem, |dc| {
                look.fill(dc, &d.rcItem);
                let (face, edge) = (CreateSolidBrush(rgb(fill)), CreatePen(PS_SOLID, 1, rgb(if lit { look.strong() } else { fill })));
                let (brush, pen) = (SelectObject(dc, face.into()), SelectObject(dc, edge.into()));
                let r = d.rcItem;
                let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, r.bottom - r.top, r.bottom - r.top);
                SelectObject(dc, brush);
                SelectObject(dc, pen);
                let _ = DeleteObject(face.into());
                let _ = DeleteObject(edge.into());
                self.write(dc, &mut words(self.key), r, look.strong(), DT_CENTER);
            });
        }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        // SAFETY: 우리가 만든 단추와 글꼴. 창이 먼저 없어졌으면 단추는 이미 없다
        unsafe {
            let _ = DestroyWindow(self.key);
            let _ = DeleteObject(self.font.get().into());
            let _ = BufferedPaintUnInit();
        }
    }
}

/// 띠가 생기거나 없어졌다. 제목 막대를 창 안으로 넣거나 윈도우에 돌려준다.
pub fn reframe(window: HWND, on: bool) {
    // SAFETY: 우리 창. 자리와 크기는 그대로 두고 틀만 다시 재게 한다
    unsafe {
        if !on {
            let _ = DwmExtendFrameIntoClientArea(window, &MARGINS::default());
        }
        let _ = SetWindowPos(window, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// 띠가 있는 동안 창의 틀에 관한 말을 먼저 듣는다. 듣는 사이에 창이 닫힐 수 있어 띠를 빌리지 않는다.
pub fn frame(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    // SAFETY: 받은 말을 그대로 넘긴다. WM_NCCALCSIZE 에는 고쳐 적을 구조체가 딸려 온다
    unsafe {
        if msg == WM_NCCALCSIZE && w.0 != 0 {
            let room = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
            let top = room.top;
            DefWindowProcW(window, msg, w, l);
            room.top = top + if IsZoomed(window).as_bool() { border(window) } else { 0 }; // 가득 채운 창은 틀만큼 화면 밖으로 나가 있다
            return Some(LRESULT(0));
        }
        let mut answer = LRESULT(0);
        if DwmDefWindowProc(window, msg, w, l, &mut answer).as_bool() {
            return Some(answer); // 창 단추 위
        }
        if matches!(msg, WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP) {
            return press(window, msg, w.0 as u32);
        }
        if msg != WM_NCHITTEST {
            return None;
        }
        let was = DefWindowProcW(window, msg, w, l);
        let mut at = POINT { x: win::low(l.0), y: win::high(l.0) };
        let _ = ScreenToClient(window, &mut at);
        let part = match at.y {
            _ if was.0 != HTCLIENT as isize => return Some(was),
            y if y < border(window) && !IsZoomed(window).as_bool() => HTTOP,
            y if y < bar(window) => button(window, at.x).unwrap_or(HTCAPTION), // 끌어 옮기기, 두 번 눌러 키우기
            _ => HTCLIENT,
        };
        Some(LRESULT(part as isize))
    }
}

/// 창 단추를 눌렀다 떼면 그 일을 한다. 단추 자리가 이제 창 안이라, 윈도우에 맡기면 가득 채운 창에서 눌러도 그대로다.
fn press(window: HWND, msg: u32, part: u32) -> Option<LRESULT> {
    static HELD: AtomicU32 = AtomicU32::new(0);
    if msg != WM_NCLBUTTONUP {
        HELD.store(part, Relaxed);
    }
    // SAFETY: 우리 창에 묻고, 우리 창에 말을 하나 남긴다
    let order = match part {
        HTMINBUTTON => SC_MINIMIZE,
        HTMAXBUTTON if unsafe { IsZoomed(window).as_bool() } => SC_RESTORE,
        HTMAXBUTTON => SC_MAXIMIZE,
        HTCLOSE => SC_CLOSE,
        _ => return None,
    };
    if msg == WM_NCLBUTTONUP && HELD.swap(0, Relaxed) == part {
        // SAFETY: 위와 같다
        let _ = unsafe { PostMessageW(Some(window), WM_SYSCOMMAND, WPARAM(order as usize), LPARAM(0)) };
    }
    Some(LRESULT(0))
}

/// 제목 막대의 그 자리(창 안에서 잰 x)에 있는 창 단추.
unsafe fn button(window: HWND, x: i32) -> Option<u32> {
    let (left, right) = buttons(window);
    let nth = (x >= left && x < right).then(|| (x - left) * 3 / (right - left))?;
    [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].get(nth as usize).copied()
}

/// 제목 막대의 높이.
fn bar(window: HWND) -> i32 {
    // SAFETY: 우리 창에 묻는다
    unsafe { GetSystemMetricsForDpi(SM_CYCAPTION, GetDpiForWindow(window)) + if IsZoomed(window).as_bool() { 0 } else { border(window) } }
}

/// 크기를 바꾸려 잡는 틀의 두께.
fn border(window: HWND) -> i32 {
    // SAFETY: 우리 창에 묻는다
    unsafe {
        let dpi = GetDpiForWindow(window);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

/// 창 단추 셋이 시작하고 끝나는 자리(창 안에서 잰 x).
unsafe fn buttons(window: HWND) -> (i32, i32) {
    let (mut r, mut all, mut zero) = (RECT::default(), RECT::default(), POINT::default());
    let got = DwmGetWindowAttribute(window, DWMWA_CAPTION_BUTTON_BOUNDS, std::ptr::from_mut(&mut r).cast(), size_of::<RECT>() as u32);
    let _ = GetWindowRect(window, &mut all);
    let _ = ClientToScreen(window, &mut zero);
    match got {
        Ok(()) if r.right > r.left => (r.left - (zero.x - all.left), r.right - (zero.x - all.left)),
        _ => (win::inside(window).right - scale(BUTTONS, GetDpiForWindow(window)), win::inside(window).right),
    }
}

/// 제목 막대에서는 그냥 그리면 윈도우가 그린 바탕에 비쳐 섞인다. 따로 그려 비치지 않게 한 뒤 옮긴다.
unsafe fn solid(dc: HDC, r: &RECT, draw: impl Fn(HDC)) {
    let mut to = HDC::default();
    let kept = BeginBufferedPaint(dc, r, BPBF_TOPDOWNDIB, None, &mut to);
    if kept == 0 {
        return draw(dc);
    }
    draw(to);
    let _ = BufferedPaintSetAlpha(kept, None, 255);
    let _ = EndBufferedPaint(kept, true);
}

/// 단추에 적힌 글.
unsafe fn words(key: HWND) -> Vec<u16> {
    let mut buf = [0u16; 128];
    let n = GetWindowTextW(key, &mut buf);
    buf[..n as usize].to_vec()
}

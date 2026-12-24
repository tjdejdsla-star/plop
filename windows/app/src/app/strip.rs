//! 다른 컴퓨터의 plop 을 쓰는 동안 창 맨 위에 있는 띠: 어느 컴퓨터인지와, 이 PC 로 돌아오는 단추.
//! 그 화면은 그 컴퓨터가 보낸 것이라, 돌아오는 길은 화면 밖에 두어야 닿지 않을 때도 남는다.
use super::look::{rgb, Look};
use super::say;
use super::win;
use super::window::scale;
use plop_core::i18n;
use std::cell::Cell;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// 배율 100% 일 때의 크기
const TALL: i32 = 36;
const EDGE: i32 = 14;
const LETTER: i32 = 13;
const KEY_TALL: i32 = 26;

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
            let s = Strip { window, key, name: name.into(), font: Cell::default() };
            s.dress();
            Ok(s)
        }
    }

    /// 띠가 차지하는 자리.
    pub fn room(&self) -> RECT {
        let all = win::inside(self.window);
        // SAFETY: 우리 창에 묻는다
        RECT { bottom: scale(TALL, unsafe { GetDpiForWindow(self.window) }).min(all.bottom), ..all }
    }

    /// 글꼴을 배율에 맞추고 단추를 오른쪽 끝에 둔다.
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

    pub fn fit(&self) {
        let room = self.room();
        // SAFETY: 우리 창과 단추. 글의 너비를 재고 자리를 정한다
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let (wide, tall) = (self.width(&words(self.key)) + scale(24, dpi), scale(KEY_TALL, dpi));
            let x = room.right - wide - scale(EDGE - 6, dpi);
            let _ = SetWindowPos(self.key, None, x, (room.bottom - tall) / 2, wide, tall, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.window), Some(&room), false);
            let _ = InvalidateRect(Some(self.key), None, false);
        }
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
        look.fill(dc, &room);
        // SAFETY: 받은 자리에 글과 선을 그린다
        unsafe {
            let edge = scale(EDGE, GetDpiForWindow(self.window));
            let mut key = RECT::default();
            let _ = GetWindowRect(self.key, &mut key);
            let line = CreateSolidBrush(rgb(rim(look)));
            FillRect(dc, &RECT { top: room.bottom - 1, ..room }, line);
            let _ = DeleteObject(line.into());
            let mut text: Vec<u16> = i18n::note(&format!("{} 의 plop", self.name)).encode_utf16().collect();
            let right = room.right - (key.right - key.left) - edge * 2;
            self.write(dc, &mut text, RECT { left: edge, right, ..room }, look, DT_LEFT | DT_END_ELLIPSIS);
        }
    }

    unsafe fn write(&self, dc: HDC, text: &mut [u16], mut r: RECT, look: Look, how: DRAW_TEXT_FORMAT) {
        let was = SelectObject(dc, self.font.get().into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, rgb(ink(look)));
        DrawTextW(dc, text, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, was);
    }

    /// 단추를 그린다(WM_DRAWITEM). 누르고 있으면 짙어지고, 글자판으로 왔으면 테두리가 짙다.
    pub fn draw(&self, l: LPARAM, look: Look) {
        // SAFETY: 이 말에는 그릴 것이 적힌 구조체가 딸려 온다. 만든 붓은 바로 버린다
        unsafe {
            let d = &*(l.0 as *const DRAWITEMSTRUCT);
            if d.hwndItem != self.key {
                return;
            }
            let on = |s| d.itemState.0 & s != 0;
            look.fill(d.hDC, &d.rcItem);
            let lit = on(ODS_FOCUS.0) && !on(ODS_NOFOCUSRECT.0);
            let (face, edge) = (
                CreateSolidBrush(rgb(if on(ODS_SELECTED.0) { rim(look) } else { look.back })),
                CreatePen(PS_SOLID, 1, rgb(if lit { ink(look) } else { rim(look) })),
            );
            let (brush, pen) = (SelectObject(d.hDC, face.into()), SelectObject(d.hDC, edge.into()));
            let (r, round) = (d.rcItem, scale(12, GetDpiForWindow(self.window)));
            let _ = RoundRect(d.hDC, r.left, r.top, r.right, r.bottom, round, round);
            SelectObject(d.hDC, brush);
            SelectObject(d.hDC, pen);
            let _ = DeleteObject(face.into());
            let _ = DeleteObject(edge.into());
            self.write(d.hDC, &mut words(self.key), r, look, DT_CENTER);
        }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        // SAFETY: 우리가 만든 단추와 글꼴. 창이 먼저 없어졌으면 단추는 이미 없다
        unsafe {
            let _ = DestroyWindow(self.key);
            let _ = DeleteObject(self.font.get().into());
        }
    }
}

/// 단추에 적힌 글.
unsafe fn words(key: HWND) -> Vec<u16> {
    let mut buf = [0u16; 128];
    let n = GetWindowTextW(key, &mut buf);
    buf[..n as usize].to_vec()
}

fn ink(look: Look) -> (u8, u8, u8) {
    if look.dark {
        (0xD6, 0xD6, 0xD6)
    } else {
        (0x3A, 0x3A, 0x3A)
    }
}

fn rim(look: Look) -> (u8, u8, u8) {
    if look.dark {
        (0x33, 0x33, 0x33)
    } else {
        (0xDC, 0xDC, 0xDC)
    }
}

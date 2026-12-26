//! 화면이 뜨기 앞에 맺혀 있는 물방울. 브라우저가 첫 그림을 그리기까지 느린 PC 에서는 몇 초가 걸려, 그동안 빈 창을 보이지 않는다.
//! 지난번 홈의 물방울이 있던 자리에 맺히고, 화면이 제 물방울 자리를 알려 주면 거기에 맞춘 뒤 넘겨준다.
use super::drop::{shape, Picture, Seat, Shape, REACH, ROUND};
use super::look::Look;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

const BEAT: u32 = 15;
/// 화면 글을 다 읽고도 그렸다는 말이 없으면 이만큼만 더 기다린다
const PATIENCE: Duration = Duration::from_millis(1500);
/// 자리가 다르거나 출렁이는 중이면 이만큼 걸려 맞춘다(초)
const SETTLE: f32 = 0.14;

/// 넘겨줄 자리로 옮기는 중: 언제, 어디서, 어떤 모양에서, 어디로
type Landing = (Instant, Seat, Shape, Seat);

/// 놓으면 걷힌다.
pub struct Bead {
    hwnd: HWND,
    born: Instant,
    /// 윈도우에서 움직임을 꺼 두었다
    still: bool,
    /// 지난번 자리
    last: Value,
    until: Cell<Option<Instant>>,
    landing: Cell<Option<Landing>>,
    /// 지금 창에 그려져 있는 것
    shown: Cell<Option<(Seat, Shape)>>,
    picture: RefCell<Option<(bool, f32, Picture)>>,
}

impl Bead {
    pub fn hang(hwnd: HWND, last: Value) -> Bead {
        let mut moves = windows::core::BOOL(1);
        // SAFETY: 우리 창에 박자를 걸고, 값 하나를 받을 자리를 준다
        unsafe {
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::from_mut(&mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            SetTimer(Some(hwnd), 1, BEAT, None);
        }
        let still = !moves.as_bool();
        Bead { hwnd, born: Instant::now(), still, last, until: Cell::default(), landing: Cell::default(), shown: Cell::default(), picture: RefCell::default() }
    }

    pub fn age(&self) -> Duration {
        self.born.elapsed()
    }

    /// 화면 글을 다 읽었다. 이제 곧 그린다.
    pub fn hurry(&self) {
        self.until.set(Some(Instant::now() + PATIENCE));
    }

    /// 화면의 물방울 자리로 간다. 이미 거기 가만히 있으면 true.
    pub fn land(&self, to: Seat, room: RECT) -> bool {
        let (at, (x, y)) = self.now(room);
        if self.still || at.far(to) < 0.75 && (x - 1.0).abs().max((y - 1.0).abs()) < 0.004 {
            return true;
        }
        self.landing.set(Some((Instant::now(), at, (x, y), to)));
        false
    }

    /// 박자마다 조금씩 움직인다. 더 기다릴 까닭이 없으면 true.
    pub fn beat(&self, room: RECT) -> bool {
        let next = self.now(room);
        if self.shown.get() != Some(next) {
            let area = self.area(next, room);
            // SAFETY: 우리 창의 그 자리를 다시 그리라고 적어 둔다
            let _ = unsafe { InvalidateRect(Some(self.hwnd), Some(&area), false) };
        }
        let landed = self.landing.get().is_some_and(|(since, ..)| since.elapsed().as_secs_f32() >= SETTLE);
        landed || self.until.get().is_some_and(|t| t <= Instant::now())
    }

    /// 창의 크기나 빛깔이 바뀌었다.
    pub fn again(&self) {
        self.shown.take();
        // SAFETY: 우리 창을 통째로 다시 그리라고 적어 둔다
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, true) };
    }

    /// 지금의 자리와 모양.
    fn now(&self, room: RECT) -> (Seat, Shape) {
        if let Some((since, from, (x, y), to)) = self.landing.get() {
            let t = (since.elapsed().as_secs_f32() / SETTLE).min(1.0);
            let k = t * t * (3.0 - 2.0 * t);
            return (from.toward(to, k), (x + (1.0 - x) * k, y + (1.0 - y) * k));
        }
        // SAFETY: 묻기만 한다
        let scale = unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.0;
        let at = Seat::kept(&self.last, ((room.right - room.left) as f32, (room.bottom - room.top) as f32), scale);
        (at, if self.still { ROUND } else { shape(self.age().as_secs_f32()) })
    }

    /// 다시 그릴 네모: 앞에 그려 둔 것과 이제 그릴 것을 모두 덮는다.
    fn area(&self, next: (Seat, Shape), room: RECT) -> RECT {
        let around = |(at, (x, y)): (Seat, Shape)| {
            let (w, h, x, y) = (at.r * REACH * x, at.r * REACH * y, at.x + room.left as f32, at.y + room.top as f32);
            RECT { left: (x - w).floor() as i32, top: (y - h).floor() as i32, right: (x + w).ceil() as i32, bottom: (y + h).ceil() as i32 }
        };
        let (a, b) = (around(next), around(self.shown.get().unwrap_or(next)));
        RECT {
            left: a.left.min(b.left).max(room.left),
            top: a.top.min(b.top).max(room.top),
            right: a.right.max(b.right).min(room.right),
            bottom: a.bottom.max(b.bottom).min(room.bottom),
        }
    }

    /// WM_PAINT 의 답. 네모 하나를 통째로 옮기므로 깜박이지 않는다.
    pub fn paint(&self, look: Look, room: RECT) {
        let next = self.now(room);
        let area = self.area(next, room);
        self.shown.set(Some(next));
        let (w, h) = ((area.right - area.left).max(0), (area.bottom - area.top).max(0));
        let dots = self.dots(next, (area.left - room.left, area.top - room.top, w as usize, h as usize), look);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // 위에서 아래로
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: 점은 w*h 개이고 부르는 동안 살아 있다
        unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut p);
            if !dots.is_empty() {
                SetDIBitsToDevice(dc, area.left, area.top, w as u32, h as u32, 0, 0, 0, h as u32, dots.as_ptr().cast(), &info, DIB_RGB_COLORS);
            }
            let _ = EndPaint(self.hwnd, &p);
        }
    }

    /// 그림은 빛깔이나 크기가 바뀔 때만 다시 연다.
    fn dots(&self, (at, shape): (Seat, Shape), area: (i32, i32, usize, usize), look: Look) -> Vec<u32> {
        let mut kept = self.picture.borrow_mut();
        if kept.as_ref().is_none_or(|(dark, r, _)| *dark != look.dark || (*r - at.r).abs() > 20.0) {
            *kept = Picture::open(look.dark, at.r).map(|p| (look.dark, at.r, p));
        }
        kept.as_ref().map(|(.., p)| p.draw(area, at, shape, look.back)).unwrap_or_default()
    }
}

impl Drop for Bead {
    fn drop(&mut self) {
        // SAFETY: 우리가 건 박자를 멈춘다. 창이 이미 없으면 거절될 뿐이다
        let _ = unsafe { KillTimer(Some(self.hwnd), 1) };
        self.again();
    }
}

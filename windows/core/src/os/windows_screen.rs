//! 윈도우의 화면 보기. 자리는 모두 진짜 점(배율을 곱하기 앞)이고, 모니터들을 이은 네모의 왼쪽 위가 0 이다.
//! 그림은 바뀐 자리만 받는 길(windows_fast)로 잡고, 그 길이 없는 PC 에서는 통째로 베낀다.
use super::super::imp::wide;
use super::{Cover, Cursor, Gone, Place};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows_sys::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{mouse_event, MOUSEEVENTF_MOVE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[path = "windows_fast.rs"]
mod fast;

/// 통째로 베끼는 길에서 한 번 베끼고 쉬는 틈. 바뀐 것이 없어도 베껴 보아야 안다
const COPY_PACE: Duration = Duration::from_millis(60);

/// 이 스레드가 배율을 거치지 않은 진짜 점으로 말하게 한다. 놓으면 하던 대로 돌아간다.
pub(super) struct Physical(DPI_AWARENESS_CONTEXT);

impl Physical {
    pub(super) fn new() -> Physical {
        // SAFETY: 정해진 값을 주고 앞의 값을 받는다
        Physical(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for Physical {
    fn drop(&mut self) {
        // SAFETY: 받아 둔 앞의 값을 돌려준다
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

/// 모니터들을 이은 네모. 주 모니터의 왼쪽이나 위에 둔 것이 있으면 left, top 이 음수다.
#[derive(Clone, Copy, PartialEq)]
struct Whole {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

fn whole() -> Whole {
    // SAFETY: 번호로 값을 묻기만 한다
    let ask = |what| unsafe { GetSystemMetrics(what) };
    Whole { left: ask(SM_XVIRTUALSCREEN), top: ask(SM_YVIRTUALSCREEN), width: ask(SM_CXVIRTUALSCREEN), height: ask(SM_CYVIRTUALSCREEN) }
}

pub fn size() -> (usize, usize) {
    let _physical = Physical::new();
    let all = whole();
    (all.width.max(0) as usize, all.height.max(0) as usize)
}

pub fn displays() -> Vec<Place> {
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, at: *mut RECT, to: LPARAM) -> BOOL {
        // SAFETY: to 는 아래에서 준 목록이고, at 은 부르는 동안 살아 있다
        unsafe { (*(to as *mut Vec<RECT>)).push(*at) };
        1
    }
    let _physical = Physical::new();
    let (all, mut found) = (whole(), Vec::<RECT>::new());
    // SAFETY: 부르는 동안 살아 있는 목록을 준다
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), &raw mut found as LPARAM) };
    let place = |r: &RECT| Place {
        x: (r.left - all.left).max(0) as usize,
        y: (r.top - all.top).max(0) as usize,
        width: (r.right - r.left).max(0) as usize,
        height: (r.bottom - r.top).max(0) as usize,
    };
    found.iter().map(place).collect()
}

pub fn cover() -> Option<Cover> {
    /// 관리자 허용 창을 띄우는 윈도우의 프로그램
    const CONSENT: &str = "consent.exe";
    crate::os::locked().then(|| {
        let asks = crate::os::processes().iter().any(|p| p.name.eq_ignore_ascii_case(CONSENT));
        if asks {
            Cover::Admin
        } else {
            Cover::Lock
        }
    })
}

/// 보는 동안 모니터가 꺼지지 않게 한다. 꺼진 모니터의 그림은 멈춰 있다. 만든 스레드에서 놓아야 한다.
pub struct StayOn;

impl StayOn {
    pub fn new() -> StayOn {
        // SAFETY: 이 스레드의 상태를 적는다. 스레드가 끝나면 윈도우가 푼다
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        // 이미 꺼진 모니터는 손이 닿아야 켜진다. 한 점 갔다가 돌아온다
        for step in [1, -1] {
            // SAFETY: 값만 넘긴다
            unsafe { mouse_event(MOUSEEVENTF_MOVE, step, 0, 0, 0) };
        }
        StayOn
    }
}

impl Drop for StayOn {
    fn drop(&mut self) {
        // SAFETY: 같은 스레드에서 되돌린다
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

// ---------------------------------------------------------------- 그림
/// 점을 우리가 읽고 쓸 수 있는 그림 한 장. 한 점이 네 바이트(0x??RRGGBB)이고 윗줄부터다.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    dots: *mut u32,
    width: usize,
    height: usize,
}

fn header(width: usize, height: usize) -> BITMAPINFO {
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        biHeight: -(height as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
    };
    info
}

impl Sheet {
    fn new(width: usize, height: usize) -> Option<Sheet> {
        let mut dots = null_mut();
        // SAFETY: 만든 것은 Sheet 가 쥐고 Drop 에서 한 번만 돌려준다. 하나라도 못 만들면 만든 것을 바로 돌려준다
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let bitmap = CreateDIBSection(dc, &header(width, height), DIB_RGB_COLORS, &mut dots, null_mut(), 0);
            if dc.is_null() || bitmap.is_null() || dots.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            let before = SelectObject(dc, bitmap);
            Some(Sheet { dc, bitmap, before, dots: dots.cast(), width, height })
        }
    }

    fn dots(&self) -> &[u32] {
        // SAFETY: 그리던 것을 마친 뒤, 그림이 가진 크기만큼만 읽는다. 그림은 self 와 함께 산다
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.dots, self.width * self.height)
        }
    }

    /// 지금 화면을 이 그림에 베낀다.
    fn copy(&self, all: &Whole) -> bool {
        // SAFETY: 화면의 손잡이는 쓰고 바로 돌려준다
        unsafe {
            let screen = GetDC(null_mut());
            let done = BitBlt(self.dc, 0, 0, all.width, all.height, screen, all.left, all.top, SRCCOPY);
            ReleaseDC(null_mut(), screen);
            done != 0
        }
    }

    /// 글 한 줄을 가운데에.
    fn write(&self, text: &str, size: i32, weight: i32, color: u32, top: i32) {
        let (face, mut text) = (wide("Malgun Gothic"), wide(text));
        let mut at = RECT { left: 0, top, right: self.width as i32, bottom: self.height as i32 };
        // SAFETY: 만든 글꼴은 도로 바꿔 끼운 뒤 지운다. 글은 부르는 동안 살아 있고 끝에 0 이 있다
        unsafe {
            let font = CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, u32::from(DEFAULT_CHARSET), 0, 0, u32::from(CLEARTYPE_QUALITY), 0, face.as_ptr());
            let before = SelectObject(self.dc, font);
            SetTextColor(self.dc, color);
            SetBkMode(self.dc, TRANSPARENT as i32);
            DrawTextW(self.dc, text.as_mut_ptr(), -1, &mut at, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
            SelectObject(self.dc, before);
            DeleteObject(font);
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        // SAFETY: new 에서 만든 것을 만든 차례의 거꾸로 돌려준다
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// 그림 대신 보일 안내 한 장. 만들 수 없으면 빈 그림이다.
pub fn note(size: (usize, usize), title: &str, more: &str) -> Vec<u32> {
    const PAPER: u32 = 0x1c_1c1c;
    const INK: u32 = 0xf2_f2f2;
    const SOFT: u32 = 0xa8_a8a8;
    let Some(sheet) = Sheet::new(size.0, size.1) else { return vec![PAPER; size.0 * size.1] };
    let (height, big) = (size.1 as i32, (size.0.min(size.1 * 2) / 28) as i32);
    // SAFETY: dots 는 이 크기의 자리이고, 아직 아무도 그리지 않는다
    unsafe { std::slice::from_raw_parts_mut(sheet.dots, size.0 * size.1) }.fill(PAPER);
    sheet.write(title, big, FW_SEMIBOLD as i32, INK, height / 2 - big * 2);
    sheet.write(more, big * 11 / 20, FW_NORMAL as i32, SOFT, height / 2);
    sheet.dots().to_vec()
}

/// 화면을 통째로 베끼는 길. 느리지만 어디서나 된다.
struct Copy {
    all: Whole,
    sheet: Sheet,
    last: Option<Instant>,
}

impl Copy {
    fn open() -> Option<Copy> {
        let all = whole();
        let sheet = Sheet::new(usize::try_from(all.width).ok()?, usize::try_from(all.height).ok()?)?;
        Some(Copy { all, sheet, last: None })
    }

    fn wait(&mut self) -> Result<bool, Gone> {
        if let Some(last) = self.last {
            std::thread::sleep(COPY_PACE.saturating_sub(last.elapsed()));
        }
        self.last = Some(Instant::now());
        (whole() == self.all && self.sheet.copy(&self.all)).then_some(true).ok_or(Gone)
    }

    fn show(&self, put: &mut dyn FnMut(usize, usize, &[u32])) {
        self.sheet.dots().chunks_exact(self.sheet.width.max(1)).enumerate().for_each(|(y, row)| put(0, y, row));
    }
}

/// 화면을 보는 눈. 연 스레드에서만 쓴다.
pub struct Eye {
    all: Whole,
    fast: Option<fast::Fast>,
    copy: Option<Copy>,
    _physical: Physical,
}

impl Eye {
    /// plain 이면 처음부터 느린 길로 연다. 볼 화면이 없으면 None.
    pub fn open(plain: bool) -> Option<Eye> {
        let _physical = Physical::new();
        let all = whole();
        let fast = if plain { None } else { fast::Fast::open((all.left, all.top), displays().len()) };
        // 빠른 길은 바뀐 것만 알려 주므로 첫 장은 늘 베껴서 시작한다
        Some(Eye { all, fast, copy: Some(Copy::open()?), _physical })
    }

    pub fn size(&self) -> (usize, usize) {
        (self.all.width as usize, self.all.height as usize)
    }

    pub fn is_fast(&self) -> bool {
        self.fast.is_some()
    }

    /// 새 그림이 있으면 true. 없으면 wait 만큼 기다려 본다.
    pub fn wait(&mut self, wait: Duration) -> Result<bool, Gone> {
        let Some(fast) = &mut self.fast else { return self.copy.as_mut().ok_or(Gone)?.wait() };
        if whole() != self.all {
            return Err(Gone);
        }
        if let Some(copy) = self.copy.as_mut().filter(|c| c.last.is_none()) {
            return copy.wait();
        }
        self.copy = None;
        fast.wait(wait)
    }

    pub fn show(&self, put: &mut dyn FnMut(usize, usize, &[u32])) {
        match (&self.copy, &self.fast) {
            (Some(copy), _) => copy.show(put),
            (None, Some(fast)) => fast.show(put),
            (None, None) => {}
        }
    }
}

// ---------------------------------------------------------------- 마우스 모양
/// 앞에 본 것과 다른 모양이면 준다. 숨겨 둔 때는 크기가 0 이다.
pub fn cursor() -> Option<Cursor> {
    thread_local!(static LAST: RefCell<Option<HCURSOR>> = const { RefCell::new(None) });
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    // SAFETY: 크기를 적은 구조체 하나를 채우게 한다
    if unsafe { GetCursorInfo(&mut info) } == 0 {
        return None;
    }
    let now = if info.flags & CURSOR_SHOWING == 0 { null_mut() } else { info.hCursor };
    if LAST.replace(Some(now)) == Some(now) {
        return None;
    }
    Some(if now.is_null() { Cursor::default() } else { shape(now).unwrap_or_default() })
}

fn shape(cursor: HCURSOR) -> Option<Cursor> {
    let mut info = ICONINFO::default();
    // SAFETY: 받은 두 그림은 아래에서 읽고 바로 지운다
    unsafe {
        if GetIconInfo(cursor, &mut info) == 0 {
            return None;
        }
        let (mask, color) = (dots(info.hbmMask), dots(info.hbmColor));
        DeleteObject(info.hbmMask);
        DeleteObject(info.hbmColor);
        let (width, mask_height, mask) = mask?;
        let dots = match color {
            Some((_, _, color)) => tinted(&color, &mask),
            None => plain(&mask, width),
        };
        let height = if info.hbmColor.is_null() { mask_height / 2 } else { mask_height };
        Some(Cursor { width, height, x: info.xHotspot as usize, y: info.yHotspot as usize, dots })
    }
}

/// 그림 한 장의 크기와 점들.
fn dots(bitmap: HBITMAP) -> Option<(usize, usize, Vec<u32>)> {
    let mut about = BITMAP::default();
    // SAFETY: 크기를 물은 뒤 그만큼 마련한 자리에 받는다. 비어 있으면 0 이 와서 그만둔다
    unsafe {
        if GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&raw mut about).cast()) == 0 {
            return None;
        }
        let (width, height) = (usize::try_from(about.bmWidth).ok()?, usize::try_from(about.bmHeight).ok()?);
        let mut out = vec![0u32; width * height];
        let screen = GetDC(null_mut());
        let rows = GetDIBits(screen, bitmap, 0, height as u32, out.as_mut_ptr().cast(), &mut header(width, height), DIB_RGB_COLORS);
        ReleaseDC(null_mut(), screen);
        (rows as usize == height).then_some((width, height, out))
    }
}

/// 색이 있는 모양. 투명도를 적지 않은 옛 것은 가리개로 안다.
fn tinted(color: &[u32], mask: &[u32]) -> Vec<u32> {
    if color.iter().any(|d| d >> 24 != 0) {
        return color.to_vec();
    }
    color.iter().zip(mask).map(|(c, m)| if m & 1 == 0 { c | 0xff00_0000 } else { 0 }).collect()
}

/// 흑백 모양: 윗장은 가리개, 아랫장은 뒤집기. 뒤 배경을 뒤집는 점은 폰에서 할 수 없어, 어디서나 보이게 흰 테를 두른 검정으로 그린다.
fn plain(sheet: &[u32], width: usize) -> Vec<u32> {
    const BLACK: u32 = 0xff00_0000;
    const WHITE: u32 = 0xffff_ffff;
    let (mask, flip) = sheet.split_at(sheet.len() / 2);
    let flips = |i: usize| mask[i] & 1 == 1 && flip[i] & 1 == 1;
    let near = |i: usize| {
        let (x, y, rows) = (i % width, i / width, mask.len() / width);
        (y.saturating_sub(1)..(y + 2).min(rows)).any(|y| (x.saturating_sub(1)..(x + 2).min(width)).any(|x| flips(y * width + x)))
    };
    let dot = |i: usize| match (mask[i] & 1, flip[i] & 1) {
        (0, 0) | (1, 1) => BLACK,
        (0, _) => WHITE,
        _ if near(i) => WHITE,
        _ => 0,
    };
    (0..mask.len()).map(dot).collect()
}

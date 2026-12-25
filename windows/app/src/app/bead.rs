//! 화면이 뜨기 앞에 창 한가운데에 맺혀 있는 물방울. 브라우저가 첫 그림을 그리기까지 느린 PC 에서는 몇 초가 걸려, 그동안 빈 창을 보이지 않는다.
//! 그림 파일 없이 점마다 셈한다. 그래서 어떤 배율과 바탕 빛깔에서도 또렷하다.
use super::look::Look;
use super::win;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// 반지름(배율 100% 일 때)
const SIZE: f32 = 40.0;
/// 그림자까지 담는 네모의 반. 반지름의 몇 배인가
const ROOM: f32 = 1.9;
const BEAT: u32 = 33;
/// 화면 글을 다 읽고도 그렸다는 말이 없으면 이만큼만 더 기다린다
const PATIENCE: Duration = Duration::from_millis(1500);

/// 놓으면 걷힌다.
pub struct Bead {
    hwnd: HWND,
    born: Instant,
    /// 윈도우에서 움직임을 꺼 두었다
    still: bool,
    until: Cell<Option<Instant>>,
}

impl Bead {
    pub fn hang(hwnd: HWND) -> Bead {
        let mut moves = windows::core::BOOL(1);
        // SAFETY: 우리 창에 박자를 걸고, 값 하나를 받을 자리를 준다
        unsafe {
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::from_mut(&mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            SetTimer(Some(hwnd), 1, BEAT, None);
        }
        Bead { hwnd, born: Instant::now(), still: !moves.as_bool(), until: Cell::default() }
    }

    pub fn age(&self) -> Duration {
        self.born.elapsed()
    }

    /// 화면 글을 다 읽었다. 이제 곧 그린다.
    pub fn hurry(&self) {
        self.until.set(Some(Instant::now() + PATIENCE));
    }

    /// 박자마다 조금씩 움직인다. 더 기다릴 까닭이 없으면 true.
    pub fn beat(&self) -> bool {
        if !self.still {
            self.stir(&self.room().0, false);
        }
        self.until.get().is_some_and(|t| t <= Instant::now())
    }

    /// 창의 크기나 빛깔이 바뀌었다.
    pub fn again(&self) {
        self.stir(&win::inside(self.hwnd), true);
    }

    fn stir(&self, r: &RECT, wipe: bool) {
        // SAFETY: 우리 창의 그 자리를 다시 그리라고 적어 둔다
        let _ = unsafe { InvalidateRect(Some(self.hwnd), Some(r), wipe) };
    }

    /// 물방울이 놓일 네모와 지금의 반지름.
    fn room(&self) -> (RECT, f32) {
        // SAFETY: 묻기만 한다
        let full = SIZE * unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.0;
        let (all, half) = (win::inside(self.hwnd), (full * ROOM).ceil() as i32);
        let (x, y) = (all.right / 2, all.bottom * 47 / 100);
        let room = RECT { left: x - half, top: y - half, right: x + half, bottom: y + half };
        (room, if self.still { full } else { full * swell(self.age().as_secs_f32()) })
    }

    /// WM_PAINT 의 답. 네모 하나를 통째로 옮기므로 깜박이지 않는다.
    pub fn paint(&self, look: Look) {
        let (at, r) = self.room();
        let side = at.right - at.left;
        let dots = dots(side, r, look);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side, // 위에서 아래로
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: 점은 side*side 개이고 부르는 동안 살아 있다
        unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut p);
            SetDIBitsToDevice(dc, at.left, at.top, side as u32, side as u32, 0, 0, 0, side as u32, dots.as_ptr().cast(), &info, DIB_RGB_COLORS);
            let _ = EndPaint(self.hwnd, &p);
        }
    }
}

impl Drop for Bead {
    fn drop(&mut self) {
        // SAFETY: 우리가 건 박자를 멈춘다. 창이 이미 없으면 거절될 뿐이다
        let _ = unsafe { KillTimer(Some(self.hwnd), 1) };
        self.again();
    }
}

/// 맺히며 커지고, 그 뒤로는 숨 쉬듯 조금씩 부푼다. t 는 맺힌 지 몇 초.
fn swell(t: f32) -> f32 {
    let grown = 1.0 - (1.0 - (t / 0.35).min(1.0)).powi(3);
    grown * (1.0 + 0.022 * (t * 2.4).sin())
}

fn dots(side: i32, r: f32, look: Look) -> Vec<u32> {
    let (red, green, blue) = look.back;
    let at = |i: i32| (i as f32 + 0.5 - side as f32 / 2.0) / r.max(1.0);
    let spots = (0..side).flat_map(|j| (0..side).map(move |i| (i, j)));
    spots
        .map(|(i, j)| {
            let film = film(at(i), at(j), 1.0 / r.max(1.0), look.dark);
            let [r, g, b] = [red, green, blue].map(|c| (film.over(c as f32) + 0.5) as u32);
            r << 16 | g << 8 | b
        })
        .collect()
}

/// 바탕 위에 덧칠한 것. 바탕은 keep 만큼 비치고 흰빛이 light 만큼 더해진다.
#[derive(Clone, Copy)]
struct Film {
    keep: f32,
    light: f32,
}

impl Film {
    const CLEAR: Film = Film { keep: 1.0, light: 0.0 };

    fn shade(self, k: f32) -> Film {
        Film { keep: self.keep * (1.0 - k), light: self.light * (1.0 - k) }
    }

    fn glow(self, k: f32) -> Film {
        Film { keep: self.keep * (1.0 - k), light: self.light * (1.0 - k) + k }
    }

    fn mix(self, to: Film, k: f32) -> Film {
        Film { keep: self.keep + (to.keep - self.keep) * k, light: self.light + (to.light - self.light) * k }
    }

    fn over(self, back: f32) -> f32 {
        back * self.keep + 255.0 * self.light
    }
}

/// 가운데가 (0, 0) 이고 반지름이 1 인 물방울의 한 점. dot 은 점 하나의 크기로, 가장자리를 그만큼 부드럽게 한다.
/// 빛은 왼쪽 위에서 온다: 가장자리의 테, 위쪽의 반짝임, 오른쪽 아래로 지는 그림자.
fn film(x: f32, y: f32, dot: f32, dark: bool) -> Film {
    let far = x.hypot(y);
    let shadow = 1.0 - ease(0.62, 1.5, (x - 0.2).hypot(y - 0.3));
    let out = Film::CLEAR.shade(shadow * if dark { 0.5 } else { 0.17 });
    if far > 1.0 + dot {
        return out;
    }
    let rim = ease(0.74, 1.0, far);
    let lit = (0.5 - (x + 1.2 * y) * 0.42).clamp(0.0, 1.0);
    let deep = (1.0 - lit) * ease(0.25, 1.0, far);
    let body = if dark {
        Film::CLEAR.glow(0.03 + 0.10 * deep + rim * (0.18 + 0.34 * lit))
    } else {
        Film::CLEAR.glow(0.62).shade(rim * (0.05 + 0.24 * lit) + 0.035 * deep)
    };
    let (u, v) = (x * 0.86 - y * 0.5 + 0.13, x * 0.5 + y * 0.86 + 0.64);
    let shine = 1.0 - ease(0.72, 1.1, (u / 0.2).hypot(v / 0.13));
    out.mix(body.glow(shine), ((1.0 - far) / dot + 0.5).clamp(0.0, 1.0))
}

fn ease(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 네모의 가장자리가 바탕과 같아야 창에 네모난 자국이 남지 않는다.
    #[test]
    fn the_square_around_it_never_shows() {
        for back in ["rgb(247, 247, 247)", "rgb(16, 16, 16)"] {
            let look = Look::read(&json!({ "back": back })).unwrap();
            let side = (SIZE * ROOM).ceil() as i32 * 2;
            let dots = dots(side, SIZE * 1.03, look);
            let (n, flat) = (side as usize, look.back.0 as u32 * 0x10101);
            for i in 0..n {
                for edge in [i, n * (n - 1) + i, n * i, n * i + n - 1] {
                    assert_eq!(dots[edge], flat, "{back} {i}");
                }
            }
            assert_ne!(dots[n * n / 2 + n / 2], flat);
        }
    }

    #[test]
    fn it_grows_and_then_only_breathes() {
        assert_eq!(swell(0.0), 0.0);
        assert!((1..100).map(|t| swell(0.35 + t as f32 / 10.0)).all(|s| (0.97..1.03).contains(&s)));
    }
}

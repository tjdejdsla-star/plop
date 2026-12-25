//! 창의 빛깔. 제목 막대를 화면의 바탕과 같은 빛깔로 칠해 한 장으로 보이게 한다.
//! 화면이 떠 있으면 화면이 알려 준 빛깔을, 뜨기 앞에는 지난번 것이나 윈도우의 밝음·어두움을 따른다.
use super::keys;
use serde_json::{json, Value};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC};
use windows::Win32::UI::Controls::{SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWCAPTION, WTNCA_NODRAWICON};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// 바탕의 (빨강, 초록, 파랑)
    pub back: (u8, u8, u8),
}

type Shade = (u8, u8, u8);

/// 디자인 언어(server/docs/디자인.md 4절)의 바탕. server/web/desktop/layout.css 의 --desk 와 같은 값
const LIGHT: Look = Look { dark: false, back: (0xF7, 0xF7, 0xF7) };
const DARK: Look = Look { dark: true, back: (0x10, 0x10, 0x10) };

impl Look {
    /// 윈도우 설정의 앱 빛깔.
    pub fn system() -> Look {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        if keys::number(KEY, "AppsUseLightTheme") == Some(0) {
            DARK
        } else {
            LIGHT
        }
    }

    /// 화면이 알려 준 것: {"back": "rgb(16, 16, 16)"}. 어두운지는 그 빛깔의 밝기로 안다. 그래야 창 단추가 언제나 또렷하다.
    pub fn read(v: &Value) -> Option<Look> {
        let inner = v["back"].as_str()?.strip_prefix("rgb(")?.strip_suffix(')')?;
        let mut n = inner.split(',').map(|x| x.trim().parse::<u8>().ok());
        let (r, g, b) = (n.next()??, n.next()??, n.next()??);
        let light = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
        Some(Look { dark: light < 128, back: (r, g, b) })
    }

    pub fn keep(&self) -> Value {
        let (r, g, b) = self.back;
        json!({"back": format!("rgb({r}, {g}, {b})")})
    }

    /// 뜨는 창의 판(--paper).
    pub fn paper(self) -> Look {
        Look { back: if self.dark { (0x1D, 0x1D, 0x1D) } else { (0xFF, 0xFF, 0xFF) }, ..self }
    }

    /// 글의 진하기 1단계(--ink): 제목과 단추.
    pub fn strong(self) -> Shade {
        self.pick((0x1A, 0x1A, 0x1A), (0xEC, 0xEC, 0xEC))
    }

    /// 2단계(--text): 읽는 글.
    pub fn text(self) -> Shade {
        self.pick((0x3C, 0x3C, 0x3C), (0xC4, 0xC4, 0xC4))
    }

    /// 3단계(--mute): 알리는 작은 글.
    pub fn quiet(self) -> Shade {
        self.pick((0x5F, 0x5F, 0x5F), (0xA0, 0xA0, 0xA0))
    }

    /// 구획을 나누는 선(--line).
    pub fn line(self) -> Shade {
        self.veil(8, 7)
    }

    /// 뜨는 창과 단추의 테두리(--edge). 누르고 있는 단추의 면이기도 하다.
    pub fn edge(self) -> Shade {
        self.veil(14, 14)
    }

    /// 옅은 회색 단추의 면(--chosen).
    pub fn face(self) -> Shade {
        self.veil(7, 8)
    }

    fn pick(self, light: Shade, dark: Shade) -> Shade {
        if self.dark {
            dark
        } else {
            light
        }
    }

    /// 바탕 위에 검정이나 흰색을 몇 퍼센트로 얹은 빛깔. 직접 그리는 창은 비치는 빛깔을 쓰지 못한다.
    fn veil(self, light: u32, dark: u32) -> Shade {
        let (over, part) = if self.dark { (255, dark) } else { (0, light) };
        let mix = |c: u8| ((c as u32 * (100 - part) + over * part + 50) / 100) as u8;
        let (r, g, b) = self.back;
        (mix(r), mix(g), mix(b))
    }

    pub fn color(&self) -> COLORREF {
        rgb(self.back)
    }

    /// 제목 막대에 칠한다. 글과 그림은 화면 왼쪽 위에 이미 있으므로 그리지 않는다.
    pub fn wear(&self, hwnd: HWND) {
        let hide = WTA_OPTIONS { dwFlags: WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON, dwMask: WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON };
        set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &(self.dark as i32));
        set(hwnd, DWMWA_CAPTION_COLOR, &self.color());
        // SAFETY: 구조체와 그 크기를 준다
        let _ = unsafe { SetWindowThemeAttribute(hwnd, WTA_NONCLIENT, std::ptr::from_ref(&hide).cast(), size_of::<WTA_OPTIONS>() as u32) };
    }

    pub fn fill(&self, dc: HDC, r: &RECT) {
        // SAFETY: 만든 붓을 쓰고 바로 버린다
        unsafe {
            let brush = CreateSolidBrush(self.color());
            FillRect(dc, r, brush);
            let _ = DeleteObject(brush.into());
        }
    }
}

pub fn rgb((r, g, b): (u8, u8, u8)) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// 창의 겉모습 하나를 정한다. 모르는 것이면 윈도우가 거절하고 그대로 둔다.
pub fn set<T>(hwnd: HWND, what: DWMWINDOWATTRIBUTE, value: &T) {
    // SAFETY: 값과 그 크기를 준다
    let _ = unsafe { DwmSetWindowAttribute(hwnd, what, std::ptr::from_ref(value).cast(), size_of::<T>() as u32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_tells_its_color() {
        for look in [LIGHT, DARK] {
            assert_eq!(Look::read(&look.keep()), Some(look));
        }
        assert_eq!(Look::read(&json!({"back": "rgb(16, 16, 16)"})), Some(DARK));
        assert_eq!(Look::read(&json!({"back": "rgba(0, 0, 0, 0)"})), None);
    }

    #[test]
    fn shades_are_laid_over_the_ground_they_sit_on() {
        assert_eq!((LIGHT.line(), DARK.line()), ((0xE3, 0xE3, 0xE3), (0x21, 0x21, 0x21)));
        assert_eq!((LIGHT.paper().edge(), DARK.paper().edge()), ((0xDB, 0xDB, 0xDB), (0x3D, 0x3D, 0x3D)));
    }
}

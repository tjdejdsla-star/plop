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

/// server/web/page.html 의 --plop-surface 와 같은 값
const LIGHT: Look = Look { dark: false, back: (0xF4, 0xF4, 0xF4) };
const DARK: Look = Look { dark: true, back: (0x0E, 0x0E, 0x0E) };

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

    /// 화면이 알려 준 것: {"back": "rgb(14, 14, 14)"}. 어두운지는 그 빛깔의 밝기로 안다. 그래야 창 단추가 언제나 또렷하다.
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
        assert_eq!(Look::read(&json!({"back": "rgb(14, 14, 14)"})), Some(DARK));
        assert_eq!(Look::read(&json!({"back": "rgba(0, 0, 0, 0)"})), None);
    }
}

//! 화면을 키우고 줄이기. 브라우저에서처럼 Ctrl 과 +, -, 0 을 쓴다. 브라우저의 단축키는 모두 꺼 두어서(view.rs 의 settings) 여기서 듣는다.
//! Ctrl 을 누른 채 휠을 굴린 것까지 창이 기억해, 다시 열어도 그대로다.
use serde_json::Value;
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{AcceleratorKeyPressedEventHandler, ZoomFactorChangedEventHandler};
use windows::core::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const STEPS: [f64; 9] = [0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];

/// 적어 둔 크기. 없거나 이상하면 처음 크기.
pub fn read(v: &Value) -> f64 {
    v.as_f64().filter(|z| (0.25..=5.0).contains(z)).unwrap_or(1.0)
}

/// 지난번 크기로 맞추고 듣기 시작한다. 바뀔 때마다 keep 에 알린다.
/// 우리가 바꾼 크기는 ZoomFactorChanged 로 오지 않을 수 있어, 글쇠로 바꾼 것은 그 자리에서 알린다.
///
/// SAFETY: main 스레드에서 살아 있는 화면을 준다.
pub unsafe fn listen(screen: &ICoreWebView2Controller, was: f64, keep: impl Fn(f64) + 'static) -> Result<()> {
    let (mut t, keep) = (0i64, Rc::new(keep));
    screen.SetZoomFactor(was)?;
    let tell = keep.clone();
    let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |c, a| {
        if let (Some(c), Some(a)) = (c, a) {
            pressed(&c, &a)?.into_iter().for_each(|z| tell(z));
        }
        Ok(())
    }));
    screen.add_AcceleratorKeyPressed(&keys, &mut t)?;
    let wheel = ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
        if let Some(c) = c {
            keep(now(&c)?);
        }
        Ok(())
    }));
    screen.add_ZoomFactorChanged(&wheel, &mut t)
}

unsafe fn now(screen: &ICoreWebView2Controller) -> Result<f64> {
    let mut z = 1.0;
    screen.ZoomFactor(&mut z).map(|()| z)
}

/// 확대하는 글쇠면 그대로 하고 새 크기를 준다.
unsafe fn pressed(screen: &ICoreWebView2Controller, a: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> Result<Option<f64>> {
    let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP, 0u32);
    a.KeyEventKind(&mut kind)?;
    a.VirtualKey(&mut key)?;
    let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || !held(VK_CONTROL) || held(VK_MENU) {
        return Ok(None);
    }
    let size = next(now(screen)?, VIRTUAL_KEY(key as u16));
    if let Some(z) = size {
        a.SetHandled(true)?;
        screen.SetZoomFactor(z)?;
    }
    Ok(size)
}

/// 그 키를 눌렀을 때의 크기. 확대와 상관없는 키면 None.
fn next(now: f64, key: VIRTUAL_KEY) -> Option<f64> {
    let [least, .., most] = STEPS;
    match key {
        VK_OEM_PLUS | VK_ADD => Some(STEPS.into_iter().find(|s| *s > now + 0.01).unwrap_or(most)),
        VK_OEM_MINUS | VK_SUBTRACT => Some(STEPS.into_iter().rev().find(|s| *s < now - 0.01).unwrap_or(least)),
        VK_0 | VK_NUMPAD0 => Some(1.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plus_minus_and_zero_walk_the_sizes() {
        assert_eq!(next(1.0, VK_OEM_PLUS), Some(1.1));
        assert_eq!(next(1.1, VK_OEM_MINUS), Some(1.0));
        assert_eq!(next(1.33, VK_ADD), Some(1.5), "휠로 만든 사이 크기에서도 다음 칸으로");
        assert_eq!((next(2.0, VK_OEM_PLUS), next(0.5, VK_SUBTRACT)), (Some(2.0), Some(0.5)));
        assert_eq!((next(1.5, VK_0), next(1.5, VK_A)), (Some(1.0), None));
    }

    #[test]
    fn a_strange_size_is_not_used() {
        assert_eq!(read(&json!(1.25)), 1.25);
        assert_eq!([Value::Null, json!(0), json!(99), json!("큼")].map(|v| read(&v)), [1.0; 4]);
    }
}

//! 화면 부품(WebView2)의 자리를 미리 차린다(`plop --warm`). 처음 한 번은 몇 초가 걸려서, 사람이 첫 창 앞에서 기다리는 대신
//! 설치 파일이 파일을 다 두자마자 불러 '마침'을 누르기 앞에 해 둔다.
use super::look::Look;
use super::view::{Said, View};
use super::win::{self, Face, Place};
use std::rc::Rc;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 이만큼 지나도 안 되면 그만둔다. 그러면 첫 창이 하던 대로 스스로 차린다
const LIMIT: u32 = 30_000;

/// 보이지 않는 창. 시계가 울리면 끝낸다.
struct Hidden;

impl Face for Hidden {
    fn on(&self, _: HWND, msg: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
        (msg == WM_TIMER).then(|| {
            stop();
            LRESULT(0)
        })
    }
}

fn stop() {
    // SAFETY: 이 스레드의 말 돌리기를 끝낸다
    unsafe { PostQuitMessage(0) }
}

pub fn run() -> windows::core::Result<()> {
    let hwnd = win::make(w!("plop.warm"), "", (WS_POPUP, WS_EX_TOOLWINDOW), Place { x: 0, y: 0, w: 400, h: 300 }, Rc::new(Hidden))?;
    // SAFETY: 우리 창의 시계
    unsafe { SetTimer(Some(hwnd), 1, LIMIT, None) };
    let view = View::open(hwnd, None, "about:blank".into(), (Look::system(), 1.0), |s| {
        if matches!(s, Said::Loaded | Said::Broken(_)) {
            stop();
        }
    });
    win::run(|_| false);
    view.close();
    Ok(())
}

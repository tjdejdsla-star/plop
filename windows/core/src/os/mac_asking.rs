//! macOS 가 손쉬운 사용과 화면 기록을 물으며 띄우는 창. 떴는지 보고, 답을 못 받은 것은 거둔다.
use super::{imp, mac_windows, proc};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// 그 창을 띄우는 macOS 의 프로그램
const ASKER: &str = "universalAccessAuthWarn";

/// 돌고 있는 묻는 프로그램들. 창은 그것이 켜지고 조금 뒤에 뜬다.
fn askers() -> HashSet<u32> {
    imp::processes().into_iter().filter(|p| p.name == ASKER).map(|p| p.pid).collect()
}

/// 지금 화면에 묻는 창을 띄운 것들.
fn shown() -> HashSet<u32> {
    let all = askers();
    if all.is_empty() {
        return all;
    }
    mac_windows::all().into_iter().map(|w| w.pid).filter(|p| all.contains(p)).collect()
}

pub fn asking() -> bool {
    !shown().is_empty()
}

/// 답을 못 받은 창을 거둔다. 거둘 것이 있었나를 돌려준다.
fn withdraw() -> bool {
    let left = shown();
    for pid in &left {
        let _ = proc::signal(*pid as i32, libc::SIGTERM);
    }
    let _ = (0..if left.is_empty() { 0 } else { 20 }).any(|_| !asking() || (std::thread::sleep(Duration::from_millis(100)), false).1);
    !left.is_empty()
}

/// 부탁하고, macOS 가 묻는 창을 띄웠나를 본다. 떴으면 그 창의 단추가 맞는 자리로 데려가고, 아니면 부르는 쪽이 시스템 설정을 연다.
///
/// 앞의 부탁이 남긴 창이 떠 있으면 macOS 27 은 새 부탁을 버리므로 먼저 거둔다. 바쁜 Mac 에서 늦게 뜬 창은 시스템 설정 뒤에 숨어 끝까지 남으므로 뒤에서 거둔다.
pub fn asked(request: fn()) -> bool {
    static TURN: AtomicU64 = AtomicU64::new(0);
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    withdraw();
    let had = askers();
    request();
    for n in 0..80 {
        std::thread::sleep(Duration::from_millis(100));
        if asking() {
            return true;
        }
        // 묻는 프로그램이 새로 켜졌으면 창이 보일 때까지 더 기다린다
        if n > 13 && askers().is_subset(&had) {
            break;
        }
    }
    crate::app::App::thread("늦게 뜬 권한 창", move || {
        let _ = (0..100).any(|_| (std::thread::sleep(Duration::from_millis(200)), TURN.load(Relaxed) != turn || withdraw()).1);
    });
    false
}

//! macOS 가 손쉬운 사용과 화면 기록을 물으며 띄우는 창. 어느 앱의 질문인지는 알 수 없어 닫지 않는다.
use super::{imp, mac_windows};
use std::collections::HashSet;
use std::time::Duration;

/// 그 창을 띄우는 macOS 의 프로그램
const ASKER: &str = "universalAccessAuthWarn";

/// 돌고 있는 묻는 프로그램들. 창은 그것이 켜지고 조금 뒤에 뜬다.
fn askers() -> HashSet<u32> {
    imp::processes().into_iter().filter(|p| p.name == ASKER).map(|p| p.pid).collect()
}

pub fn asking() -> bool {
    let all = askers();
    !all.is_empty() && mac_windows::all().iter().any(|w| all.contains(&w.pid))
}

/// 부탁하고, macOS 가 묻는 창을 띄웠나를 본다. 떴으면 그 창의 단추가 맞는 자리로 데려가고, 아니면 부르는 쪽이 시스템 설정을 연다.
pub fn asked(request: fn()) -> bool {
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
    false
}

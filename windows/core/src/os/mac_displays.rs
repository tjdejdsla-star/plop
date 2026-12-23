//! 이 Mac 에 붙은 모니터들의 자리. 무엇이 떠 있는지는 보지 않으므로 허용을 묻지 않는다.

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetActiveDisplayList(room: u32, to: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> Place;
}

/// 점으로 잰 자리. 왼쪽 위가 0 이고 주 모니터의 왼쪽에 둔 것은 음수다.
pub fn all() -> Vec<Place> {
    let (mut ids, mut count) = ([0u32; 16], 0);
    // SAFETY: 열여섯 칸짜리 자리와 그 크기를 준다. 값은 count 만큼만 적힌다
    if unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } != 0 {
        return vec![];
    }
    // SAFETY: 방금 받은 번호로 묻는다. 그사이 뽑혔으면 빈 네모가 온다
    ids.iter().take(count as usize).map(|id| unsafe { CGDisplayBounds(*id) }).filter(|p| p.width > 0.0 && p.height > 0.0).collect()
}

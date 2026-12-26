//! 이 Mac 에 떠 있는 창의 주인과 자리. 창의 제목과 속은 읽지 않으므로 화면 기록 허용을 묻지 않는다.
use super::mac_cf::{self as cf, Own, Raw};
use super::mac_displays::Place;

pub struct Window {
    pub id: i64,
    /// 창을 띄운 프로그램의 이름
    pub owner: String,
    pub pid: u32,
    pub place: Place,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(which: u32, from: u32) -> Raw;
    fn CGRectMakeWithDictionaryRepresentation(from: Raw, to: *mut Place) -> bool;
}

/// 지금 보이는 창들. 앞에 있는 것부터.
pub fn all() -> Vec<Window> {
    const SEEN: u32 = 1; // kCGWindowListOptionOnScreenOnly
    const NO_DESKTOP: u32 = 16; // kCGWindowListExcludeDesktopElements
                                // SAFETY: 값만 받는 물음이다. 받은 줄은 Own 이 놓는다
    let Some(list) = Own::new(unsafe { CGWindowListCopyWindowInfo(SEEN | NO_DESKTOP, 0) }) else { return vec![] };
    cf::each(list.raw(), |one| {
        let mut place = Place::default();
        // SAFETY: 묶음이 붙들고 있는 네모를 빌려 읽는다. 없으면 부르지 않는다
        let has = |v: Raw, to: &mut Place| !v.is_null() && unsafe { CGRectMakeWithDictionaryRepresentation(v, to) };
        if !has(cf::peek(one, "kCGWindowBounds"), &mut place) {
            return None;
        }
        let (id, owner) = (cf::int_of(cf::peek(one, "kCGWindowNumber"))?, cf::text_of(cf::peek(one, "kCGWindowOwnerName"))?);
        let pid = u32::try_from(cf::int_of(cf::peek(one, "kCGWindowOwnerPID"))?).ok()?;
        Some(Window { id, owner, pid, place })
    })
}

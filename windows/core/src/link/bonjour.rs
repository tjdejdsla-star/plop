//! 같은 Wi-Fi 의 폰이 이 PC 를 찾게 이름표를 붙인다(_plop._tcp). 문이 열려 있는 동안만 둔다.
use super::home;
use crate::os::nearby;
use crate::prelude::*;

pub use nearby::Sign;

/// 붙이지 못해도 폰은 QR 에 적힌 주소와 중계로 이어지므로 기록만 남긴다. 시험의 지어낸 plop 은 집 안의 폰에게 보이지 않는다.
pub fn hang(port: u16, room: &str) -> Option<Sign> {
    if cfg!(test) || conf::get()["link"]["bonjour"] == false {
        return None;
    }
    nearby::hang(&home::pc_name(), "_plop._tcp", port, &[("v", "1"), ("r", &room[..10])]).map_err(|e| note!("Wi-Fi 에 기기 이름을 등록하지 못했어요: {e}")).ok()
}

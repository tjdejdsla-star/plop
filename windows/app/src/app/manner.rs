//! 알림을 어떻게 낼지: 띄울지 알림 센터에 쌓기만 할지, 소리를 낼지. 사람이 고른 것은 몸통의 notice 가 안다.
//!
//! 등급: 1 답 기다림, 2 때 됨, 3 문제, 4 끝남, 5 조용한 보고, 6 소식. 1과 2는 내 차례라 언제나 알린다.
use plop_core::app::A;
use plop_core::notice;
use plop_core::util::{int, now};
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct Manner {
    pub pop: bool,
    pub sound: bool,
}

/// 조용한 시간이거나, 설정에서 끈 것이거나, 조용히 둔 프로젝트·스레드의 것이면 쌓기만 한다.
pub fn of(core: &A, kind: &str, extra: &Value) -> Manner {
    let level = match int(&extra["level"]) {
        0 => 4,
        n => n,
    };
    let prefs = notice::prefs();
    let off = prefs.when(level) == Some("off");
    let hush = off || notice::quiet_at(now()) || prefs.muted(level, &notice::place(&core.store, kind, extra));
    choose(level, &prefs.sound, hush)
}

fn choose(level: i64, sound: &str, hush: bool) -> Manner {
    let mine = level <= 2;
    let pop = mine || !(hush || level == 5);
    let sound = match sound {
        "off" => false,
        "ask" => mine,
        _ => level <= 3,
    };
    Manner { pop, sound: pop && sound }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_night_is_quiet_but_my_turn_still_rings() {
        assert_eq!(choose(4, "all", true), Manner { pop: false, sound: false });
        assert_eq!(choose(3, "all", true), Manner { pop: false, sound: false });
        assert_eq!(choose(1, "all", true), Manner { pop: true, sound: true });
    }

    #[test]
    fn sound_follows_the_setting() {
        assert!(choose(3, "all", false).sound && !choose(4, "all", false).sound);
        assert!(!choose(3, "ask", false).sound && choose(1, "ask", false).sound);
        assert!(!choose(1, "off", false).sound && choose(1, "off", false).pop);
    }
}

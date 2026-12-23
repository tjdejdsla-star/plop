//! 알림을 어떻게 낼지: 띄울지 알림 센터에 쌓기만 할지, 소리를 낼지. 화면의 설정(config 의 notify)을 따른다(server/notice.py).
//!
//! 등급: 1 답 기다림, 2 때 됨, 3 문제, 4 끝남, 5 조용한 보고, 6 소식. 1과 2는 내 차례라 언제나 알린다.
use plop_core::util::{fmt, st};
use serde_json::Value;

const QUIET: &str = "23:00-07:00";

#[derive(Debug, PartialEq)]
pub struct Manner {
    pub pop: bool,
    pub sound: bool,
}

pub fn of(level: i64, notify: &Value, at: f64) -> Manner {
    let mine = level <= 2;
    let quiet = !mine && (level == 5 || in_span(notify["quiet"].as_str().unwrap_or(QUIET), &fmt("%H:%M", at)));
    let sound = match st(&notify["sound"]) {
        "off" => false,
        "ask" => mine,
        _ => level <= 3,
    };
    Manner { pop: !quiet, sound: sound && !quiet }
}

/// "23:00-07:00" 안인가. 모양이 다르면(끔은 "") 아니다. 시각은 모두 두 자리라 글로 견주어도 된다.
fn in_span(span: &str, now: &str) -> bool {
    match span.split_once('-') {
        Some((a, b)) if a.len() == 5 && b.len() == 5 => {
            if a < b {
                a <= now && now < b
            } else {
                now >= a || now < b
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_night_is_quiet_but_my_turn_still_rings() {
        assert!(in_span(QUIET, "23:00") && in_span(QUIET, "02:10") && !in_span(QUIET, "07:00") && !in_span("", "02:10"));
        let night = json!({"quiet": "00:00-24:00"});
        assert_eq!(of(4, &night, 0.0), Manner { pop: false, sound: false });
        assert_eq!(of(1, &night, 0.0), Manner { pop: true, sound: true });
    }

    #[test]
    fn sound_follows_the_setting() {
        let day = |s: &str| json!({"quiet": "", "sound": s});
        assert!(of(3, &day("all"), 0.0).sound && !of(4, &day("all"), 0.0).sound);
        assert!(!of(3, &day("ask"), 0.0).sound && of(1, &day("ask"), 0.0).sound);
        assert!(!of(1, &day("off"), 0.0).sound);
    }
}

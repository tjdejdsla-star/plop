//! 폰과 이어지지 않는 것을 사람에게 알린다(server/diag.py 의 check_links). 짝지은 폰이 있을 때만 본다.
use super::{of, relay};
use crate::diag::{self, Problem};
use crate::prelude::*;

/// 이만큼 이어서 붙지 못했을 때만 알린다. 자리를 옮기거나 잠깐 끊긴 것은 스스로 다시 붙는다.
const LONG: f64 = 600.0;

/// 1분마다. 풀린 것은 내린다.
pub fn look(app: &A) {
    let Some(link) = of(app) else { return };
    let paired = link.paired();
    let relay = link.health.lock().down_for(LONG).filter(|_| paired && relay::may_dial()).map(plain);
    let relay = relay.map(|why| format!("외부에서 폰으로 접속하는 연결(중계)이 끊겨 있어요({why}). 같은 Wi-Fi 에서는 그대로 쓸 수 있어요."));
    let push = link.unsent.lock().filter(|_| paired);
    let push = push.map(|why| format!("아이폰 푸시를 보내지 못했어요({why}). 앱을 한 번 열면 기기 번호가 새로 와요."));
    for (id, name, say) in [("link:relay", "폰 연결", relay), ("link:push", "아이폰 푸시", push)] {
        match say {
            Some(say) => diag::raise(app, Problem { id: id.into(), kind: "link", name: name.into(), say, fix: None }),
            None => diag::clear(app, id),
        }
    }
}

fn plain(error: &str) -> &'static str {
    match error.split([':', '-']).nth(1) {
        Some("refused") => "중계가 받지 않아요",
        Some("unreachable") => "중계 서버에 연결되지 않아요",
        _ => "다른 곳에서 같은 키를 사용 중이에요",
    }
}

#[cfg(test)]
mod tests {
    use super::super::relay::Health;
    use super::*;

    #[test]
    fn a_short_break_is_not_a_worry() {
        let mut h = Health::default();
        h.now(false, Some("relay-unreachable: x".into()));
        assert_eq!((h.down_for(0.0), h.down_for(60.0)), (Some("relay-unreachable: x"), None));
        h.now(true, None);
        assert_eq!(h.down_for(0.0), None);
        h.now(false, None);
        assert_eq!(h.down_for(0.0), None);
    }

    #[test]
    fn reasons_are_told_in_plain_words() {
        assert_eq!(plain("relay-refused-403: Forbidden"), "중계가 받지 않아요");
        assert_eq!(plain("relay-unreachable: IO error"), "중계 서버에 연결되지 않아요");
        assert_eq!(plain("replaced"), "다른 곳에서 같은 키를 사용 중이에요");
    }
}

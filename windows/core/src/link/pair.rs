//! 새 기기를 잇는 표(QR, 연결 주소). 한 번만 쓴다(server/link.py 의 start_pairing, qr_text).
use super::home::{self, Home};
use super::noise;
use crate::prelude::*;

/// 앞에 두고 찍는 폰은 10분이면 된다. 다른 곳의 컴퓨터에 붙여 넣을 주소는 거기까지 가는 동안 살아 있어야 한다
const PHONE: f64 = 600.0;
const COMPUTER: f64 = 86400.0;

pub struct Ticket {
    word: String,
    until: f64,
    /// 다른 컴퓨터에서 쓸 주소인가. 화면은 QR 대신 주소를 보인다
    far: bool,
}

impl Ticket {
    pub fn new(far: bool) -> Ticket {
        Ticket { word: noise::b64(&noise::random::<16>()), until: now() + if far { COMPUTER } else { PHONE }, far }
    }

    /// 남은 때(초).
    pub fn left(&self) -> f64 {
        (self.until - now()).max(0.0)
    }

    pub fn alive(&self) -> bool {
        now() <= self.until
    }

    pub fn fits(&self, word: &str) -> bool {
        self.alive() && noise::same(self.word.as_bytes(), word.as_bytes())
    }

    /// 화면에 그릴 것.
    pub fn show(&self, home: &Home, relay: &str, hints: &[String]) -> Value {
        json!({"qr": self.qr(home, relay, hints), "expires_in": self.left() as i64, "for": if self.far { "computer" } else { "phone" }})
    }

    fn qr(&self, home: &Home, relay: &str, hints: &[String]) -> String {
        let mut q = format!(
            "plop://pair#v=1&k={}&r={}&t={}&u={}&n={}",
            noise::b64(&home.public),
            home.room,
            self.word,
            url_part(relay).replace("%3A", ":").replace("%2F", "/"),
            url_part(&home::pc_name())
        );
        if !hints.is_empty() {
            q.push_str("&l=");
            q.push_str(&hints.join(","));
        }
        q
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_fits_only_its_own_word_until_it_expires() {
        let mut t = Ticket::new(false);
        let word = t.word.clone();
        assert_eq!(noise::unb64(&word).unwrap().len(), 16);
        assert!(t.fits(&word) && !t.fits("other") && !t.fits(""));
        t.until = now() - 1.0;
        assert!(!t.fits(&word));
    }
}

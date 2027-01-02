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

    pub(super) fn awaits_computer(&self) -> bool {
        self.far && self.alive()
    }

    pub fn fits(&self, word: &str) -> bool {
        self.alive() && noise::same(self.word.as_bytes(), word.as_bytes())
    }

    /// 화면에 그릴 것.
    pub fn show(&self, home: &Home, relay: &str, hints: &[String]) -> Value {
        let mut qr = address(home, &self.word, relay, hints);
        if self.far {
            // 처음 만든 시각을 기준으로 한다. 이 값은 붙여 넣은 쪽의 안내에만 쓴다.
            qr.push_str(&format!("&until={}", self.until.ceil() as i64));
        }
        json!({"qr": qr, "expires_in": self.left() as i64, "for": if self.far { "computer" } else { "phone" }})
    }
}

/// 폰이 읽을 주소. 표(QR)와 계정으로 건네는 말(family)이 같은 꼴을 쓴다.
pub fn address(home: &Home, word: &str, relay: &str, hints: &[String]) -> String {
    // 옆에 다른 판이 함께 깔려 있으면 폰 카메라가 그 판을 열지 않게, 이 앱의 주소 앞말을 쓴다
    let scheme = std::env::var("PLOP_SCHEME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "plop".into());
    let mut q = format!(
        "{scheme}://pair#v=1&k={}&r={}&t={word}&u={}&n={}",
        noise::b64(&home.public),
        home.room,
        url_part(relay).replace("%3A", ":").replace("%2F", "/"),
        url_part(&home::pc_name())
    );
    if !hints.is_empty() {
        q.push_str("&l=");
        q.push_str(&hints.join(","));
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_ticket_lasts_one_day_and_reading_it_again_does_not_extend_it() {
        let t = Ticket::new(true);
        let phone = Ticket::new(false);
        let later = now() + 4.0 * 3600.0;
        crate::util::clock::stand_at(later);
        assert!(t.awaits_computer() && t.fits(&t.word));
        assert!(!phone.fits(&phone.word));
        assert!((t.left() - 20.0 * 3600.0).abs() < 2.0);
        crate::util::clock::stand_at(later + 20.0 * 3600.0 + 1.0);
        assert!(!t.awaits_computer() && !t.fits(&t.word));
        crate::util::clock::back();
    }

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

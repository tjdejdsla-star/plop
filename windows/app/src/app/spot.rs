//! 창이 갈 자리: 어느 컴퓨터의 plop 에서 어디를 여는가. 알림과 트레이가 글 하나로 건넨다.
//!
//! ```text
//! ""                지금 쓰는 컴퓨터를 그대로
//! "ask:12"          이 PC 의 그 자리(plop 이 내는 알림이 쓰는 글)
//! "@|"              이 PC 의 첫 화면
//! "@집 PC|thread:3" 집 PC 의 그 자리
//! ```

#[derive(Debug, PartialEq)]
pub enum At {
    /// 지금 쓰는 컴퓨터
    Same,
    Here,
    Far(String),
}

#[derive(Debug, PartialEq)]
pub struct Spot {
    pub at: At,
    /// 그 화면 안의 자리. "" 이면 첫 화면
    pub key: String,
}

impl Spot {
    pub fn read(text: &str) -> Spot {
        // 컴퓨터의 이름에는 | 가 들 수 있지만 자리에는 없다
        let (at, key) = match text.strip_prefix('@').and_then(|t| t.rsplit_once('|')) {
            Some(("", key)) => (At::Here, key),
            Some((name, key)) => (At::Far(name.into()), key),
            None if text.is_empty() => (At::Same, ""),
            None => (At::Here, text),
        };
        Spot { at, key: key.into() }
    }

    pub fn far(name: &str, key: &str) -> String {
        format!("@{name}|{key}")
    }
}

/// 이 PC 의 첫 화면.
pub const HOME: &str = "@|";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_names_the_computer_and_the_place() {
        let spot = |at, key: &str| Spot { at, key: key.into() };
        assert_eq!(Spot::read(""), spot(At::Same, ""));
        assert_eq!(Spot::read("ask:12"), spot(At::Here, "ask:12"));
        assert_eq!(Spot::read(HOME), spot(At::Here, ""));
        assert_eq!(Spot::read(&Spot::far("집|PC", "thread:3")), spot(At::Far("집|PC".into()), "thread:3"));
    }
}

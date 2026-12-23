//! 글이 정해진 명령 하나뿐인지 가리기(server/plain.py). "알림 소리 바꿔 줘"는 바로 움직이고,
//! "그 언어 어디서 배워?"처럼 다른 낱말이 섞이면 뜻이 달라지니 대화 AI 가 읽는다.
use super::{has, sub};
use fancy_regex::Regex;
use std::sync::LazyLock;

rx! {
    ASKING = r"줄\s*수\s*(?:있어|있니|있나|있을까)(?:요)?|고\s*싶(?:어|은데|네|다)(?:요)?";
    /// 없는 셈 치는 낱말 하나: 부르는 말, 꾸미는 말, 조사, 부탁하는 말끝
    FILLER = r"(?i)^(?:(?:plop|플롭)(?:아|야|이|은|에서)?|야|좀|지금|바로|당장|얼른|빨리|다시|한번|한|번|이제|그냥|은|는|이|가|을|를|도|의|에|에서|에다|로|으로|랑|이랑|와|과|하고|(?:해|하|돼|되)?(?:줘|줘라|주세요|줄래|주라|줄게|봐|봐줘|자|기|지|라|나|면돼)?(?:요)?)$";
}

/// 뜻 있는 말(무엇을, 어떻게)을 걷어 낸 나머지가 조사와 말끝뿐인가.
pub fn only_filler(rest: &str) -> bool {
    let rest = sub(&ASKING, rest, " ");
    rest.split(|c: char| c.is_whitespace() || ".,!?~？！".contains(c)).filter(|w| !w.is_empty()).all(|w| has(&FILLER, w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_and_endings_carry_no_meaning() {
        for rest in ["을 좀 줘", "플롭아,   에서   주세요!", " 고 싶어요", "  해 줄래?", ""] {
            assert!(only_filler(rest), "{rest}");
        }
        assert!(!only_filler("그   배워?") && !only_filler("엄마한테  줘"));
    }
}

//! 시안을 몇 개 만들 일인가(server/drafts.py 의 want). 글에 분명히 적힌 것이 나누는 AI 의 판단을 이긴다.
use crate::conf;
use crate::util::*;
use regex::Regex;
use std::sync::LazyLock;

const MAX: i64 = 5;

macro_rules! rx {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}

rx!(
    NO,
    r"시안\s*(은|는)?\s*(없이|빼고|말고|필요\s*없)|하나만\s*(만들|해|써|그려)|바로\s*(만들어|써|그려|해)\s*줘?\s*$|한\s*개만|한\s*가지만|그대로\s*(만들|해)"
);
rx!(
    COUNT,
    r"(?:시안|안|버전|가지|종류|후보)\s*(?:을|를)?\s*([2-5]|두|세|네|다섯)\s*(?:개|가지|종류|안)?|([2-5]|두|세|네|다섯)\s*(?:개|가지|종류)\s*(?:의\s*)?(?:시안|안|버전|후보)"
);
rx!(ASK, r"시안|여러\s*(안|개|가지|버전)|후보\s*(를|을)?\s*(몇|여러)|골라\s*볼|고를\s*수|비교해\s*볼");
// 시안을 새로 내 달라는 말. "시안 고르기 오류" 같은 말은 아니다
rx!(ASK_NEW, r"시안\s*(?:을|으로)?\s*(?:보여|만들|내\s*줘|부탁)|여러\s*(?:안|후보).*고르");
// 사람이 보고 취향으로 고를 만한 것을 새로 만드는 말
rx!(
    MAKE,
    r"(디자인|로고|포스터|배너|썸네일|표지|아이콘|캐릭터|일러스트|그림|이미지|화면|홈\s*화면|페이지|랜딩|카드|명함|초대장|안내장|현수막|슬로건|카피|문구|제목|이름|네이밍|이름표|캘리|레이아웃|색\s*조합|팔레트|테마|모양|스타일|목업|시안|소리|효과음|음악|징글)[^.?!\n]{0,14}?(만들|그려|짜\s*줘|지어|뽑아|디자인|잡아|꾸며|바꿔\s*줘|새로|구상)"
);
rx!(NOT, r"고쳐|수정|버그|오류|에러|안\s*돼|안\s*되|찾아|알아봐|조사|요약|정리|번역|계산|비교\s*표|설치|올려|보내|백업|삭제|지워|옮겨|켜|꺼|확인해|점검|분석");
rx!(FIX, r"고쳐|수정|버그|오류|에러|안\s*돼|안\s*되");

/// 기본 시안 수(설정 sian.n).
fn usual() -> i64 {
    conf::get()["sian"]["n"].as_i64().filter(|n| (2..=MAX).contains(n)).unwrap_or(3)
}

/// 만드는 일이면 말하지 않아도 시안을 내나(설정 sian.auto).
fn auto() -> bool {
    conf::get()["sian"]["auto"] != false
}

/// 글에 적힌 수(2~5).
fn said(text: &str) -> Option<i64> {
    let c = COUNT.captures(text)?;
    let word = c.get(1).or(c.get(2))?.as_str();
    [("두", 2), ("세", 3), ("네", 4), ("다섯", 5)].iter().find(|x| x.0 == word).map(|x| x.1).or_else(|| word.parse().ok())
}

/// 시안을 새로 내 달라고 분명히 한 말이면 몇 개. 이어 시키는 말과 고치는 말에서는 이것만 본다.
pub fn asked(text: &str) -> i64 {
    match said(text).filter(|_| text.contains("시안")) {
        Some(n) => n,
        None if ASK_NEW.is_match(text) => usual(),
        None => 0,
    }
}

/// 만들 시안의 수. 0 이면 시안 없이. planner 는 나누는 AI 가 적은 수.
pub fn count(text: &str, planner: Option<i64>) -> i64 {
    if NO.is_match(text) {
        return 0;
    }
    if FIX.is_match(text) {
        return asked(text);
    }
    if let Some(n) = said(text) {
        return n;
    }
    if ASK.is_match(text) {
        return usual();
    }
    match planner {
        _ if !auto() => 0,
        Some(n) if n <= 0 => 0,
        Some(n) => n.clamp(2, MAX),
        None if MAKE.is_match(text) && !NOT.is_match(text) => usual(),
        None => 0,
    }
}

/// 정해 둔 수. 정한 적이 없으면(예약처럼 나누기를 거치지 않은 일) 글을 보고 정한다.
pub fn of(s: &crate::store::Store, j: &crate::store::Row) -> i64 {
    match s.get(&format!("drafts:want:{}", j.i("id"))) {
        serde_json::Value::Null => count(&format!("{}\n{}", j.s("raw"), j.s("title")), None),
        v => int(&v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_decide_how_many() {
        crate::temp::shared_data("drafts");
        assert_eq!(count("포스터 시안 네 개 만들어 줘", Some(0)), 4);
        assert_eq!(count("로고 후보를 여러 개 보여 줘", None), 3);
        assert_eq!(count("가게 로고 만들어 줘", None), 3);
        assert_eq!(count("가게 로고 하나만 만들어 줘", Some(3)), 0);
        assert_eq!(count("로고 파일 찾아서 정리해 줘", None), 0);
        assert_eq!(count("안내문 초안 써 줘", Some(9)), 5);
        assert_eq!(count("시안 고르기 화면 오류 고쳐 줘", None), 0);
        assert_eq!(count("첫 화면이 안 돼, 시안을 만들어 줘", None), 3);
    }

    #[test]
    fn a_later_word_asks_for_drafts_only_when_it_says_so() {
        crate::temp::shared_data("drafts");
        assert_eq!(asked("A 시안 제목을 크게 해 줘"), 0);
        assert_eq!(asked("다른 시안 세 개 더 보여 줘"), 3);
        assert_eq!(asked("시안으로 만들어 줘"), 3);
    }
}

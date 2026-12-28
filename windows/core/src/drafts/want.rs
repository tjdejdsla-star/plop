//! 시안을 몇 개 만들 일인가(server/drafts.py 의 want). 글에 분명히 적힌 것이 나누는 AI 의 판단을 이긴다.
use crate::conf;
use regex::Regex;
use std::sync::LazyLock;

const MAX: i64 = 5;

macro_rules! rx {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}

// 파일이나 후보의 개수와 사용자가 고르겠다는 디자인의 개수는 다르다.
// 아래 규칙은 원문에 분명한 단서가 있을 때만 나누기 판단을 보완한다.
rx!(
    NO,
    r"(?i)시안\s*(?:은|는|을)?\s*(?:없이|빼고|말고|필요\s*없|생략)|하나만|(?:^|[\s,.(]|딱|오직)(?:한|1)\s*(?:개|가지|장|안|편|벌|쪽|페이지|화면|파일|곳)(?:만|에|으로|로|에서|짜리|\s*만들|\s*보여|\s*담|$)|(?:시안|페이지|파일|화면|결과물|html)\s*(?:을|를|은|는)?\s*(?:하나|(?:한|1)\s*(?:장|개|가지|벌|쪽))|(?:단일|하나의)\s*(?:파일|화면|시안|페이지|html)|(?:^|[\s,.(]|딱|오직)(?:한|1)\s*(?:장|개|페이지|벌|편|쪽)\s*(?:의\s*)?(?:짜리|시안|웹\s*페이지|html|그림|파일)|바로\s*(?:만들어|써|그려|해)\s*줘?\s*$|그대로\s*(?:만들|해)|\b(?:single|one)\s+(?:file|page|mockup|version|prototype|screen)\b"
);
rx!(
    OUTSIDE,
    r"(?:시안|디자인|목업|버전)\s*(?:을|를)?\s*(?:[6-9]|[1-9]\d+|여섯|일곱|여덟|아홉|열)\s*(?:개|가지|장|종|안)|(?:[6-9]|[1-9]\d+|여섯|일곱|여덟|아홉|열)\s*(?:개|가지|장|종)\s*(?:의\s*)?시안"
);
rx!(
    COUNT,
    r"(?:(?:시안|디자인|레이아웃|배치안|로고|버전|목업|컨셉|콘셉트)|(?:(?:디자인|화면|배치|로고)\s*후보))\s*(?:을|를|은|는)?\s*([2-5]|두|세|네|다섯)\s*(?:개|가지|종류|종|장|안)|(?:^|[^\d])([2-5]|두|세|네|다섯)\s*(?:개|가지|종류|종|장|안)\s*(?:의\s*)?(?:시안|디자인|레이아웃|배치안|로고|버전|목업|컨셉|콘셉트)|(?:^|[\s,])([2-5]|두|세|네|다섯)\s*안(?:\s|으로|을|만|$)"
);
rx!(
    ASK_NEW,
    r"시안\s*(?:을|으로)?\s*(?:다시\s*)?(?:보여|만들|내\s*줘|부탁|준비|제안|그려)|(?:여러|다른|다양한)\s*(?:시안|디자인|레이아웃|목업|안(?:을|\s|$))|(?:시안|디자인|로고\s*후보|목업)\s*(?:을|를|은|는)?\s*(?:여러|몇|다양)"
);
rx!(
    VISUAL,
    r"(?i)(?:화면|페이지|웹|앱|레이아웃|디자인|배치|플레이어|ui|ux|html)\s*(?:의\s*)?(?:디자인|시안|배치안|버전|레이아웃|목업)|(?:디자인|화면|배치|레이아웃|페이지)\s*(?:을|를|은|는)?\s*(?:여러|[2-5]|두|세|네|다섯)\s*(?:개|안|가지|장|종)|(?:서로\s*)?다른\s*(?:화면|배치|디자인|레이아웃)|(?:[2-5]|두|세|네|다섯)\s*(?:개|가지|장)\s*(?:의\s*)?(?:화면|디자인|배치|레이아웃|목업)"
);
rx!(
    CONTENT,
    r"(?i)효과음|알림음|버튼\s*소리|소리|음색|사운드|음원|음향|오디오|들어\s*(?:보|볼|봐)|들려|미리\s*듣|기능\s*(?:비교|확인|테스트)|자료\s*(?:모음|목록)|후보\s*(?:목록|리스트)|(?:몇|여러|[0-9]+|두|세|네|다섯)\s*(?:개|가지|종류)\s*(?:의\s*)?(?:항목|버튼|효과|곡|제품|링크|사진|질문|예시|문구|제목|이름)|(?:이름|문구|제목|링크|사진|예시|질문|자료|맛집|상품|제품)\s*(?:후보|몇|여러|[0-9]+|두|세|네|다섯)|\b(?:sounds?|audio|sfx|listen|audition)\b"
);
rx!(
    TRY,
    r"(?i)직접\s*(?:눌러|써|해|조작|입력)|버튼.{0,15}(?:눌리|눌러|누르)|눌러\s*(?:보|볼|봐|지)|작동하는|동작하는|인터랙티브|체험|시뮬레이터|프로토타입|(?:한데|함께)\s*모아|모아서\s*(?:비교|보여)|비교\s*표|[a-z]*interactive\b"
);
rx!(FIX, r"고쳐|수정|버그|오류|에러|안\s*돼|안\s*되");
rx!(
    MAKE,
    r"(?:디자인|로고|포스터|배너|썸네일|표지|아이콘|캐릭터|일러스트|명함|초대장|현수막|레이아웃|색\s*조합|팔레트|테마|목업)[^.?!\n]{0,14}?(?:만들|그려|짜\s*줘|지어|뽑아|디자인|잡아|꾸며|구상)"
);
rx!(NOT, r"찾아|알아봐|조사|요약|정리|번역|계산|비교\s*표|설치|올려|보내|백업|삭제|지워|옮겨|켜|꺼|확인해|점검|분석");

/// 기본 시안 수(설정 sian.n).
fn usual() -> i64 {
    conf::get()["sian"]["n"].as_i64().filter(|n| (2..=MAX).contains(n)).unwrap_or(3)
}

/// 만드는 일이면 말하지 않아도 시안을 내나(설정 sian.auto).
fn auto() -> bool {
    conf::get()["sian"]["auto"] != false
}

/// 한 결과로 묶는 일. 비교할 내용과 비교 화면 자체를 구별한다.
pub(super) fn direct(text: &str) -> bool {
    NO.is_match(text)
        || OUTSIDE.is_match(text)
        || (CONTENT.is_match(text) && !VISUAL.is_match(text))
        || (TRY.is_match(text) && !VISUAL.is_match(text) && said(text).is_none())
}

pub(super) fn said(text: &str) -> Option<i64> {
    let caps = COUNT.captures(text)?;
    let word = caps.iter().skip(1).flatten().next()?.as_str();
    [("두", 2), ("세", 3), ("네", 4), ("다섯", 5)].iter().find(|x| x.0 == word).map(|x| x.1).or_else(|| word.parse().ok())
}

/// 원문의 명시적인 개수와 별도 시안 요청만 이어 하는 일에도 반영한다.
pub fn asked(text: &str) -> i64 {
    if direct(text) {
        return 0;
    }
    said(text).filter(|_| text.contains("시안") || VISUAL.is_match(text)).or_else(|| ASK_NEW.is_match(text).then(usual)).unwrap_or(0)
}

/// 0은 시안 고르기 없이 요청한 형식으로 마무리하는 일이다.
pub fn count(text: &str, planner: Option<i64>) -> i64 {
    if direct(text) {
        return 0;
    }
    if FIX.is_match(text) {
        return asked(text);
    }
    if let Some(n) = said(text) {
        return n;
    }
    if ASK_NEW.is_match(text) {
        return usual();
    }
    match planner {
        _ if !auto() => 0,
        Some(n) if n < 2 => 0,
        Some(n) => n.min(MAX),
        None if MAKE.is_match(text) && !NOT.is_match(text) => usual(),
        None => 0,
    }
}

pub(super) fn request(j: &crate::store::Row) -> &str {
    j.os("raw").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| j.s("title"))
}

/// 제목은 원문이 없을 때만 사용한다. 예전 예약의 수가 남아 있어도 원문의 한 장 지시가 우선한다.
pub fn of(s: &crate::store::Store, j: &crate::store::Row) -> i64 {
    let text = request(j);
    let stored = s.get(&format!("drafts:want:{}", j.i("id")));
    count(text, stored.as_i64())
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

    #[test]
    fn compare_the_thing_the_user_wants_to_judge() {
        crate::temp::shared_data("drafts");
        for (request, plan, n) in [
            ("알림과 버튼에 어울리는 효과음 몇 가지를 골라 직접 눌러서 들어 볼 수 있게 해 줘", 3, 0),
            ("버튼·탭이 실제로 눌러지는 손그림 웹 시안 한 장으로 만들어 줘", 3, 0),
            ("효과음 시안 세 개를 들려 줘", 3, 0),
            ("알림 소리 후보 3개, 한 화면에서 재생", 3, 0),
            ("여러 가지 기능을 비교해 볼 수 있는 버튼 만들어 줘", 0, 0),
            ("문구 후보 3개 뽑아줘", 3, 0),
            ("세 가지 질문이 있는 한 페이지를 만들어 줘", 3, 0),
            ("화면 시안 3개를 한 파일에 모아서 비교하게 해 줘", 3, 0),
            ("버튼 눌러 보는 손그림 시안 만들어 줘", 3, 0),
            ("하나의 HTML에 세 가지 자료를 정리해 줘", 3, 0),
            ("포스터 시안 12개 만들어 줘", 3, 0),
            ("음원 재생 페이지를 만들고 싶어", 3, 0),
            ("Let me listen to several audio samples", 3, 0),
            ("세 가지 챕터를 다루는 보고서야", 0, 0),
            ("앞에서 쓴 대화 정리해줘", 1, 0),
            ("이 화면 시안에서 한 줄 더 넣어 줘", 0, 0),
            ("정돈된 대화 화면 시안 5개 준비해줘", 0, 5),
            ("대화 기록을 읽기 좋은 다섯 가지 시안으로 보여줘", 0, 5),
            ("재생할 효과음은 같게 하고 플레이어 디자인 시안 두 개", 0, 2),
            ("효과음 듣기 화면의 디자인을 세 가지로", 0, 3),
            ("카드 레이아웃 두 가지 만들어 줘", 0, 2),
            ("서로 다른 시안 네 장을 먼저 보여 줘", 3, 4),
            ("탭이 눌러지는 손그림 화면 시안 두 개", 3, 2),
            ("두 안을 만들어서 보여 줘", 0, 2),
            ("정돈한 화면에 적용할 디자인 두 가지", 3, 2),
            ("단순한 화면으로 디자인 시안 네 가지", 3, 4),
            ("한 화면에 버튼 디자인 세 가지를 모아 줘", 3, 0),
            ("1개 파일로 시안 네 장을 보여줘", 3, 0),
        ] {
            assert_eq!(count(request, Some(plan)), n, "{request}");
        }
        assert_eq!(asked("이번엔 소리만 골라 듣는 시안 한 장으로 만들어 줘"), 0);
        assert_eq!(asked("시안 없이 하나만 만들어 줘"), 0);
        assert_eq!(asked("화면 시안 5개 더 내줘"), 5);
    }
}

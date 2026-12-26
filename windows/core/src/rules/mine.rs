//! 사람이 몸으로 직접 할 일과, plop 에 대한 의견을 낱말로 가른다. 확실할 때만 그렇다고 하고 나머지는 AI 가 가른다.
use super::*;

/// "할 일" 이라고 짚은 말.
const TD: &str = r"(내\s*|나의\s*)?할\s*일\s*(목록|리스트)?";
const PUT: &str = r"(추가|넣|올려|올리|적어|적|등록|담아|담|저장|남겨)";
const WHEN: &str = r"((오늘|내일|모레|이번\s*주|다음\s*주|담주|주말|이따|나중에|[월화수목금토일]요일)\s*(의|에)?\s*)?";

macro_rules! td {
    ($($name:ident = $pat:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(&$pat.replace("{TD}", TD).replace("{PUT}", PUT).replace("{WHEN}", WHEN)).unwrap()
        });)*
    };
}

td! {
    HEAD_ONLY = r"(?i)^\s*(\[\s*{TD}\s*\]|{WHEN}{TD}|todo|to-?do)\s*[:：\-]?\s*$";
    TODO_HEAD = r"(?i)^\s*(\[\s*{TD}\s*\]|{WHEN}{TD}\s*[:：\-]|todo\s*[:：\-]?|{WHEN}{TD}(?=\s))\s*";
    TODO_ADD_FRONT = r"^\s*{TD}\s*(에|에다|로|으로)?\s*{PUT}[가-힣]*(\s*(줘|주세요|줄래|주라))?(\s*[:：]\s*|\s+)(?P<x>(?!(줘|주세요|줄래|주라)[\s.!~]*$).{2,})$";
    TODO_ADD_MID = r"^\s*{TD}\s*에\s*(?P<x>.+?)\s*(을|를|도)?\s*{PUT}[가-힣\s]*[.!~]*$";
    TODO_ADD_TAIL = r"\s*(을|를|도|은|는)?\s*{TD}\s*(에|에다|에다가|로|으로)\s*{PUT}[가-힣\s]*[.!~]*$";
    TODO_ADD_BARE = r"\s*(을|를|도|은|는)?\s*{TD}\s*(좀\s*)?{PUT}[가-힣]{0,4}(\s*(좀|줘|주세요|줄래|주라|둬|둬요|놔|놔줘|부탁해|부탁해요|부탁|해|해줘|해요|해주세요|하기|요))*[\s.!~]*$";
    TITLE_TAIL = r"\s*(을|를|도)?\s+{TD}\s*(에|에다|에다가|로|으로)?(\s*(좀\s*)?{PUT}[가-힣]{0,4}(\s*(좀|줘|주세요|줄래|주라|둬|놔|부탁해|부탁|해|해줘|해요|해주세요|요))*)?[\s.!~]*$";
    TITLE_HEAD = r"(?i)^\s*(\[\s*{TD}\s*\]|{TD}\s*[:：\-]|todo\s*[:：\-])\s*";
    // "독서 모임 일정 넣어 줘" → "독서 모임"
    TITLE_BOOK = r"\s*(일정|캘린더|달력|스케줄)\s*(에다가?|에|을|를|으로|로)?\s*(좀\s*)?(넣어|추가해|등록해|잡아|적어|올려)\s*(줘|주세요|줄래|주라|둬|놔)?[\s.!~]*$";
}

rx! {
    TODO_POINT = r"^\s*(오늘|내일|모레|이번\s*주|다음\s*주|담주|주말|이거|그거|저거|이것|그것|이건|그건|이걸|그걸|위에\s*거|위\s*내용|이\s*내용|사진\s*내용|이\s*사진|사진)?\s*(도|은|는|을|를)?\s*$";
    TODO_CLAUSE = r"(으면|하면|보면|라면|이면|려면|는데|지만|니까|아니라|해야지|돼야지|줘야지|하도록|하게)\s";
    TODO_TAIL = r"\s*(은|는)?\s*(내가|내|제가)\s*할\s*일(이야|임|이다|이에요|이요|로|이니까)?[\s.!~]*$";
    TODO_ANY = r"(?i)(^|[\s,(])할\s*일|^\s*todo\b";
    TODO_AI = r"(?i)(너|네|니|AI|에이전트|클로드|제미나이|플롭|plop)\s*\S{0,2}\s*할\s*일";
    TODO_ABOUT = r"할\s*일\s*(목록|리스트)?\s*(이|은|는|도|을|를|좀)?\s*(정리|보여|알려|뭐|뭘|몇|확인|많|없|남|너무|산더미|다\s*했|끝)";
    FOR_AI = r"(줘|주세요|줄래|주라|부탁)";
    DUTY = r"(해야|야)\s*(해|함|돼|된다|한다|지|겠|하는데)|할\s*것\s*$|잊지\s*말|까먹지|기억해|챙기기|하기\s*$|[가-힣]기\s*$";
    BODY = r"마트|장\s*보|반납|제출|내야|가야|가기|다녀|들러|들르|방문|참석|사야|사 ?오기|전화|연락|만나|챙기|챙겨|예약|결제|입금|송금|이체|병원|약속|서명|도장|빌리|돌려주|청소|빨래|운동|먹어야";
    HANDS = r"칠해|칠하|오려|오리기|붙여|붙이기|접어|접기|찍어|찍기|촬영|만져|가져|들고|옮기|설치|정리\s*정돈|치우";
    DESK_WORK = r"(?i)작성|초안|쓰기|써\s*(보기|두기|놓기)|만들|정리|조사|알아보|찾아보|요약|번역|계획서|보고서|기획|구상|안내문|공문|문서|자료|PPT|슬라이드|발표\s*자료|분석|검토|계산|편집|설계|문항|메일\s*(쓰|작성|초안)|답장|원고|시안|규칙표|목록\s*(만들|정리)|코드|코딩";
    EVENT = r"반납|제출|마감|상담|회의|미팅|면접|진료|치과|병원|약속|모임|출장|연수|방문|예약|결제|입금|송금|이체";
    PAST = r"(했|였|었|았|갔|왔|냈|샀|됐)(는데|어|음|다|지|잖아)[\s.!~]*$|(저번|지난)\s*주|어제|그저께";
    DESK_DUTY = r"(입력|등록|채점|출근|보고|검수|결재|확인)\s*해야\s*(해|돼|함|한다|겠어|지|해요|돼요)[.!~]*$";
    DESK_AI = r"(?i)(?:네가|니가|너가|당신|플롭|plop|AI|에이전트|시스템|프로그램|앱이|자동으로)";
    // 때가 적힌 말. 되풀이("매일 8시")는 할 일의 때가 아니라 예약이다
    TIMED = r"\d{1,2}\s*시|오늘|내일|낼|모레|글피|[월화수목금토일]요일|\d{1,2}\s*일|다음\s*주|이번\s*주|주말|\d{1,2}월|\d{1,2}/\d{1,2}";
    REPEATED = r"매일|매주|매달|매월|마다";
    FEEDBACK_HEAD = r"(?i)^\s*(플롭|plop)?\s*(에\s*대한\s*)?피드백\s*[:：\-]?\s*";
    ABOUT_PLOP = r"(?i)플롭|plop";
    MUST_END = r"해야\s*(해|함|돼|된다|한다|지|겠어|겠다|하는데)$";
    FORGET_END = r"\s*(잊지\s*말기|잊지\s*말자|잊지\s*마|까먹지\s*말기|까먹지\s*마)$";
    THERE_END = r"\s+(있어|있음|있다|있어요|있네)$";
    JOSA_END = r"(에|에서|까지|때|은|는)$";
}

/// "할 일" 만 적힌 머리 줄인가.
pub(super) fn is_todo_head(line: &str) -> bool {
    has(&HEAD_ONLY, line)
}

/// 누구의 할 일인지.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Todo {
    /// 내 할 일로 올려 달라는 말(제목)
    Mine(String),
    /// "할 일"이 들어 있지만 누구 몫인지 애매함
    Maybe(String),
    No,
}

/// 할 일로 올려 달라는 말인가.
pub fn todo(text: &str) -> Todo {
    let t = one_line(text);
    let long = |s: &str| s.trim().chars().count() >= 2;
    if !has(&TODO_ANY, &t) || has(&TODO_AI, &t) || t.chars().count() > 120 {
        return Todo::No;
    }
    let named = |re: &Regex| re.captures(&t).ok().flatten().and_then(|c| c.name("x").map(|m| m.as_str().to_string()));
    if let Some(x) = named(&TODO_ADD_FRONT).or_else(|| named(&TODO_ADD_MID)) {
        return Todo::Mine(x);
    }
    if has(&TODO_ADD_TAIL, &t) {
        let x = sub(&TODO_ADD_TAIL, &t, "");
        return if long(&x) { Todo::Mine(x) } else { Todo::No };
    }
    let about = has(&TODO_ABOUT, &t);
    if let Some((a, _)) = span(&TODO_ADD_BARE, &t).filter(|(a, _)| *a > 0 && !about) {
        let x = &t[..a];
        return if has(&TODO_POINT, x) || !long(x) { Todo::No } else { Todo::Mine(x.into()) };
    }
    if about || t.contains(['?', '？']) || has(&ASK_WORD, &t) {
        return Todo::No; // "할 일 뭐 남았어"는 목록을 묻는 말
    }
    if let Some((_, b)) = span(&TODO_HEAD, &t).filter(|(_, b)| long(&t[*b..])) {
        return Todo::Mine(t[b..].into());
    }
    if has(&TODO_TAIL, &t) && long(&sub(&TODO_TAIL, &t, "")) {
        return Todo::Mine(sub(&TODO_TAIL, &t, ""));
    }
    if t.chars().count() > 40 || has(&TODO_CLAUSE, &format!("{t} ")) {
        return Todo::No;
    }
    Todo::Maybe(t)
}

fn timed(t: &str) -> bool {
    has(&TIMED, t) && !has(&REPEATED, t)
}

/// 사람이 몸으로 직접 해야 하는 일로 보이는가.
pub fn is_mine(text: &str) -> bool {
    let t = strip_tag(text).0.trim();
    if todo(t) != Todo::No {
        return true;
    }
    if has(&FOR_AI, t) || asks_mark(t) || has(&PAST, t) || has(&ASK_WORD, t) {
        return false;
    }
    let n = t.chars().count();
    (n <= 64 && has(&DESK_DUTY, t) && !has(&DESK_AI, t) && timed(t))
        || (has(&DUTY, t) && has(&BODY, t))
        || (n <= 40 && has(&EVENT, t) && !has(&TASKISH, t) && !has(&WANT, t) && timed(t))
}

/// 손과 발로만 되는 일인가. AI 가 문서로 거들 수 있으면 아니다.
pub fn hands_only(text: &str) -> bool {
    (has(&BODY, text) || has(&HANDS, text)) && !has(&DESK_WORK, text)
}

/// plop 자체에 대한 의견인가.
pub fn is_feedback(text: &str) -> bool {
    let t = text.trim();
    let headed = span(&FEEDBACK_HEAD, t).is_some_and(|(_, b)| t[b..].trim().chars().count() >= 2);
    headed || (t.contains("피드백") && has(&ABOUT_PLOP, t) && !has(&FOR_AI, t))
}

/// 의견에서 "피드백:" 머리를 뗀 글.
pub fn feedback_text(text: &str) -> &str {
    let t = text.trim();
    match span(&FEEDBACK_HEAD, t).map(|(_, b)| t[b..].trim()) {
        Some(x) if !x.is_empty() => x,
        _ => t,
    }
}

/// 할 일 제목에서 부탁 말("할 일 등록", "할일에 추가해 줘")과 프로젝트 표시를 뗀다. 다 떼면 비면 그대로 둔다.
pub fn clean_title(title: &str) -> String {
    let mut s = one_line(strip_tag(title).0);
    for _ in 0..2 {
        let mut a = Some(sub(&TITLE_BOOK, &sub(&TITLE_HEAD, &s, ""), "").trim().to_string()).filter(|a| !a.is_empty()).unwrap_or_else(|| s.clone());
        if let Some((at, _)) = span(&TITLE_TAIL, &a).filter(|(at, _)| *at > 0) {
            let b = a[..at].trim_matches([' ', ',', '·', ':', '：', '-']).to_string();
            if b.chars().count() >= 2 && !has(&JOSA_END, &b) {
                a = b;
            }
        }
        if a == s {
            break;
        }
        s = a;
    }
    match s.trim_matches([' ', '.', '!', '?', '~', ':', '：', '-']) {
        "" => title.trim().to_string(),
        s => s.to_string(),
    }
}

/// 내 할 일로 적을 제목.
pub fn mine_title(text: &str) -> String {
    let bare = strip_tag(text).0;
    let s = match todo(bare) {
        Todo::Mine(x) | Todo::Maybe(x) => x,
        Todo::No => bare.to_string(),
    };
    let s = one_line(&s).trim_matches([' ', '.', '!', '?', '~', ':', '：', '-']).to_string();
    let s = sub(&THERE_END, &sub(&FORGET_END, &sub(&MUST_END, &s, "하기"), ""), "");
    match clean_title(&s) {
        s if s.is_empty() => "할 일".into(),
        s => head(&s, 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn my_own_chores_are_found() {
        for t in ["할 일에 우유 사기 추가해 줘", "내일 책 반납해야 해", "모레 치과 상담 있어", "할 일: 열쇠 반납", "마트 가기"]
        {
            assert!(is_mine(t), "{t}");
        }
        for t in ["표지 만들어 줘", "할 일 뭐 남았어?", "네가 할 일 정리해", "어제 책 반납했어", "매일 8시에 회의 자료 만들어 줘"]
        {
            assert!(!is_mine(t), "{t}");
        }
    }

    #[test]
    fn chore_titles_lose_the_asking_words() {
        assert_eq!(mine_title("할 일에 우유 사기 추가해 줘"), "우유 사기");
        assert_eq!(mine_title("내일 책 반납해야 해"), "내일 책 반납하기");
        assert_eq!(clean_title("회의 준비 할 일 등록해 줘"), "회의 준비");
        assert_eq!((clean_title("독서 모임 일정 넣어줘"), clean_title("일정 정리하기")), ("독서 모임".into(), "일정 정리하기".into()));
        assert_eq!(clean_title("일정 넣어 줘"), "일정 넣어 줘", "다 떼면 비므로 그대로 둔다");
    }

    #[test]
    fn feedback_is_about_the_app() {
        assert!(is_feedback("피드백: 글씨가 작아") && !is_feedback("보고서 피드백 정리해 줘"));
        assert_eq!(feedback_text("플롭 피드백: 글씨가 작아"), "글씨가 작아");
    }
}

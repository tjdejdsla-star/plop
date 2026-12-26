//! 말을 알아보는 자리(server/memo.py note_of·take, server/linkmemo.py is_memo_link): 담아 달라는 말인가, 담을 말은 무엇인가.
use crate::reading::link;
use fancy_regex::Regex;
use std::sync::LazyLock;

/// 담아 달라는 말: "메모장에 적어 둬", "저장해 줘".
const SAVE: &str = r"(?:(?:메모장?(?:에|에다)?|노트(?:에|에다)?|스크랩|보관함?(?:에)?)\s*(?:좀\s*)?(?:적어|써|넣어|담아|저장해|기록해|남겨|보관해|정리해|올려)\s*(?:줘|둬|놔|주세요|둘래|줄래)?|(?:나중에\s*(?:쓰게|보게|참고하게|꺼내\s*쓰게)\s*)?(?:메모|스크랩|저장|보관)\s*(?:해\s*(?:줘|둬|놔|주세요)|해줘|해둬|해놔|해))";

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(&$pat.replace("{SAVE}", SAVE)).unwrap());)* };
}

rx! {
    SAVES = r"(?i){SAVE}";
    // "메모: …", "메모장에 적어 줘: …"
    ADD = r"(?is)^\s*(?:이거\s*|이건\s*)?(?:메모장?(?:에|에다)?\s*(?:적어|써|넣어|저장해|기록해)\s*(?:줘|둬|놔|주세요)?|메모(?:해\s*(?:줘|둬|놔|주세요)|해줘|해둬|장)?)\s*[:：]\s*(.+)$";
    TAIL = r"(?i)\s*(?:라고|이라고|를|을)?\s*{SAVE}[\s.!~?？요]*$";
    THAT = r"^(?:이거|이건|이것|그거|저거|방금\s*것?|위\s*내용|이\s*내용)\s*";
    MAKES = r"만들|구현|적용|반영|고쳐|수정|코딩|보고서|계획서|번역|비교해";
    // 공유 단추가 붙이는 문구와 그림 글자는 말로 치지 않는다
    SHARED = r"(?i)Take a look!?|Check (?:this|it) out!?|Look at this!?|이\s*(?:GIF|핀|아이디어)(?:를|을)?\s*(?:확인해\s*)?보세요\.*|[\x{1F300}-\x{1FAFF}\x{2600}-\x{27BF}\x{FE0F}]";
    // 담으라는 말에 딸려 오는 낱말. 이 밖의 낱말이 있으면("바탕화면에 저장해 줘") 다른 일이다
    ALONG = r"(?i)나중에|이따|참고하게|참고할|보게|볼게|볼|쓰게|링크|주소|영상|동영상|글|기사|자료|사이트|페이지|이거|이것|이건|요거";
    KEEP = r"메모|저장|보관|적어\s*(둬|두|놔|놓)|담아\s*(둬|두|놔|놓)|기억해|나중에\s*(볼|보게|읽)";
    ASKING = r"줄\s*수\s*(?:있어|있니|있나|있을까)(?:요)?|고\s*싶(?:어|은데|네|다)(?:요)?";
    FILL = r"(?i)^(?:(?:plop|플롭)(?:아|야|이|은|에서)?|야|좀|지금|바로|당장|얼른|빨리|다시|한번|한|번|이제|그냥|은|는|이|가|을|를|도|의|에|에서|에다|로|으로|랑|이랑|와|과|하고|(?:해|하|돼|되)?(?:줘|줘라|주세요|줄래|주라|줄게|봐|봐줘|자|기|지|라|나|면\s*돼)?(?:요)?)$";
}

fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

fn sub(re: &Regex, s: &str, to: &str) -> String {
    re.replace_all(s, to).into_owned()
}

/// 담으라는 말을 뗀 나머지.
pub fn without_save(text: &str) -> String {
    sub(&SAVES, text, " ")
}

/// 링크만 던졌나. 공유 단추가 붙인 문구와 구두점은 말로 치지 않는다.
pub fn thrown(text: &str) -> bool {
    !link::find(text).is_empty() && sub(&SHARED, &link::rest(text), "").chars().all(|c| !c.is_alphanumeric())
}

/// 링크와 함께 "메모장에 적어 둬"처럼 담아 달라고 한 말인가. only 면 그 말뿐일 때만.
pub fn asks_to_keep(text: &str, only: bool) -> bool {
    let rest = link::rest(text);
    if link::find(text).is_empty() || rest.is_empty() || has(&MAKES, &rest) || !has(&SAVES, &rest) {
        return false;
    }
    let left = sub(&ASKING, &sub(&ALONG, &without_save(&rest), " "), " ");
    !only || left.split(|c: char| c.is_whitespace() || ".,!?~？！".contains(c)).filter(|w| !w.is_empty()).all(|w| has(&FILL, w))
}

/// 일을 시키면서 그 주소를 담아 두라고도 했나. 주소 속 글자는 말이 아니다.
pub fn wants_keep(text: &str) -> bool {
    has(&KEEP, &link::rest(text))
}

/// "메모: …" 라고 또렷이 짚은 글.
pub fn marked(text: &str) -> Option<String> {
    let c = ADD.captures(text).ok()??;
    Some(c[1].trim().to_string()).filter(|x| x.chars().count() >= 2)
}

/// "…라고 메모해 둬"에서 적을 글. 가리키기만 한 말("이거 메모해 둬")이면 None.
pub fn noted(text: &str) -> Option<String> {
    let m = TAIL.find(text).ok()??;
    let body = text[..m.start()].trim_matches([' ', '.', ',', ':', ';', '"', '\'']).to_string();
    (sub(&THAT, &body, "").chars().count() >= 6).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_given_as_work_is_kept_only_when_told_so() {
        assert!(wants_keep("요약하고 메모해 둬 https://a.com") && wants_keep("정리해 줘. 나중에 볼 거야 https://a.com"));
        assert!(!wants_keep("이 설문 대신 채워 줘 https://forms.gle/abc") && !wants_keep("열어 줘 https://a.com/메모"));
    }

    #[test]
    fn only_a_bare_link_is_kept_in_silence() {
        for yes in ["https://a.kr/x", "https://a.kr/x , https://b.kr", "Take a look! https://pin.it/abc 📌", "이 핀을 확인해 보세요... https://pin.it/abc"]
        {
            assert!(thrown(yes), "{yes}");
        }
        for no in ["https://a.kr/x 이거 뭐야?", "요약해 줘 https://a.kr/x", "링크 없는 말"] {
            assert!(!thrown(no), "{no}");
        }
    }

    #[test]
    fn asking_to_keep_a_link_is_told_from_other_work() {
        assert!(asks_to_keep("https://a.kr/x 메모장에 적어 둬", true));
        assert!(asks_to_keep("이 영상 나중에 보게 저장해 줘 https://a.kr/x", true));
        assert!(!asks_to_keep("https://a.kr/x 바탕화면에 저장해 줘", true) && asks_to_keep("https://a.kr/x 바탕화면에 저장해 줘", false));
        assert!(!asks_to_keep("https://a.kr/x 표로 만들어서 저장해 줘", false));
        assert!(!asks_to_keep("https://a.kr/x", false) && !asks_to_keep("저장해 줘", false));
    }

    #[test]
    fn a_note_is_the_words_without_the_asking() {
        assert_eq!(marked("메모: 여름에 제주 걷기").as_deref(), Some("여름에 제주 걷기"));
        assert_eq!(marked("메모장에 적어 줘: 첫 줄\n둘째 줄").as_deref(), Some("첫 줄\n둘째 줄"));
        assert_eq!(marked("메모장 앱 만들어 줘"), None);
        assert_eq!(noted("여름에 제주 걷기라고 메모해 둬").as_deref(), Some("여름에 제주 걷기"));
        assert_eq!(noted("이거 메모해 둬"), None);
    }
}

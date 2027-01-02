//! 올리기에 관한 말을 읽는다: 올려 달라고 했나, 결과가 올리지 않았다고 하나, 어디로 가나.
use crate::conf;
use crate::util::*;
use regex::Regex;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    LINE = r"(?m)^\s*올리기\s*[:：]\s*(.+)$";
    NONE = r"^(없음|없어요|없습니다|다 올림|올렸음|올렸어요|끝)";
    STAGE = r"(?m)^\s*\[(?:검토|보고|단계\s*\d+)\]\s*$";
    REVIEWED = r"(?m)^\s*검토(?:\s*확인)?\s*[:：].*$";
    MISSED = r"(?m)^\s*못 한 것\s*[:：]\s*(\S.*)$";
    SAME = r"(?m)^\s*바뀐\s*것\s*[:：]\s*(없음|없어요|없습니다)\s*$";

    // 부탁에 올리라는 말이 있나. 배포를 이름으로 쓴 말과 일 목록에 올리라는 말은 먼저 걷어 낸다
    SAID = r"(?i)올려|올리자|올리고|올릴래|올리기|배포|푸시|\bpush\b|(운영|서버|사이트|실서버|라이브|앱|테스트\s*플라이트|testflight)\S{0,4}\s*(반영|적용|넣어|올)";
    ASIDE = r"배포\s*(?:판|본|된|되어|돼\s*있|중인|버전|용\s*(?:앱|판))|(일로|할\s*일로|목록에|플롭\s*고치기로|대화로|여기|채팅에|카톡에|인스타에?|사진(을|도)?)\s*(바로\s*)?올려|올리기\s*(?:가|는|도|만|와|과|랑|이랑|뜨는|버튼|단추|카드|알고리즘|로직|규칙|조건|문제|오류|버그|기능|화면|표시|안내|문구|쪽|부분)";
    LIVE = r"운영\s*중|운영\s*서버|사이트|홈페이지";
    FIX = r"고쳐|고치|수정|바꿔|바꾸|개선|오류|버그|안\s*돼|안\s*되|날아|깨[져지졌]|사라|이상해|느려";

    // 결과가 올리지 않았다고 하나
    LEFT = r"올리지는|작업\s*폴더에만|(운영|테스트\s*플라이트|앱\s*스토어|기기)\S{0,6}\s*(아직\s*)?(안|못)\s*(올|넣|반영)|(운영에|운영\s*서버에)\S{0,4}\s*(는\s*)?(아직\s*)?(손대지|올리지)";
    NOT_YET = r"(올리기|배포|반영|업로드|설치)\s*(는|은)?\s*(아직\s*)?(전이|안\s*했|못\s*했)|아직\s*(안|못)\s*(올|넣|반영|배포|풀)|(못|안)\s*올렸";
    // 뒤에 오는 말(않은, 않도록 …)에 따라 뜻이 갈려 `denied` 가 마저 본다
    DENY = r"(?:올리|배포하|반영하|푸시하|넣|풀|(?:올리기|배포|반영|업로드|설치)\s*(?:는|은)?\s*(?:아직\s*)?하)지\s*(?:는\s*)?(않|못)";
    ALREADY = r"이미[^.\n,]{0,20}?(올라가|올라와|올렸|반영돼|반영되어|반영했|반영됨|적용돼|적용되어|적용했|처리돼|처리되어|들어가\s*있|넣었|배포했|배포돼)";
    BEFORE = r"(올리기|배포|반영|업로드|설치|바꾸기|넣기)\s*전[^.\n,]{0,24}?(백업|상태|판|자료|기록|사본|모습|화면)";

    // 올릴 것이 없거나 이미 올렸다고 맺은 말. 그 뒤에 덜 했다는 말이 있으면 아니다
    ENOUGH = r"않아도\s*(돼|되|괜찮)|필요\s*(가|는)?\s*없|(넣|올리)지\s*않(는|기로)";
    UP = r"올렸|올리고|넣었|넣고\s*다시|(?:반영|배포)(?:했|됐|돼|되었)|깔렸|올라가\s*있|들어가\s*있";
    CHANGED = r"(?m)^\s*(?:[-*•]\s+)?(?:\*\*)?바뀐\s*것(?:\*\*)?\s*[:：]";
    SUMMED = r"(?m)^\s*(?:\*\*)?요약(?:\*\*)?\s*[:：]\s*(.+)$";

    // 일한 AI 가 이미 낸, 올리는 단추의 이름
    UPLOADS = r"(?i)올리기|배포|게시|공개|publish|deploy|upload";

    PHONE = r"(?i)아이폰|iphone|\bios\b|테스트\s*플라이트|testflight";
    MAC = r"(?i)맥(?:[^락박주]|$)|\bmac\b";
}
/// "않" 뒤에 오면 올리지 않았다는 말이 아니라 꾸미거나 조건을 다는 말
const TURNS: [&str; 10] = ["은", "는", "도록", "게", "으면", "을", "아도", "았거나", "았는데", "았을"];
const FAILS: [&str; 9] = ["한", "하는", "하도록", "하게", "하면", "할", "했거나", "했는데", "했을"];
/// 갈 곳이 드러난 단추 이름. 위에서부터 본다.
static PLACES: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
    [
        (r"(?i)앱\s*스토어|app\s*store", "App Store 에 올리기"),
        (r"(?i)드라이브|drive", "드라이브에 저장"),
        (r"(?i)github|깃허브|\bpush\b|\bPR\b|풀\s*리퀘", "GitHub 에 올리기"),
        (r"(?i)서버|운영|사이트|홈페이지", "서버에 반영"),
    ]
    .map(|(p, label)| (Regex::new(p).unwrap(), label))
});

/// 부탁에 담긴 올리기의 뜻.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wish {
    /// 올려 달라고 했다
    Said,
    /// 지금 쓰고 있는 서비스를 고쳐 달라고 했다
    Live,
}

pub fn said(text: &str) -> bool {
    SAID.is_match(&ASIDE.replace_all(&one_line(text), " "))
}

pub fn wish(raw: &str) -> Option<Wish> {
    if said(raw) {
        Some(Wish::Said)
    } else if live(raw) && FIX.is_match(raw) {
        Some(Wish::Live)
    } else {
        None
    }
}

/// 실제로 쓰는 서비스의 이야기인가. 사람마다 더할 이름은 설정 live_words.
pub fn live(text: &str) -> bool {
    let low = text.to_lowercase();
    let own = conf::get();
    let named = own["live_words"].as_array().into_iter().flatten().map(st).any(|w| !w.trim().is_empty() && low.contains(&w.to_lowercase()));
    named || LIVE.is_match(text)
}

/// 결과 글의 "올리기: 무엇 | 어떻게".
pub fn line(text: &str) -> Option<(String, String)> {
    let last = LINE.captures_iter(text).map(|m| m[1].trim().to_string()).filter(|l| !l.is_empty() && !NONE.is_match(l)).last()?;
    let (what, how) = last.split_once('|').unwrap_or((&last, ""));
    let what = head(what.trim_matches([' ', '`', '"', '\'']), 80);
    Some((if what.is_empty() { "변경 내용".into() } else { what }, head(how.trim(), 400)))
}

/// 검토 줄은 검토의 기준과 살핀 것을 옮긴 말이라, 거기 나온 "Mac"이나 "아직"은 올릴 것을 말한 것이 아니다.
pub fn without_review(text: &str) -> std::borrow::Cow<'_, str> {
    REVIEWED.replace_all(text, "")
}

/// 단계 안내를 뺀 마지막 결론.
fn conclusion(text: &str) -> &str {
    let rest = STAGE.find_iter(text).last().map_or(text, |m| text[m.end()..].trim());
    if rest.chars().count() >= 20 {
        rest
    } else {
        text
    }
}

/// 올리는 절차를 말한 마디와 "이미 올렸다"는 마디를 걷고 남은 글.
fn without_done(text: &str) -> String {
    let parts = BEFORE.replace_all(conclusion(text), " ").into_owned();
    let left: Vec<&str> = parts.split(['.', '\n', '!', '?', ';', ',']).filter(|p| !ALREADY.is_match(p)).collect();
    one_line(&left.join(" "))
}

fn denied(text: &str) -> bool {
    says_no(text, &["않", "못"])
}

fn says_no(text: &str, words: &[&str]) -> bool {
    DENY.captures_iter(text).any(|m| {
        let word = m.get(1).map_or("", |w| w.as_str());
        if !words.contains(&word) {
            return false;
        }
        let after = &text[m.get(0).map_or(0, |a| a.end())..];
        !(if word == "않" { &TURNS[..] } else { &FAILS[..] }).iter().any(|t| after.starts_with(t))
    })
}

/// 올려 달라는 부탁인데 결과가 올리지 않았다고 하나.
pub fn unshipped(text: &str) -> bool {
    let rest = without_done(text);
    !SAME.is_match(text) && (LEFT.is_match(&rest) || denied(&rest))
}

const UNSPECIFIED: &str = "변경 내용을 실제 사용하는 곳에";

/// 무엇을 올릴지 결과에 적혀 있지 않아 대신 넣은 말인가. 뒤의 것은 전에 저장한 기록에 남아 있다.
pub(super) fn unnamed(what: &str) -> bool {
    [UNSPECIFIED, "고친 것을 실제로 쓰는 곳에"].contains(&what)
}

/// 올려 달라고 했는데 결과가 무엇인지 적지 않고 올리지 않았다고만 했으면, 물을 말.
pub fn left(wish: Option<Wish>, text: &str) -> Option<(String, String)> {
    (wish.is_some() && unshipped(text)).then(|| (UNSPECIFIED.to_string(), String::new()))
}

/// 올려 달라고 하지는 않았지만 고친 것이 있고, 결과가 아직 올리기 전이라고 한다. 묻지는 않고 단추로만 둔다. (무엇, 어디로)
pub fn waiting(asked: &str, text: &str) -> Option<(String, String)> {
    let rest = without_done(text);
    // 하려다 막힌 것("반영하지 못했어요")은 올릴 것이 준비된 것이 아니다
    let late = LEFT.is_match(&rest) || NOT_YET.is_match(&rest) || says_no(&rest, &["않"]);
    if !late || !CHANGED.is_match(text) || SAME.is_match(text) {
        return None;
    }
    let sum = SUMMED.captures_iter(text).last().map_or(String::new(), |m| m[1].to_string());
    if ENOUGH.is_match(&sum) || UP.is_match(&sum) && !NOT_YET.is_match(&sum) && !denied(&sum) {
        return None;
    }
    let to = [asked, conclusion(text)].into_iter().find_map(label).unwrap_or_default();
    Some((UNSPECIFIED.into(), to.into()))
}

/// 올리기를 허락받은 차례가 못 올렸다고 하나(일부만 올린 것도).
pub fn failed(text: &str) -> bool {
    let missed = MISSED.captures_iter(text).any(|m| !["없음", "없어요", "없습니다"].iter().any(|n| m[1].trim_end_matches(['.', ' ']) == *n));
    let rest = without_done(text);
    line(text).is_some() || missed || LEFT.is_match(&rest) || NOT_YET.is_match(&rest) || denied(&rest)
}

/// 무엇을 올리는지 적은 말에서 갈 곳을 찾아 단추 이름으로 쓴다.
pub fn label(what: &str) -> Option<&'static str> {
    if let Some(d) = super::review::Destination::named(what).filter(|_| !MAC.is_match(what) || !PHONE.is_match(what)) {
        return Some(d.label());
    }
    match (PHONE.is_match(what), MAC.is_match(what)) {
        (true, true) => return Some("아이폰·Mac 에 설치하기"),
        (true, false) => return Some("아이폰에 설치하기"),
        (false, true) => return Some("Mac 에 설치하기"),
        _ => {}
    }
    PLACES.iter().find(|(rx, _)| rx.is_match(what)).map(|(_, name)| *name)
}

pub fn uploads(label: &str) -> bool {
    UPLOADS.is_match(label)
}

/// 단추 이름을 부탁하는 말로: 아이폰에 설치하기 → 아이폰에 설치해 주세요.
pub fn please(label: &str) -> String {
    match (label.strip_suffix("올리기"), label.strip_suffix("하기")) {
        (Some(to), _) => format!("{to}올려 주세요"),
        (_, Some(to)) => format!("{to}해 주세요"),
        _ => format!("{label}해 주세요"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wish_to_ship_is_told_from_the_word_used_as_a_name() {
        for t in ["고치고 올려 줘", "이거 배포해 줘", "main 에 push 해 줘", "사이트에 반영해 줘"] {
            assert_eq!(wish(t), Some(Wish::Said), "{t}");
        }
        for t in ["배포판 화면을 찍어 줘", "할 일로 올려 줘", "올리기 버튼 색을 바꿔 줘", "README 에 한 줄 더해 줘"] {
            assert_eq!(wish(t), None, "{t}");
        }
        assert_eq!(wish("홈페이지 로그인 오류 고쳐 줘"), Some(Wish::Live));
    }

    #[test]
    fn the_last_line_says_what_is_left() {
        assert_eq!(
            line("요약: 됐어요\n올리기: 새 판을 서버에 | git push 로 올리고 첫 화면을 봐요"),
            Some(("새 판을 서버에".into(), "git push 로 올리고 첫 화면을 봐요".into()))
        );
        assert_eq!(line("올리기: 없음"), None);
        assert_eq!(line("요약: 올리기: 가 가운데 있어요"), None);
    }

    #[test]
    fn what_was_not_shipped_is_read_from_the_result() {
        for t in ["고쳤어요. 아직 서버에 올리지 않았어요.", "고친 것은 작업 폴더에만 있어요.", "반영하지 못했어요"] {
            assert!(unshipped(t), "{t}");
        }
        for t in [
            "올리지 않은 파일은 없어요.",
            "이미 올라가 있어 새로 올리지 않았어요.",
            "배포 전 상태는 백업했어요. 서버에 올렸어요.",
            "바뀐 것: 없음\n올리지 않았어요",
        ] {
            assert!(!unshipped(t), "{t}");
        }
        assert!(failed("올렸는데 확인을 못 했어요\n못 한 것: 첫 화면 확인"));
        assert!(!failed("서버에 올리고 첫 화면을 확인했어요.\n못 한 것: 없음"));
    }

    #[test]
    fn changed_but_not_shipped_waits_as_a_button() {
        let to = |asked: &str, text: &str| waiting(asked, text).map(|w| w.1);
        let left = "글씨를 키웠어요. 설치는 아직 안 했어요.\n요약: 글씨를 키웠어요\n바뀐 것: 13 → 15";
        assert_eq!(to("아이폰 앱 글씨 키우기", left).as_deref(), Some("아이폰에 설치하기"));
        assert_eq!(to("글씨 키우기", left).as_deref(), Some(""));
        for text in [
            "찾아봤어요. 아무것도 올리지 않았어요.\n요약: 찾아봤어요",
            "글씨를 키웠어요.\n바뀐 것: 13 → 15",
            "올리지 않았어요.\n요약: 지금 그대로라 올릴 필요가 없어요\n바뀐 것: 13 → 15",
            "살펴봤고 올리지 않았어요.\n바뀐 것: 없음",
            "사진은 넣지 않았어요.\n요약: 새 판을 서버에 올렸어요\n바뀐 것: 13 → 15",
        ] {
            assert_eq!(to("글씨 키우기", text), None, "{text}");
        }
    }

    #[test]
    fn a_review_does_not_say_where_it_goes() {
        let text =
            "영상을 고쳤어요. 올리기는 아직 안 했어요.\n요약: 영상을 고쳤어요\n바뀐 것: 전환 셋\n검토: 통과\n검토 확인: 통과 · 아이폰과 Mac 화면이 진짜다";
        let to = |text: &str| waiting("홍보 영상 만들기", text).map(|w| w.1);
        assert_eq!([to(text), to(&without_review(text))], [Some("아이폰·Mac 에 설치하기".into()), Some(String::new())]);
    }

    #[test]
    fn a_button_says_where_it_goes() {
        assert_eq!(label("새 판을 운영 서버에"), Some("서버에 반영"));
        assert_eq!(label("main 을 GitHub 에 push"), Some("GitHub 에 올리기"));
        assert_eq!(label("새 앱을 아이폰에"), Some("아이폰에 설치하기"));
        assert_eq!(label("새 판을 폰과 맥에, 폰은 TestFlight 로"), Some("아이폰·Mac 에 설치하기"));
        assert_eq!(label("고친 앱을 Mac 에"), Some("Mac 에 설치하기"));
        assert_eq!(label("맥락을 고친 것"), None);
        assert_eq!(["올리기", "Mac 에 설치하기", "서버에 반영"].map(please), ["올려 주세요", "Mac 에 설치해 주세요", "서버에 반영해 주세요"]);
        assert_eq!(label("고친 것"), None);
    }
}

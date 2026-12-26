//! 찾을 말 풀기: 이름에 들어갈 낱말, 종류(사진·엑셀 …), 때(어제·지난주 …).
use crate::util::*;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ask {
    pub words: Vec<String>,
    pub kind: Option<&'static str>,
    pub since: Option<f64>,
    pub until: Option<f64>,
    /// 때를 이르는 말. 화면이 그대로 보인다
    pub when: String,
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("고정 정규식")
}

/// 종류를 이르는 말
static KINDS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        ("shot", r"(?i)스크린\s*샷|캡처|캡쳐|화면\s*찍"),
        ("image", r"사진|그림|이미지"),
        ("pdf", r"(?i)pdf|피디에프"),
        ("hwp", r"(?i)한글\s*(파일|문서)|hwpx?"),
        ("sheet", r"(?i)엑셀|스프레드시트|xlsx|csv"),
        ("slide", r"(?i)ppt|피피티|키노트|발표\s*자료"),
        ("video", r"영상|동영상"),
        ("audio", r"녹음|음성|소리|효과음|오디오|음악"),
    ]
    .map(|(k, p)| (k, re(p)))
    .into()
});
static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r#"[\s,./"'“”‘’()\[\]<>~!?]+"#));
static COUNTS: LazyLock<Regex> = LazyLock::new(|| re(r"\d+\s*(장|개|컷|일\s*전)"));
static DAYS_AGO: LazyLock<Regex> = LazyLock::new(|| re(r"(\d+)\s*일\s*전"));
/// 찾아 달라는 동사와 그 꼬리. 떼고 남은 것이 찾을 말이다
static VERB: LazyLock<Regex> = LazyLock::new(|| re(r"\s*(좀\s*)?(찾아|찾기|보여|어디\s*(에\s*)?(있|갔|뒀)).*$"));

const STOP: &str = " 내 내가 나의 제 제가 그 저 이 좀 것 거 걸 건 파일 자료 문서 사진 그림 이미지 폴더 최근 최신 관련 관련된 있는 있던 만든 만들었던 받은 받았던 찍은 저장한 저장된 쓴 썼던 \
 오늘 어제 그제 그저께 이번 지난 지난주 이번주 주 달 주에 달에 지난달 이번달 방금 아까 전 전에 한 했던 하던 시킨 맡긴 부탁한 저번 지난번 저번에 지난번에 예전 예전에 그때 결과 결과물 \
 장 개 다 모두 전부 중 중에 안 안에 에서 스크린샷 캡처 캡쳐 찾기 찾아 찾아줘 찾아서 보여 보여줘 보기 있어 있나 어디 ";
const ENDS: [&str; 25] = [
    "에서", "에게", "한테", "으로", "이랑", "하고", "했던", "하기", "하는", "한", "을", "를", "이", "가", "은", "는", "의", "에", "도", "로", "랑", "과", "와",
    "", "",
];

fn stop(w: &str) -> bool {
    STOP.contains(&format!(" {w} "))
}

/// (언제부터, 언제까지, 때를 이르는 말)
fn when(t: &str) -> (Option<f64>, Option<f64>, String) {
    const DAY: f64 = 86400.0;
    let at = now();
    let today = midnight(at);
    let week = fmt("%u", at).parse::<f64>().unwrap_or(1.0) - 1.0;
    let month = midnight(at) - (fmt("%-d", at).parse::<f64>().unwrap_or(1.0) - 1.0) * DAY;
    let has = |ws: &[&str]| {
        let flat = t.replace(' ', "");
        ws.iter().any(|w| flat.contains(w))
    };
    let days = DAYS_AGO.captures(t).and_then(|c| c[1].parse::<f64>().ok());
    match () {
        _ if has(&["오늘", "방금", "아까"]) => (Some(today), None, "오늘".into()),
        _ if has(&["어제"]) => (Some(today - DAY), Some(today), "어제".into()),
        _ if has(&["그제", "그저께"]) => (Some(today - 2.0 * DAY), Some(today - DAY), "그저께".into()),
        _ if has(&["이번주"]) => (Some(today - week * DAY), None, "이번 주".into()),
        _ if has(&["지난주", "저번주"]) => (Some(today - (week + 7.0) * DAY), Some(today - week * DAY), "지난주".into()),
        _ if has(&["이번달"]) => (Some(month), None, "이번 달".into()),
        _ if has(&["지난달", "저번달"]) => {
            (Some(midnight(month - 1.0) - (fmt("%-d", month - 1.0).parse::<f64>().unwrap_or(30.0) - 1.0) * DAY), Some(month), "지난달".into())
        }
        _ => match days {
            Some(n) => (Some(today - n * DAY), Some(today - (n - 1.0) * DAY), format!("{n}일 전")),
            None => (None, None, String::new()),
        },
    }
}

pub fn read(q: &str) -> Ask {
    let t = one_line(q);
    let (since, until, when) = when(&t);
    let kind = KINDS.iter().find(|(_, p)| p.is_match(&t)).map(|k| k.0);
    let mut words: Vec<String> = vec![];
    for w in SPLIT.split(&COUNTS.replace_all(&t, " ")).filter(|w| !w.is_empty() && !stop(w)) {
        if KINDS.iter().any(|(_, p)| p.find(w).is_some_and(|m| m.len() == w.len())) {
            continue;
        }
        let cut = ENDS.iter().filter(|e| !e.is_empty()).filter_map(|e| w.strip_suffix(e)).find(|s| s.chars().count() >= 2);
        let w = cut.unwrap_or(w).to_string();
        if w.chars().count() >= 2 && !stop(&w) && !words.contains(&w) {
            words.push(w);
        }
    }
    // 한 글자는 낱말로 치지 않지만, 그것만 쳤으면 그 글자로 찾는다. 아니면 모든 것이 맞은 것으로 나온다
    if words.is_empty() && t.chars().count() == 1 {
        words.push(t);
    }
    words.truncate(6);
    Ask { words, kind, since, until, when }
}

/// 어디서 찾을지 말하지 않았을 때: 하던 일을 묻는 말이면 plop 의 기록, 사진을 묻는 말이면 사진, 나머지는 파일.
pub fn guess(q: &str) -> (String, String) {
    static PLOP: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)플롭|plop|(시킨|맡긴|부탁한|했던)\s*(일|것|거)|한\s*일"));
    let place = match read(q).kind {
        _ if PLOP.is_match(q) => "plop",
        Some("shot" | "image") => "photo",
        _ => "file",
    };
    let bare = VERB.replace(q, "").trim().to_string();
    (place.into(), if bare.is_empty() { q.into() } else { bare })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(q: &str) -> Vec<String> {
        read(q).words
    }

    #[test]
    fn endings_and_filler_are_left_out() {
        assert_eq!(words("지난주에 만든 여행 일정을 찾아줘"), ["여행", "일정"]);
        assert_eq!(words("견적서 엑셀 파일 3개"), ["견적서"]);
        assert_eq!(read("견적서 엑셀").kind, Some("sheet"));
    }

    #[test]
    fn a_single_letter_is_looked_for_as_it_is() {
        assert_eq!(words("빵"), ["빵"]);
        assert_eq!(words("빵 좀 찾아줘"), Vec::<String>::new());
        assert_eq!(words(" "), Vec::<String>::new());
    }

    #[test]
    fn time_words_become_a_range() {
        let y = read("어제 받은 계약서");
        assert_eq!((y.when.as_str(), y.until.unwrap() - y.since.unwrap()), ("어제", 86400.0));
        let l = read("지난달 영수증");
        assert!(l.since.unwrap() < l.until.unwrap() && fmt("%-d", l.since.unwrap()) == "1");
    }

    #[test]
    fn the_place_is_guessed_from_the_words() {
        assert_eq!(guess("맡긴 일 중에 로고 찾아줘").0, "plop");
        assert_eq!(guess("고양이 사진 찾아줘"), ("photo".into(), "고양이 사진".into()));
        assert_eq!(guess("계약서"), ("file".into(), "계약서".into()));
    }
}

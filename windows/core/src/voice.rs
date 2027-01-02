//! plop 이 사람에게 보이는 글의 말투를 한곳에서 맞춘다(server/voice.py): 앱 이름은 plop, 문장 끝은 해요체.
//! 사용자가 쓴 말에는 쓰지 않는다. 따옴표·코드·주소 안은 그대로 두고, 애매한 말끝도 그대로 둔다.
//! 설정 voice: {"off": true} 면 아무것도 바꾸지 않고, {"polite": false} 면 말끝만 그대로 둔다.
use fancy_regex::Regex;
use std::sync::LazyLock;

type Caps<'t> = fancy_regex::Captures<'t, str>;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    FENCE = r"(?s)```.*?(?:```|$)";
    KEEP = concat!(
        r"「[^」\n]*」|'[^'\n]{1,40}'|`[^`\n]*`|\(프로젝트:\s*[^)\n]{1,40}\)|https?://\S+|\[플롭 [^\]\n]{1,8}\]",
        r#"|(?:~|\.{0,2})?/[^\s'"()]+|\S*플롭[-_.]\S*"#
    );
    BRAND = concat!(
        r"(?:플롭|플랍)(?:\s*\((?:plop|Plop|PLOP)\))?((?:에서는|에서도|에서|에게|에는|에도|에|으로는|으로|로는|로|이라는|이라고|이라|이에요|이야|이고|이나|이랑",
        r"|이|은|는|을|를|과|와|가|도|만|의|처럼|보다|부터|까지|한테|께)(?![가-힣])|(?=[가-힣]))?"
    );
    ERROR_NAME = r"\s*\((?:[A-Z][A-Za-z]*(?:Error|Exception|Timeout|Exit|Interrupt|Warning)|timeout|timed out)\)";
    LOOSE = r"([가-힣]) (에서는|에서도|에서|에는|에도|에게|에|은|는|을|를|으로는|으로)(?=[\s.,·!?)]|$)";
    ASKED = r"(?<![가-힣])물음(?!표)";
    // '견주는 산책을'처럼 개 주인을 이르는 말과 헷갈리는 꼴은 뒤에 오는 말까지 보고 바꾼다
    WEIGH = r"견(?:주(기|어|고|려|었|며|던)|(줘|준|줄|줬)|주(는)(?= (?:것|중|일|데|동안|표|자료|화면)))";
    END = r"(?m)([가-힣]+)(?=[*_]*(?:[.!?]+[*_]*(?:\s|$)|\s*$|\s+·\s|\s*\)))";
    LABEL = r"^(\s*[^·\n]{1,14}요)(\s+·\s.*)$";
    MUST = r"(?m)야 (함|됨|해|돼)(?=[*_]*[.!?)]|[*_]*\s*$)";
    QUOTED = concat!(
        r"(?m)「[^」]{0,3000}」|『[^』]{0,3000}』|“[^”]{1,3000}”|'[^'\n]{1,80}'|",
        r#""[^"\n]{1,80}"|‘[^’\n]{1,80}’|^>.*$"#,
        r"|^(?:#{1,6} [^\n]{0,40}초안[^\n]{0,40}|\*\*[^\n*]{0,40}초안[^\n*]{0,40}\*\*|[^\n]{0,30}초안[^\n]{0,10}[:：])[ \t]*\n(?:(?!#{1,6} )[^\n]*\n?)+"
    );
}

/// polite 면 문장 끝도 해요체로 고친다.
pub fn polish(text: &str, polite: bool) -> String {
    let conf = crate::conf::get();
    if text.is_empty() || conf["voice"]["off"] == true {
        return text.to_string();
    }
    let t = guarded(text, &[&FENCE, &KEEP], '\0', |t| common(&tidy(&brand(t))));
    if !polite || conf["voice"]["polite"] == false || !t.chars().any(|c| ('가'..='힣').contains(&c)) {
        return t;
    }
    guarded(&t, &[&FENCE, &KEEP], '\0', |t| guarded(t, &[&QUOTED], '\u{1}', ends))
}

/// 바꾸기. 정규식이 너무 오래 헤매면 글을 그대로 둔다.
fn swap(re: &Regex, text: &str, f: impl FnMut(&Caps) -> String) -> String {
    re.try_replacen(text, 0, f).map(|t| t.into_owned()).unwrap_or_else(|_| text.to_string())
}

/// 지킬 조각은 자리표로 빼 두고 나머지에만 f 를 건 뒤 되돌린다.
fn guarded(s: &str, keeps: &[&Regex], mark: char, f: impl Fn(&str) -> String) -> String {
    let mut kept: Vec<String> = vec![];
    let mut t = s.to_string();
    for re in keeps {
        t = swap(re, &t, |c| {
            kept.push(c[0].to_string());
            format!("{mark}{}{mark}", kept.len() - 1)
        });
    }
    let mut t = f(&t);
    for (i, k) in kept.iter().enumerate().rev() {
        t = t.replacen(&format!("{mark}{i}{mark}"), k, 1);
    }
    t
}

fn brand(t: &str) -> String {
    if !t.contains("플롭") && !t.contains("플랍") {
        return t.to_string();
    }
    swap(&BRAND, t, |c| match c.get(1).map(|m| m.as_str()) {
        None => "plop".into(),
        Some(josa) => format!("plop {josa}"),
    })
}

/// 사람에게 쓸모없는 오류 이름을 떼고, 낱말 뒤에 띄어 쓴 조사를 붙인다.
fn tidy(t: &str) -> String {
    let t = swap(&ERROR_NAME, t, |_| String::new());
    swap(&LOOSE, &t, |c| format!("{}{}", &c[1], &c[2]))
}

/// 잘 쓰지 않는 말을 흔히 쓰는 말로: 물음은 질문, 견주기는 비교하기.
fn common(t: &str) -> String {
    let t = swap(&ASKED, t, |_| "질문".into());
    swap(&WEIGH, &t, |c| {
        let end = c.iter().skip(1).flatten().next().map_or("", |m| m.as_str());
        let end = match end {
            "어" | "줘" => "해",
            "었" | "줬" => "했",
            "준" => "한",
            "줄" => "할",
            _ => return format!("비교하{end}"),
        };
        format!("비교{end}")
    })
}

fn ends(t: &str) -> String {
    let t = swap(&MUST, t, |c| format!("야 {}", if matches!(&c[1], "함" | "해") { "해요" } else { "돼요" }));
    let word = |s: &str| swap(&END, s, |c| polite_word(&c[1]));
    let line = |l: &str| match LABEL.captures(l).ok().flatten() {
        Some(c) => format!("{}{}", word(&c[1]), &c[2]), // '끝났어요 · 제목'의 제목은 사용자 말일 수 있다
        None => word(l),
    };
    t.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- 말끝
const HAPNIDA: [(&str, &str); 12] = [
    ("합니다", "해요"),
    ("됩니다", "돼요"),
    ("드립니다", "드려요"),
    ("갑니다", "가요"),
    ("봅니다", "봐요"),
    ("줍니다", "줘요"),
    ("옵니다", "와요"),
    ("냅니다", "내요"),
    ("납니다", "나요"),
    ("씁니다", "써요"),
    ("둡니다", "둬요"),
    ("바랍니다", "바라요"),
];
/// 이름꼴 말끝. 긴 것부터 본다.
const NOUNS: [(&str, &str); 31] = [
    ("다듬음", "다듬었어요"),
    ("되돌림", "되돌렸어요"),
    ("고침", "고쳤어요"),
    ("바꿈", "바꿨어요"),
    ("넣음", "넣었어요"),
    ("옮김", "옮겼어요"),
    ("맞춤", "맞췄어요"),
    ("남김", "남겼어요"),
    ("만듦", "만들었어요"),
    ("줄임", "줄였어요"),
    ("늘림", "늘렸어요"),
    ("없앰", "없앴어요"),
    ("붙임", "붙였어요"),
    ("찾음", "찾았어요"),
    ("막음", "막았어요"),
    ("나눔", "나눴어요"),
    ("지움", "지웠어요"),
    ("올림", "올렸어요"),
    ("보냄", "보냈어요"),
    ("살림", "살렸어요"),
    ("펼침", "펼쳤어요"),
    ("숨김", "숨겼어요"),
    ("합침", "합쳤어요"),
    ("비움", "비웠어요"),
    ("함", "했어요"),
    ("됨", "됐어요"),
    ("뺌", "뺐어요"),
    ("끔", "껐어요"),
    ("켬", "켰어요"),
    ("씀", "썼어요"),
    ("둠", "뒀어요"),
];
const STATES: [&str; 24] = [
    "필요", "가능", "충분", "부족", "비슷", "안전", "확실", "중요", "간단", "편리", "불편", "깔끔", "분명", "유효", "적절", "동일", "정확", "원활", "양호",
    "무관", "정상", "충실", "명확", "곤란",
];
/// "-이다"로 끝나도 이름 + 이다가 아닌 말
const I_VERBS: [&str; 18] = [
    "보이다",
    "줄이다",
    "붙이다",
    "높이다",
    "먹이다",
    "속이다",
    "죽이다",
    "녹이다",
    "끓이다",
    "기울이다",
    "숙이다",
    "쌓이다",
    "섞이다",
    "놓이다",
    "덮이다",
    "늘이다",
    "옮이다",
    "졸이다",
];
const YA_NOT: [&str; 13] = ["분야", "해야", "봐야", "돼야", "아야", "어야", "여야", "와야", "줘야", "써야", "둬야", "가야", "내야"];
const THINGS: [&str; 11] = ["포함", "보관함", "우편함", "사물함", "편지함", "메일함", "휴지함", "수납함", "상자함", "투표함", "서랍함"];
const SS: u32 = 20;
/// 이 받침으로 끝나는 줄기는 '-어요/-아요'를 붙여도 불규칙이 없다(ㄱㄲㄵㄶ ㄺㄻㄼㄾㅀ ㅁㅄ ㅈㅊㅋㅌㅍ)
const SAFE: [u32; 16] = [1, 2, 5, 6, 9, 10, 11, 13, 15, 16, 18, 22, 23, 24, 25, 26];
/// ㅎ 받침은 '그렇다'처럼 불규칙이 많아 규칙인 줄기만
const SAFE_H: &str = "좋놓넣낳쌓닿찧";

/// 받침 번호(한글이 아니면 None, 없으면 0).
fn jong(c: char) -> Option<u32> {
    ('가'..='힣').contains(&c).then(|| (c as u32 - 0xAC00) % 28)
}

fn has_jong(c: char) -> bool {
    jong(c).is_some_and(|j| j > 0)
}

/// 앞 글자의 홀소리가 밝으면 '아요', 아니면 '어요'.
fn eo(c: char) -> &'static str {
    let mid = ('가'..='힣').contains(&c).then(|| (c as u32 - 0xAC00) % 588 / 28);
    if matches!(mid, Some(0 | 2 | 8 | 12)) {
        "아요"
    } else {
        "어요"
    }
}

fn safe(c: char) -> bool {
    jong(c).is_some_and(|j| SAFE.contains(&j) || (j == 27 && SAFE_H.contains(c)))
}

/// 낱말과, 뒤에서부터 글자를 떼어 보는 도구.
struct Word<'a> {
    s: &'a str,
    c: Vec<char>,
}

impl Word<'_> {
    fn but(&self, k: usize) -> String {
        self.c[..self.c.len().saturating_sub(k)].iter().collect()
    }
    /// 뒤에서 k 번째 글자(1 이 마지막).
    fn at(&self, k: usize) -> Option<char> {
        self.c.len().checked_sub(k).map(|i| self.c[i])
    }
    fn swap_end(&self, table: &[(&str, &str)]) -> Option<String> {
        table.iter().find_map(|(k, v)| self.s.strip_suffix(k).map(|head| format!("{head}{v}")))
    }
}

fn polite_word(w: &str) -> String {
    let word = Word { s: w, c: w.chars().collect() };
    if word.c.len() < 2 && !NOUNS.iter().any(|(k, _)| *k == w) {
        return w.to_string();
    }
    let same = || w.to_string();
    match w {
        _ if w.ends_with("니다") => formal(&word),
        _ if w.ends_with('다') => plain(&word),
        _ if w.ends_with(['함', '음']) || NOUNS.iter().any(|(k, _)| w.ends_with(k)) => noun(&word),
        _ => casual(&word),
    }
    .unwrap_or_else(same)
}

/// 합니다체.
fn formal(w: &Word) -> Option<String> {
    let before = w.at(4);
    if w.s.ends_with("습니다") {
        let c = before?;
        return match jong(c) {
            Some(SS) => Some(w.but(3) + "어요"),
            _ if safe(c) => Some(w.but(3) + eo(c)),
            _ => None,
        };
    }
    if w.s.ends_with("입니다") {
        return Some(w.but(3) + if has_jong(before?) { "이에요" } else { "예요" });
    }
    w.swap_end(&HAPNIDA)
}

/// 쓴 말 '-다'.
fn plain(w: &Word) -> Option<String> {
    let c = w.at(2)?;
    if w.s.ends_with("이다") && w.c.len() >= 3 && !I_VERBS.iter().any(|v| w.s.ends_with(v)) {
        return Some(w.but(2) + if has_jong(w.at(3)?) { "이에요" } else { "예요" });
    }
    match c {
        '한' => Some(w.but(2) + "해요"),
        '된' => Some(w.but(2) + "돼요"),
        _ if jong(c) == Some(SS) => Some(w.but(1) + "어요"),
        _ if safe(c) => Some(w.but(1) + eo(c)),
        _ => None,
    }
}

/// 이름꼴 '-함·-음'.
fn noun(w: &Word) -> Option<String> {
    if THINGS.iter().any(|t| w.s.ends_with(t)) {
        return None;
    }
    if STATES.iter().any(|k| w.s.strip_suffix('함').is_some_and(|h| h.ends_with(k))) {
        return Some(w.but(1) + "해요");
    }
    if let Some(t) = w.swap_end(&NOUNS) {
        return Some(t);
    }
    match jong(w.at(2)?) {
        Some(SS | 18) => Some(w.but(1) + "어요"),
        Some(6) => Some(w.but(1) + "았어요"), // 않음: 끝낸 일 요약에서는 '하지 않았다'는 뜻
        _ => None,
    }
}

/// 반말.
fn casual(w: &Word) -> Option<String> {
    let c = w.at(2)?;
    match w.at(1)? {
        '어' | '아' => {
            // 국어·단어 같은 낱말과 헷갈리지 않게 ㄱ·ㄴ 계열 받침은 뺀다
            let ok = jong(c) == Some(SS) || (safe(c) && !matches!(jong(c), Some(1 | 2 | 5)));
            ok.then(|| format!("{}요", w.s))
        }
        '게' | '까' if jong(c) == Some(8) => Some(format!("{}요", w.s)),
        '야' if w.s.ends_with("거야") => Some(w.but(2) + "거예요"),
        '야' if w.s.ends_with("아니야") => Some(w.but(3) + "아니에요"),
        '야' if c == '이' && w.at(3).is_none_or(has_jong) => Some(w.but(2) + "이에요"),
        '야' if jong(c) == Some(0) && !YA_NOT.iter().any(|x| w.s.ends_with(x)) => Some(w.but(1) + "예요"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::polish;

    fn say(s: &str) -> String {
        polish(s, true)
    }

    #[test]
    fn the_app_is_called_plop() {
        assert_eq!(say("플롭이 플롭을 켰어요"), "plop 이 plop 을 켰어요");
        assert_eq!(say("플롭화면"), "plop 화면");
        assert_eq!(say("'플롭 일기'는 플롭-12-후.png 에"), "'플롭 일기'는 플롭-12-후.png 에");
    }

    #[test]
    fn endings_become_polite() {
        for (a, b) in [
            ("다 했습니다.", "다 했어요."),
            ("고칩니다", "고칩니다"),
            ("읽고 정리합니다.", "읽고 정리해요."),
            ("보고서이다.", "보고서예요."),
            ("표를 넣었다.", "표를 넣었어요."),
            ("제목을 고침", "제목을 고쳤어요"),
            ("확인이 필요함.", "확인이 필요해요."),
            ("내일 할게.", "내일 할게요."),
            ("내 보관함", "내 보관함"),
            ("좋은 생각이야.", "좋은 생각이에요."),
            ("해야 함.", "해야 해요."),
        ] {
            assert_eq!(say(a), b);
        }
    }

    #[test]
    fn rare_words_become_common_ones() {
        for (a, b) in [
            ("시안 견주기", "시안 비교하기"),
            ("두 안을 견줘 봤어요.", "두 안을 비교해 봤어요."),
            ("견준 값과 견줄 값을 견주었어요.", "비교한 값과 비교할 값을 비교했어요."),
            ("값을 견주는 중이에요.", "값을 비교하는 중이에요."),
            ("남은 물음에 답했어요.", "남은 질문에 답했어요."),
            ("물음표를 뺐어요.", "물음표를 뺐어요."),
            ("견주는 목줄을 챙겨요.", "견주는 목줄을 챙겨요."),
            ("`견주기` 를 적었어요.", "`견주기` 를 적었어요."),
        ] {
            assert_eq!(polish(a, false), b);
        }
    }

    #[test]
    fn quotes_code_and_drafts_stay() {
        assert_eq!(say("\"나는 간다.\"라고 적었다."), "\"나는 간다.\"라고 적었어요.");
        assert_eq!(say("```\n끝났다.\n```"), "```\n끝났다.\n```");
        assert_eq!(say("## 메일 초안\n내일 만난다.\n"), "## 메일 초안\n내일 만난다.\n");
        assert_eq!(polish("표를 넣었다.", false), "표를 넣었다.");
    }
}

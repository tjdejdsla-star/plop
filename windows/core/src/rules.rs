//! AI 없이도 되는 빠른 나누기와 문구 다듬기(server/rules.py): 글을 일 단위로 가르고, 물음인지 일인지 낱말로 어림한다.
//! 대화 AI 가 있을 때는 AI 가 읽고 정한다. 여기는 AI 가 없거나 이미 일로 정해진 글에 쓴다.
use crate::util::*;
use crate::{conf, note};
use fancy_regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 고정 정규식을 이름 붙여 한 번만 만든다.
macro_rules! rx {
    ($($(#[$doc:meta])* $name:ident = $pat:expr;)*) => { $($(#[$doc])* static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

mod filler;
mod mine;
pub use filler::only_filler;
pub use mine::*;

/// 이보다 긴 글은 줄마다 나누지 않고 한 덩어리로 받는다(뒤쪽 일이 목록 8개에서 사라지지 않게).
const LONG: usize = 4000;

fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

/// 맞은 자리(처음, 끝).
fn span(re: &Regex, s: &str) -> Option<(usize, usize)> {
    re.find(s).ok().flatten().map(|m| (m.start(), m.end()))
}

fn sub(re: &Regex, s: &str, to: &str) -> String {
    re.try_replacen(s, 0, to).map(|t| t.into_owned()).unwrap_or_else(|_| s.to_string())
}

// ---------------------------------------------------------------- 분류
/// 설정의 분류 이름들과 기본 분류.
pub fn cat_names() -> Vec<String> {
    let c = conf::get();
    let mut names: Vec<String> = c["cats"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(String::from)).collect();
    let base = default_cat();
    if !names.contains(&base) {
        names.push(base);
    }
    names
}

fn default_cat() -> String {
    match st(&conf::get()["default_cat"]) {
        "" => "작업실".into(),
        s => s.into(),
    }
}

/// 글의 낱말로 고른 분류.
pub fn cat(text: &str) -> String {
    for c in conf::get()["cats"].as_array().into_iter().flatten() {
        let (Some(name), Some(pat)) = (c["name"].as_str(), c["match"].as_str().filter(|p| !p.is_empty())) else { continue };
        match Regex::new(&format!("(?i){pat}")) {
            Ok(re) if has(&re, text) => return name.into(),
            Ok(_) => {}
            Err(_) => note!("설정의 분류 '{name}' 에 적힌 단어 형식이 맞지 않아요"),
        }
    }
    default_cat()
}

// ---------------------------------------------------------------- "(프로젝트: 여행)" 표시
rx! {
    PROJ_TAG = r"(?i)\s*\n?\s*\((프로젝트|project)\s*[:：]\s*[^()\n]{1,60}\)?\s*$";
    TAG_NAME = r"(?i)^\(\s*(?:프로젝트|project)\s*[:：]\s*(.*?)\s*\)$";
}

/// (표시를 뗀 글, 뗀 표시). 화면이 프로젝트에서 보낼 때 끝에 붙이는 것이라 말을 가를 때는 떼고 본다.
pub fn strip_tag(text: &str) -> (&str, &str) {
    match span(&PROJ_TAG, text) {
        Some((a, b)) if !text[..a].trim().is_empty() => (text[..a].trim_end(), text[a..b].trim()),
        _ => (text, ""),
    }
}

/// "(프로젝트: 여행)" → "여행"
pub fn tag_name(tag: &str) -> String {
    TAG_NAME.captures(tag.trim()).ok().flatten().map(|c| c[1].to_string()).unwrap_or_default()
}

// ---------------------------------------------------------------- 나누기
rx! {
    WEAK = r"(,|，|\.(?=\s|$)|[!?？](?=\s)|\s그리고\s|^그리고\s|하고 나서|(?<=주고)\s+)";
    TAIL = r"(지\s*(마|말|마세요|말아|말고)|하지\s*마|말고|빼고|제외하고|없이)[\s.!~요]*$|^(단|다만|대신|근데|그런데|참고로)(?:[\s,]|$)";
    // 앞 부탁을 꾸미기만 하는 조각(어떻게 할지, 예시, 덧말)
    HOW = concat!(
        r"^\s*([(（]|(필요하다면|필요하면|가능하면|되도록|웬만하면)\s|(그리고\s*)?(다만|단|대신|근데|그런데|참고로|정말|즉|그러니까|그니까|특히|예를\s*들어|이를테면|사이사이|진행하면서|하면서|할\s*때|할때|그때)(?:[\s,]|$)",
        r"|.*(나눠서|논의해서|협의해서|협력해|협력하고|검토하는\s*과정|확인하는\s*과정|에이전트도|여러\s*세션|세션을\s*세분화|지\s*말고|하지\s*말고|않고\s*\S*만|없이\s*\S*만)",
        r"|(나눠서|같이\s*논의해서|함께\s*논의해서|논의해서)\s*(해|하기|해\s*줘|해\s*주세요)[\s.!~]*$)"
    );
    EXAMPLE = r"^\s*\S+(\s+\S+){0,3}\s*(이런|이런것|이런\s*것|같은|처럼|등등|등)(\s|$)";
    GLUE = r"(^|[\s,.])(다만|단|대신|근데|그런데|참고로|그리고|즉|특히)[\s,]*$";
    URL_ONLY = r"(?i)^\s*(https?://\S+|www\.\S+)\s*$";
    // 부탁 뒤에 덧붙인 사정("내일까지야")
    NOTE = r"(이야|야|이에요|예요|에요|이에여|입니다|이거든|거든|거든요|이니까|니까|이라서|라서|이래|래|이래요|래요|이잖아|잖아|이고요|이고)[\s.!~]*$";
    ONLY = r"만[\s.!~]*$";
    JOIN = r"(는데|은데|해서|하고|이고|고|며|면|등|및|와|과|랑|이나|거나|부터|에서|으로|로|을|를|의|도|은|는|이|가)$";
    OPEN = r"(시|때|에서|에는|중에|하면|는데|은데|고|며|면서|뒤에|다음에|위해|위해서|대해|대해서)$";
    BULLET = r"^\s*([-•*·]|\d+[.)])\s*\S";
    BULLET_HEAD = r"^\s*([-•*·]|\d+[.)])\s+";
    LINES = r"\n|;";
}

/// 혼자서도 하나의 부탁·물음·내 할 일·의견으로 서는 조각인가.
fn alone(piece: &str) -> bool {
    let t = piece.trim();
    if t.chars().count() < 2 || has(&TAIL, t) || has(&CHAT, t) {
        return false;
    }
    (is_feedback(t) && feedback_text(t).chars().count() >= 8) || kind(t) != Kind::Unsure || is_mine(t)
}

/// 혼자 일이 아니라 앞 조각을 꾸미는 말인가.
fn addon(piece: &str) -> bool {
    let t = piece.trim();
    (has(&NOTE, t) && kind(t) == Kind::Unsure && !is_mine(t) && !is_feedback(t)) || has(&TAIL, t) || has(&HOW, t) || (t.chars().count() <= 14 && has(&ONLY, t))
}

/// 앞의 부탁 뒤에 쉼표로 늘어놓은 짧은 할 일 이름인가("…써 줘, 포스터 아이디어").
fn item(piece: &str) -> bool {
    let t = piece.trim();
    (2..=24).contains(&t.chars().count()) && t.split_whitespace().count() <= 4 && !has(&TAIL, t) && !has(&JOIN, t)
}

/// 말이 끝나지 않고 다음 줄로 이어지는 줄인가.
fn open_end(t: &str) -> bool {
    has(&OPEN, t.trim_matches([' ', '.', ',']))
}

/// 줄 단위로 가르되, 혼자 서지 못하는 줄은 이웃 줄에 붙인다.
fn lines(text: &str) -> Vec<String> {
    let (mut out, mut carry): (Vec<String>, String) = (vec![], String::new());
    for line in LINES.split(text).filter_map(Result::ok).filter(|x| x.trim().chars().count() >= 2) {
        let mut t = line.trim().to_string();
        if !carry.is_empty() {
            t = format!("{} {t}", std::mem::take(&mut carry));
        }
        let loose = has(&URL_ONLY, &t) || open_end(&t);
        if !out.is_empty() && (addon(&t) || !(alone(&t) || has(&BULLET, &t))) {
            match out.last_mut() {
                Some(last) if !loose => *last = format!("{last} {t}"),
                _ => carry = t,
            }
        } else if has(&URL_ONLY, &t) || (open_end(&t) && !alone(&t)) {
            carry = t;
        } else {
            out.push(t);
        }
    }
    if !carry.is_empty() {
        match out.last_mut() {
            Some(last) => *last = format!("{last} {carry}"),
            None => out.push(carry),
        }
    }
    out
}

/// "할 일" 머리 줄 아래 둘 이상의 줄이면 "할 일: 첫 줄"처럼 하나씩.
fn headed(text: &str) -> Option<Vec<String>> {
    let rows: Vec<&str> = text.split('\n').map(str::trim).filter(|x| !x.is_empty()).collect();
    if rows.len() < 3 || !is_todo_head(rows[0]) {
        return None;
    }
    let head = rows[0].trim_end_matches([':', '：', '-', ' ']).trim_matches(['[', ']', ' ']);
    let mut items: Vec<String> = vec![];
    for r in &rows[1..] {
        let r = sub(&BULLET_HEAD, r, "").trim().to_string();
        match items.last_mut() {
            Some(last) if addon(&r) && !alone(&r) => *last = format!("{last} {r}"),
            _ if r.chars().count() > 1 => items.push(r),
            _ => {}
        }
    }
    let head = if head.is_empty() { "할 일" } else { head };
    (items.len() >= 2).then(|| items.iter().map(|i| format!("{head}: {i}")).collect())
}

/// 글을 일 단위로 가른다. 줄바꿈과 ; 은 늘 가르고, 쉼표·마침표·"그리고"는 양쪽이 혼자 서는 부탁일 때만 가른다.
pub fn split(text: &str) -> Vec<String> {
    let text = strip_tag(text).0;
    if text.chars().count() > LONG {
        return vec![text.trim().to_string()];
    }
    if let Some(l) = headed(text) {
        return l;
    }
    let mut out = vec![];
    for line in lines(text) {
        split_line(&line, &mut out);
    }
    let out: Vec<String> = out.iter().map(|p| one_line(p).trim_matches([' ', ',', '，']).to_string()).filter(|p| p.chars().count() > 1).collect();
    if out.is_empty() {
        vec![text.trim().to_string()]
    } else {
        out
    }
}

fn split_line(line: &str, out: &mut Vec<String>) {
    let mut at = 0;
    let mut cur = String::new();
    let mut ok = false;
    let mut sep = String::new();
    let cuts: Vec<(usize, usize)> = WEAK.find_iter(line).filter_map(Result::ok).map(|m| (m.start(), m.end())).chain([(line.len(), line.len())]).collect();
    for (i, (a, b)) in cuts.into_iter().enumerate() {
        let next = &line[at..a];
        if i == 0 {
            cur = next.to_string();
            ok = alone(&cur);
        } else if next.trim().is_empty() {
            cur = format!("{cur}{sep}{next}");
        } else {
            let listed = matches!(sep.trim(), "," | "，") && has(&EXAMPLE, next);
            if ok && !has(&GLUE, &cur) && !addon(next) && !listed && (alone(next) || item(next)) {
                out.push(std::mem::replace(&mut cur, next.to_string()));
                ok = true;
            } else {
                cur = format!("{cur}{sep}{next}");
                ok = alone(&cur);
            }
        }
        sep = line[a..b].to_string();
        at = b;
    }
    out.push(cur + &sep);
}

// ---------------------------------------------------------------- 제목과 단계
rx! {
    LEAD_WORD = r"^(또|아 맞다|음+|아|참|일단)\s+";
    SOFT_WORD = r"\s+(좀|한번|빨리|일단)(?=\s)";
}

static TITLES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    let end = r"\s*(줘|주세요|줄래|줘요)[.!?~]*$";
    let josa = r"\s*(을|를|도|좀)?\s*";
    [
        (format!("{josa}(만들어|만들어서){end}"), " 만들기"),
        (format!("{josa}(알려|찾아봐|찾아|알아봐){end}"), " 알아보기"),
        (format!(r"{josa}정리\s*(해|해서){end}"), " 정리하기"),
        (format!("{josa}(써|작성해){end}"), " 쓰기"),
        (format!("{josa}(고쳐|수정해){end}"), " 고치기"),
        (format!("{josa}(봐|확인해|검토해){end}"), " 확인하기"),
        (format!("{josa}(해|해서){end}"), " 하기"),
        (r"\s*(부탁해|부탁|해야\s*함|해야\s*돼|해야지|할\s*것)[.!?~]*$".into(), ""),
        (r"아이디어$".into(), "아이디어 내기"),
    ]
    .into_iter()
    .map(|(p, to)| (Regex::new(&p).unwrap(), to))
    .collect()
});

/// 부탁하는 말을 일 제목으로: "표지 만들어 줘" → "표지 만들기"
pub fn tidy(s: &str) -> String {
    let s = one_line(&sub(&SOFT_WORD, &sub(&LEAD_WORD, s, ""), ""));
    let s = TITLES.iter().find(|(re, _)| has(re, &s)).map(|(re, to)| sub(re, &s, to)).unwrap_or(s);
    match head(s.trim_matches([' ', '.', '!', '?', '~']), 40) {
        s if s.is_empty() => "새 일".into(),
        s => s,
    }
}

/// 나누는 AI 가 단계를 적기 전의 세 단계.
pub fn default_plan(who: &str) -> Value {
    json!([
        {"t": "무엇을 원하는지 정리", "who": who, "s": "c"},
        {"t": "결과 만들기", "who": who, "s": "w"},
        {"t": "확인하고 저장", "who": who, "s": "w"},
    ])
}

// ---------------------------------------------------------------- 물음과 일 가르기
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 바로 답할 물음
    Ask,
    /// 줄에 세울 일
    Task,
    /// 애매함
    Unsure,
}

rx! {
    TASKISH = concat!(
        r"(해|만들어|써|작성해|정리해|고쳐|수정해|바꿔|보내|올려|옮겨|저장해|추가해|넣어|설치해|등록해|준비해|그려|뽑아|찾아|조사해|확인해|검토해|기획해|구축해|분석해|요약해|번역해|돌려|실행해",
        r"|(?:내려|다운)?받아|켜|꺼|닫아|열어|세어|틀어|비워|지워|멈춰|검색해|알아봐|구현해|적용해|기록해|분류해)\s*(줘|주세요|줄래|주라|놔|둬|봐\s*줘|봐줘|줄\s*수)|해야\s*(해|함|돼|한다|지|겠)|할\s*것\s*$|부탁|(하기|쓰기|만들기|고치기|알아보기)[\s.!~]*$",
        r"|(구현|적용|기록|분류|저장|정리|작성|수정|조사|분석|기획|요약|번역|설치|등록|준비|추가|실행|검색)해(\s*(라|봐))?[\s.!~]*$"
    );
    TELL = r"(알려|설명해|말해|가르쳐|얘기해)\s*(줘|주세요|줄래|줄\s*수)";
    ASK_END = r"(뭐야|뭐지|뭘까|뭔가요|일까|인가|인가요|인지|나요|가요|을까|ㄹ까|될까|할까|어때|어떨까|맞아|맞지|맞나|있어|없어|있나|없나|됐어|됐나|됐니|언제야|어디야|누구야|몇\s*\S+|얼마야|얼마나\s*\S+|왜\s*\S+|어떻게\s*\S+)[\s.!~]*$";
    // '줘' 없이 맡기는 말끝(바람·당위·제안·이름꼴)
    WANT = concat!(
        r"(으면|면)\s*(좋겠|좋겟|좋을\s*(듯|것\s*같))|해도\s*(돼|된다|괜찮아|좋아)[\s.!~]*(?!\?)|해\s*봐[\s.!~]*$|(해|하)라[\s.!~]*$|고\s*싶(어|다|네|은데|음)|있어야\s*(지|해|돼|겠|할\s*듯)|야\s*할\s*(듯|것\s*같)|해야겠",
        r"|(되|하|바뀌|보이|움직이|열리|뜨|나오)게\s*(해|하자|좀|만들어)?[\s.!~]*$|[가-힣](하|해|주)자[\s.!~]*$",
        r"|(없애|바꿔|고쳐|줄여|넣어|다듬어|새로\s*짜|다시\s*짜|구현해|적용해|세분화해|원상복구해|개선해|정리해|되돌려)\s*(라|봐|줘|주고|놔|둬)?[\s.!~]*$",
        r"|(높여|낮춰|늘려|줄여|바꿔|고쳐|만들어|없애|넣어|다듬어|맞춰|키워|살려)\s*주(고|면|시고)(\s|,|$)",
        r"|(하|쓰|출력하|보내|띄우|넣)지\s*마(라|세요|요)?[\s.!~]*$|(만들|할|낼|쓸|둘|볼|넣을|고칠)\s*것(?!\s*같)(?=[\s,.]|$)",
        r"|(변경|개선|수정|구현|적용|정리|조사|도입|추가|제거|삭제|통일|반영|설치)[\s.!~]*$",
        r"|[가-힣]\s?(줘|주세요|줄래|주라)(?=[\s.,!~]|$)|보여\s*(줘|주세요)|[가-힣]\s?주(고|시고)(?=[\s,]|$)",
        r"|(더|좀|조금|약간)\s*[가-힣]{1,5}게[\s.!~]*$|다시\s*(돌려|켜|해|만들어|올려|넣어)[\s.!~]*$|(돌려|켜|꺼)\s*(봐|줘)?[\s.!~]*$"
    );
    ASKED = r"(요청|부탁|말)\S{0,3}\s*했는데\s*(\S+\s*){0,2}(안\s*|아직|그대로|없)";
    // 고장 알림은 물음이 아니면 고쳐 달라는 말로 본다
    BROKEN = concat!(
        r"(오류|버그|에러)\S*\s*(있|나|떠|생)|안\s*(보여|보이네|눌려|눌러져|먹혀|열려|켜져|꺼져|나와|들려|넘어가|바뀌어|바뀌네)|(?<!나쁘)(?<!싫)(?<!괜찮)지\s*않(아|네|음|는다|고)|이렇게\s*(떠|나와|보여|돼|뜨네)|(보임|안\s*됨|깨짐|안\s*뜸)[\s.!~]*$|안\s*움직|동작\S*\s*않|작동\S*\s*(안|않)|어색하|끊기|깨져|깨지|찐빠",
        r"|너무\s*(자주|넓|좁|커|크|작|어둡|밝|많|느리|느려|길|짧|위태|뒤에|앞에|빨라|빠르|귀를)"
    );
    // 물음표 없이 묻는 말
    ASK_WORD = r"^\s*왜\s|(무슨|어떤|어느|무엇)\s.*(야|이야|니|냐|지|데)[\s.!~]*$|(뭐|뭘|몇|얼마|어디|언제|누가)\s*\S*\s*(남았어|있어|했어|됐어|돼|해|야)[\s.!~]*$|(왜|뭐|뭘|어떻게|언제|어디|누가|몇)\S*\s.*(거야|건데|거지|건지|는지|ㄹ지|뭘지|을지|일지|할지|될지)[\s.!~]*$|(뭘지|일지|될지|할지|을지)[\s.!~]*$";
    CHAT = concat!(
        r"(?i)^\s*(안녕\S*|하이|헬로|hi|hello|ㅎㅇ|굿모닝|좋은\s*아침|잘\s*자|고마워\S*|감사\S*|ㅇㅋ|오케이|ok|응|어|넵|네|아니|ㄴㄴ|ㅋ+|ㅎ+|\d{1,2}",
        r"|테스트\S*|시험\S*|\S{1,8}\s*(테스트|시험)\S*|(테스트|시험)\s*\S{1,6}|집\s*도착\S*|나\s*왔어\S*|들었어\S*",
        r"|(안녕\S*\s*)?.{0,24}(연결\s*)?(시험|테스트)(이야|입니다|이에요|예요|중|해\s*볼게|해볼게)\S*)[\s.!?~]*$"
    );
    CHAT_WORD = r"고마워|고맙|감사|좋아|좋네|ㅋㅋ|ㅎㅎ|귀엽|굿|대박|오케이|알겠어|알았어|수고|잘했어|최고";
    RECOMMEND = r"추천\s*(좀|해|해\s*줘|해줘|부탁|줘)|추천해\s*줄래|코스\s*(좀|알려)|코스[\s.!?~]*$|추천[\s.!?~]*$|날씨[\s.!?~]*$|몇\s*시[\s.!?~]*";
    DO = r"(해|돌려|올려|만들어|지워|옮겨|바꿔|고쳐|넣어|붙여|열어|닫아|켜|꺼|보내|합쳐|받아\s*와|가져\s*와)\s*([.!(]|$)";
    DO_THEN = r"(켜|꺼|돌려|올려|복사해|실행해|설치해|만들어|고쳐|바꿔|옮겨|지워|보내|붙여|합쳐|빌드해|배포해)(고|서)(\s|,|$)";
    HOW_WORD = r"(어떻게|왜|뭐|뭘|무엇|무슨|언제|어디|누가|어느|몇)";
    TOLD_AFTER = r"[가-힣]도\s|같이|함께|끝나면|끝내면|다\s*되면|마치면|올린\s*뒤|결과|했는지|됐는지|들어갔는지|만들었는지";
    // 되는지를 묻는 말끝은 먼저 답할 물음이다. 부탁하는 말끝은 그대로 일
    ASKING_END = r"(?i)([?？]|돼|되나|되니|될까|되나요|돼요|될까요|가능해|가능할까|가능한가|가능하니|가능해요|가능할까요|가능한가요|있어|있나|있니|있을까|있어요|있나요|있을까요|어때|어떨까|맞아|맞지|맞나)\s*(플롭|plop)?[\s.!~?？]*$";
    REQUEST_END = r"(?i)(줘|줘요|주세요|줄래|줄래요|주라|주실래요|주겠어|주겠니|줄\s*수\s*(있어|있나|있니|있을까|있어요|있나요|있을까요)|주실\s*수\s*(있어요|있나요|있을까요|있으세요)|부탁(해|해요|드려요|드립니다)?)\s*(플롭|plop)?[\s.!~?？]*$";
    SOCIAL = concat!(
        r"^(?:(?:나랑|잠깐|우리|나|오늘|좀|그냥|너무|정말|많이|한\s*마디만?|재밌는|재미있는|웃긴|따뜻한|짧은|심심해|심심한데|힘들어|힘들다|힘들었어|힘든데|지쳤어|피곤해|기분이\s*별로야)[, .!]*){0,8}",
        r"(?:수다|잡담|대화|얘기|이야기|농담|위로|응원|칭찬|말동무|놀아|괜찮다고)(?:나|를|을|도)?\s*(?:한\s*(?:마디|번)|하나|좀)?\s*(?:떨어|나눠|들려|해|해\s*보)?\s*(?:줘|주세요|줄래|하자|할까|자|해|떨자)[요.!?~ ]*$"
    );
    REPLY_END = r"(검색|찾아|알아|보여|들려|알려|조사|확인|비교|요약|번역|설명|추천|계산|골라|써|적어|지어)\s*(해|봐)?\s*(봐|줘요?|봐줘요?|주세요|줄래요?|주라|봐요)?[\s.!?~]*$";
    URL = r"https?://\S+";
    SENTENCES = r"[.!\n]+";
}

fn asks_mark(t: &str) -> bool {
    sub(&URL, t, "").contains(['?', '？'])
}

/// "…복사해. 끝나면 알려줘"처럼 시키는 말 뒤에 붙은 '알려 줘'인가.
fn tell_with_work(t: &str) -> bool {
    let rest = sub(&TELL, t, " ");
    let hit = SENTENCES
        .split(&rest)
        .filter_map(Result::ok)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|s| has(&TASKISH, s) || has(&WANT, s) || has(&DO, s) || span(&DO_THEN, s).is_some_and(|(a, _)| !has(&HOW_WORD, &s[..a])));
    hit
}

/// 알려 달라는 말인가.
pub fn tells(text: &str) -> bool {
    has(&TELL, text)
}

/// 시키는 말과 한 글에 온 "…도 같이 알려 줘"가 그 일의 결과를 알려 달라는 말인가.
pub fn report_ask(text: &str) -> bool {
    let t = strip_tag(text).0.trim();
    has(&TELL, t) && !t.contains(['?', '？']) && !has(&RECOMMEND, t) && !has(&ASK_WORD, t) && !has(&HOW_WORD, t) && has(&TOLD_AFTER, t)
}

/// 답 하나로 다 되는 부탁인가: 맨 끝에 한 말이 찾기·보기·글쓰기다("전부 사진 보여줘", "사과 문자 써 줘"). 만들고 고치는 일은 아니다.
pub fn by_reply(text: &str) -> bool {
    has(&REPLY_END, strip_tag(text).0.trim())
}

/// 인사와 짧은 대꾸, 물음표로 끝난 말: 맡길 일이 들었을 리 없다.
pub fn just_talk(text: &str) -> bool {
    let t = strip_tag(text).0.trim();
    let n = t.chars().count();
    n < 4 || has(&CHAT, t) || (n < 90 && has(&SOCIAL, t)) || t.ends_with(['?', '？'])
}

/// 물음인지 일인지 낱말로 어림한다.
pub fn kind(text: &str) -> Kind {
    let t = strip_tag(text).0.trim();
    let n = t.chars().count();
    if (n < 90 && has(&SOCIAL, t)) || (has(&TELL, t) && !tell_with_work(t)) {
        return Kind::Ask;
    }
    if has(&CHAT, t) || has(&RECOMMEND, t) || (n <= 12 && has(&CHAT_WORD, t) && !has(&TASKISH, t)) {
        return Kind::Ask;
    }
    if has(&TASKISH, t) {
        return if has(&ASKING_END, t) && !has(&REQUEST_END, t) { Kind::Unsure } else { Kind::Task };
    }
    if has(&ASKED, t) {
        return Kind::Task; // "요청했는데 안 움직이는데?"는 다시 해 달라는 말
    }
    if t.ends_with(['?', '？']) || (asks_mark(t) && !has(&WANT, t)) {
        return Kind::Ask;
    }
    if has(&WANT, t) || (has(&BROKEN, t) && !t.starts_with('왜')) {
        return Kind::Task;
    }
    if has(&ASK_END, t) || has(&ASK_WORD, t) {
        return Kind::Ask;
    }
    Kind::Unsure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_and_tasks_are_told_apart() {
        for (t, k) in [
            ("표지 다시 만들어 줘", Kind::Task),
            ("내일 날씨 어때?", Kind::Ask),
            ("안녕", Kind::Ask),
            ("왜 안 켜지는 거야", Kind::Ask),
            ("글씨가 너무 작아", Kind::Task),
            ("삭제해 줘, 이런 것도 돼?", Kind::Unsure),
            ("보고서 줄 수 있어?", Kind::Ask),
            ("파일 복사해. 끝나면 알려줘", Kind::Task),
            ("보관함", Kind::Unsure),
        ] {
            assert_eq!(kind(t), k, "{t}");
        }
    }

    #[test]
    fn text_splits_only_where_both_sides_stand() {
        assert_eq!(split("표지 만들어 줘. 보고서 정리해 줘"), ["표지 만들어 줘", "보고서 정리해 줘"]);
        assert_eq!(split("한 줄로 답해 줘. 파일은 만들지 마."), ["한 줄로 답해 줘. 파일은 만들지 마."]);
        assert_eq!(split("사과, 배 그리고 감 정리해 줘").len(), 1);
        assert_eq!(split("할 일\n우유 사기\n책 반납하기"), ["할 일: 우유 사기", "할 일: 책 반납하기"]);
        assert_eq!(split("표 만들어 줘\n(프로젝트: 여행)"), ["표 만들어 줘"]);
    }

    #[test]
    fn titles_are_short_nouns() {
        assert_eq!(tidy("표지를 좀 만들어 줘!"), "표지 만들기");
        assert_eq!(tidy("음 자료 정리해 줘"), "자료 정리하기");
        assert_eq!(tidy("?"), "새 일");
        assert_eq!(strip_tag("안녕\n(프로젝트: 여행)"), ("안녕", "(프로젝트: 여행)"));
        assert_eq!(tag_name("(프로젝트: 여행)"), "여행");
    }
}

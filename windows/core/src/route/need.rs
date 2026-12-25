//! 부탁 하나에 필요한 것: 어떤 일이고 얼마나 어렵고 무엇을 할 수 있어야 하나(server/route.py 의 request).
//! 나누는 AI 가 적어 준 것이 있으면 그것을, 없으면 낱말로 짐작한다. AI 를 따로 부르지 않는다.
use super::alloc::{History, Pace};
use super::Want;
use crate::util::*;
use regex::Regex;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// 일의 종류. 앞의 것이 먼저 걸린다.
pub const KINDS: [&str; 8] = ["research", "longread", "media", "code", "write", "files", "think", "simple"];
pub const EASY: i64 = 2;
pub const NORMAL: i64 = 3;
pub const HARD: i64 = 4;

const ATTACHED: &str = "\n\n[첨부]\n";

static WORDS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    let rx = |p: &str| Regex::new(&format!("(?i){p}")).unwrap();
    vec![
        (
            "research",
            rx(
                r"인터넷|웹에서|구글|검색|조사|알아\s*봐|알아\s*보|최신|요즘|뉴스|동향|트렌드|가격|최저가|후기|리뷰|시세|날씨|환율|출처|사례|통계|자료\s*(를|좀)?\s*찾|찾아\s*봐|비교해",
            ),
        ),
        (
            "longread",
            rx(
                r"(pdf|논문|보고서|영상|유튜브|youtube|강의|회의록|녹취|전문|기본서|교재|책|문서|자료|파일들)\S*?(?:\s+\S+?){0,3}\s*(읽|요약|훑|분석|정리)|요약해|긴\s*글|통째로|전부\s*읽|다\s*읽|youtu\.?be|유튜브",
            ),
        ),
        (
            "media",
            rx(
                r"(그림|이미지|일러스트|삽화|포스터|썸네일|아이콘|로고|사진|영상|동영상|배경화면)\S*?(?:\s+(?:을|를|도|좀))?(?:\s+\S+?){0,2}\s*(그려|만들|생성|뽑아|편집|합성)|그려\s*(줘|주|봐)|(영상|동영상|유튜브|음성|녹음)\S*?(?:\s+\S+?){0,2}\s*(보고|듣고|받아\s*써|자막)",
            ),
        ),
        (
            "code",
            rx(
                r"코드|코딩|버그|에러|오류\s*(를|좀)?\s*고|스크립트|프로그램\s*(을|를)?\s*(만들|짜|고쳐)|함수|배포|빌드|\bgit\b|깃허브|github|html|css|파이썬|python|swift|자바스크립트|javascript|\bapi\b|웹사이트|사이트\s*(를|을)?\s*(만들|고쳐)|개발|디버그|리팩터|앱\s*(을|를)?\s*(만들|고쳐)|서버",
            ),
        ),
        (
            "write",
            rx(
                r"(글|문장|초안|원고|공문|메일|편지|해설|안내문|소개글|기획안|계획서|대본|발표문|자소서|에세이|보고서|문구|카피)\S*?(?:\s+\S+?){0,3}\s*(써|작성|다듬|첨삭|윤문|고쳐|만들)|다듬어|첨삭|윤문",
            ),
        ),
        (
            "files",
            rx(
                r"(파일|폴더|바탕화면|다운로드|디렉터리)\S*?(?:\s+\S+?){0,3}\s*(정리|옮겨|이름|찾아|모아|백업|복사|압축|바꿔)|용량|백업해|세션\s*(을|를)?\s*닫|프로그램\s*(을|를)?\s*(꺼|켜|종료)|캘린더|일정\s*(을|를)?\s*(넣|등록|잡)|메일\s*(을|를)?\s*보내|드라이브|단축어",
            ),
        ),
        (
            "think",
            rx(
                r"추천|아이디어|의견|어떻게\s*생각|어떨까|브레인스토밍|더\s*나은\s*방법|설계|기획|전략|구조\s*(를|을)?\s*잡|아키텍처|방향\s*(을|를)?\s*(잡|정)|장단점|따져|계획\s*(을|를)?\s*세|로드맵|어떻게\s*하면\s*좋",
            ),
        ),
        ("simple", rx(r"번역|맞춤법|한\s*줄로|간단히|짧게|제목\s*(을|를)?\s*지어|이름\s*(을|를)?\s*지어|계산해|몇\s*(개|명|일|시간)")),
    ]
});
static FEEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)디자인|시안|모션|애니메이션|느낌|분위기|세련|예쁘|아름답|매끄럽|자연스럽|손맛|감성|로고|포스터|색감|글꼴|레이아웃|문구|카피|이름\s*(을|를)?\s*지",
    )
    .unwrap()
});
static RISK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)운영\s*(서버|에|중)|실서버|프로덕션|production|배포|삭제|지워|결제|송금|발송|제출|게시|마이그레이션|덮어\s*써|초기화|되돌릴\s*수\s*없")
        .unwrap()
});
static WEB_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)https?://").unwrap());
static PHOTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^- 사진: ").unwrap());
/// 받아쓰지 못한 음성은 직접 들어야 하고, 장면을 뽑지 못한 영상(taken::look 이 적는 말)은 직접 보아야 한다
static VOICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^- 음성: .*\n\s*받아쓴 글: 없음|^  \(영상 파일인데").unwrap());

/// 부탁에 필요한 것과, 고를 때 함께 볼 사정.
#[derive(Clone, Debug, Default)]
pub struct Need {
    /// 일의 종류. 모르면 빈 글
    pub kind: String,
    /// 종류를 어떻게 알았나: ai, rule, 또는 빈 글
    pub by: &'static str,
    pub web: bool,
    pub see: bool,
    pub hear: bool,
    /// 로그인된 웹이나 앱 화면을 직접 눌러야 끝나나. 나누는 AI 가 적은 것만 본다
    pub hands: bool,
    /// Codex 는 맡지 못하나: 그 화면 도구 앞에는 결제·제출을 막는 문이 없어, Super 일에서 plop 의 Chrome 확장 없이 화면을 누르는 것은 Claude 만 한다
    pub no_codex: bool,
    pub long: bool,
    pub heavy: bool,
    pub light: bool,
    /// 보고 느끼는 완성도로 갈리는 일
    pub feel: bool,
    /// 잘못되면 되돌리기 어려운 일
    pub risk: bool,
    /// 크기를 더하기 앞의 난이도(2~4)
    pub lv: i64,
    /// 맡을 AI 가 갖춰야 할 등급(2~5)
    pub level: i64,
    /// 검토에서 모자랐던 결과를 다시 고치는 일
    pub stuck: bool,
    /// 남이 한 것을 읽고 고칠 곳만 짚는 일
    pub review: bool,
    pub quick: bool,
    /// 이 대화에서 방금 답한 AI
    pub stay: String,
    pub redo: i64,
    /// 아끼는 정도: quality balance save
    pub save: String,
    /// AI 이름 → 한도를 쓰는 빠르기
    pub pace: HashMap<String, Pace>,
    pub past: Arc<History>,
}

/// 글에서 걸리는 일의 종류들.
pub fn kinds_in(text: &str) -> Vec<&'static str> {
    let body = text.split_once(ATTACHED).map(|x| x.0).unwrap_or(text);
    WORDS.iter().filter(|(_, re)| re.is_match(body)).map(|x| x.0).collect()
}

pub fn read(w: &Want) -> Need {
    let (body, files) = w.text.split_once(ATTACHED).unwrap_or((&w.text, ""));
    let told = KINDS.iter().find(|k| **k == st(&w.need)).copied();
    let kinds = kinds_in(body);
    let kind = told.or(kinds.first().copied()).unwrap_or("");
    let says = |u: &str| w.uses.split(',').any(|x| x.trim() == u);
    // AI 가 종류를 적어 주었으면 낱말에 걸린 것으로 조건을 더하지 않는다("설문 조사 정리"는 인터넷 조사가 아니다)
    let guess = |hit: bool| told.is_none() && hit;
    let lv = match w.level.as_str() {
        "easy" => EASY,
        "normal" => NORMAL,
        "hard" => HARD,
        _ if kind == "simple" => EASY,
        _ => NORMAL,
    };
    let heavy = w.size == "heavy";
    Need {
        kind: kind.into(),
        by: if told.is_some() {
            "ai"
        } else if kind.is_empty() {
            ""
        } else {
            "rule"
        },
        web: says("web") || kind == "research" || guess(kinds.contains(&"research") || WEB_LINK.is_match(body)),
        long: says("long") || kind == "longread" || guess(kinds.contains(&"longread")),
        see: says("see") || PHOTO.is_match(files) || crate::reading::any(body),
        hear: says("hear") || VOICE.is_match(files),
        hands: says("hands"),
        no_codex: says("hands") && w.unasked && !w.linked && !w.review && !w.quick, // 검토는 화면을 누르지 않는다
        feel: says("feel") || guess(FEEL.is_match(body)),
        risk: says("risk") || guess(RISK.is_match(body)),
        heavy,
        light: w.size == "light",
        lv,
        level: (lv + heavy as i64).min(5),
        stuck: w.stuck,
        review: w.review,
        quick: w.quick,
        stay: w.stay.clone(),
        redo: w.redo,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(text: &str) -> Want {
        Want { text: text.into(), ..Default::default() }
    }

    #[test]
    fn words_tell_the_kind_of_work() {
        assert_eq!(read(&want("요즘 노트북 가격 비교해 줘")).kind, "research");
        assert_eq!(read(&want("로그인 버그 고쳐 줘")).kind, "code");
        assert_eq!(read(&want("이 문장 번역해 줘")).lv, EASY);
        assert_eq!(read(&want("안녕")).kind, "");
        let r = read(&Want { need: "write".into(), text: "설문 조사 정리".into(), ..Default::default() });
        assert!(r.kind == "write" && !r.web && r.by == "ai");
    }

    #[test]
    fn a_photo_needs_an_ai_that_can_see() {
        let r = read(&want("이거 뭐야\n\n[첨부]\n- 사진: a.png\n- 음성: b.m4a\n  받아쓴 글: 없음"));
        assert!(r.see && r.hear);
        assert!(!read(&want("사진 보여 줘")).see);
    }

    #[test]
    fn a_big_job_needs_a_stronger_ai() {
        let r = read(&Want { level: "hard".into(), size: "heavy".into(), uses: "feel,risk".into(), need: "think".into(), ..Default::default() });
        assert!((r.lv, r.level, r.feel, r.risk) == (HARD, 5, true, true));
    }
}

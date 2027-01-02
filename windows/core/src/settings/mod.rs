//! 설정 찾기(server/prefs.py): 찾기 창에서 친 말이나 "알림 소리 바꿔 줘" 같은 한 줄이 어느 설정 장인지 알아낸다.
use crate::i18n;
use crate::pieces::features;
use crate::prelude::*;
use crate::rules;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

struct Page {
    id: &'static str,
    page: &'static str,
    label: &'static str,
    /// 사람들이 이 설정을 찾을 때 쓰는 말
    said: &'static str,
    /// 이 조각이 붙어 있을 때만 있는 장
    needs: &'static str,
}

const fn page(id: &'static str, page: &'static str, label: &'static str, said: &'static str, needs: &'static str) -> Page {
    Page { id, page, label, said, needs }
}

const PAGES: [Page; 18] = [
    page("notify.sound", "notify", "알림 소리", "알림 소리 소리 벨 진동", "notice"),
    page("notify.quiet", "notify", "조용한 시간", "조용한 시간 방해 금지 밤 알림 끄기", "notice"),
    page("notify.when", "notify", "알림 받을 때", "알림 언제 끝남 실패 확인할 것 푸시", "notice"),
    page("perm.level", "perm", "권한 단계", "권한 단계 basic manual auto super 허락 허용 외부 전송", ""),
    page("ai.order", "ai", "맡길 AI", "맡길 ai 모델 claude gemini codex 순서 엔진", ""),
    page("ai.accounts", "ai", "AI 계정", "계정 로그인 claude 계정 바꾸기 전환", ""),
    page("usage.read", "usage", "사용량", "사용량 한도 읽기 잔액 크레딧 돈", ""),
    page("mac.awake", "mac", pc!("PC 깨어 있기"), "잠자기 깨어 있기 절전 sleep", "awake"),
    page("mac.devices", "mac", "연결된 기기", "기기 폰 연결 짝 끊기 아이폰", "link"),
    page("keys", "keys", "키 보관소", "키 api 키 열쇠 보관소 비밀", "keybox"),
    page("addons", "addons", "내 기능", "내 기능 애드온 에이전트 기능 붙이기", "addons"),
    page("signals", "signals", "지켜보기", "지켜보기 외부 알림 바깥 신호 서버 멈춤 웹훅 github 깃허브 알림 받기", "signals"),
    page("schedule", "schedule", "자동화", "자동화 예약 되풀이 반복", "schedule"),
    page("memory", "memory", "기억", "기억 메모리 나에 대해", "memory"),
    page("backup", "backup", "백업", "백업 되살리기 복원", "backup"),
    page("diag", "diag", "문제 알리기", "진단 문제 알리기 오류 보고 로그", "diag"),
    page("lang", "lang", "언어", "언어 영어 한국어 language", ""),
    page("update", "update", "업데이트", "업데이트 새 버전 새 판", "selfupdate"),
];

fn plain(s: &str) -> String {
    let kept: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { ' ' }).collect();
    one_line(&kept)
}

/// 찾는 말에 가까운 장부터 (점수, 장).
fn find(q: &str) -> Vec<(usize, &'static Page)> {
    let q = plain(q);
    let words: HashSet<&str> = q.split_whitespace().collect();
    let on = features();
    let score = |p: &Page| {
        let named = if q.contains(&plain(p.label)) { 3 } else { 0 };
        named + p.said.split(' ').collect::<HashSet<_>>().intersection(&words).count()
    };
    let mut hits: Vec<_> = PAGES.iter().filter(|p| p.needs.is_empty() || on.contains_key(p.needs)).map(|p| (score(p), p)).filter(|h| h.0 > 0).collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits
}

fn card(score: usize, p: &Page) -> Value {
    json!({"id": p.id, "page": p.page, "label": p.label, "score": score})
}

/// 받은 한 줄이 설정을 열어 달라는 말이면 그 장. 앱을 만들어 달라는 부탁("다크 모드 켜는 화면 만들어 줘")을 가로채지 않게
/// 설정 이름이 그대로 있거나, "설정"이나 "plop" 이 함께 있을 때만. 이 말을 읽을 AI 가 있으면(read) 여는 말뿐일 때만 연다.
pub fn asked(text: &str, read: bool) -> Option<Value> {
    static DO: LazyLock<Regex> = LazyLock::new(|| Regex::new("바꿔|바꾸|켜|꺼|열어|보여|어디|설정|끄고").unwrap());
    static MAKE: LazyLock<Regex> = LazyLock::new(|| Regex::new("만들|코드|에이전트|추가해|짜 줘|구현|앱에|화면에|꺼내").unwrap());
    if text.contains('\n') || text.chars().count() > 40 || !DO.is_match(text) || MAKE.is_match(text) {
        return None;
    }
    let (score, p) = find(text).into_iter().next()?;
    let sure = plain(text).contains(&plain(p.label)) || text.contains("설정") || text.to_lowercase().contains("plop") && score > 1;
    (sure && (!read || plainly(text, p))).then(|| card(score, p))
}

/// 그 설정을 열거나 바꾸자는 말뿐인가. "그 언어 어디서 배워?"는 아니다.
fn plainly(text: &str, p: &Page) -> bool {
    static WAY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("바꿔|바꾸|켜|꺼|끄|열어|열|보여|고쳐|어디서|어디|어떻게|설정|화면|창|페이지|있어|있지|들어가").unwrap());
    let label = p.label.to_lowercase();
    let joined = label.replace(' ', "");
    let mut words: Vec<&str> = p.said.split(' ').chain(label.split(' ')).chain([label.as_str(), joined.as_str()]).collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.len())); // 긴 것부터 걷어야 "알림 소리"에서 "소리"만 남지 않는다
    let rest = words.iter().fold(one_line(&text.to_lowercase()), |t, w| t.replace(w, " "));
    rules::only_filler(&WAY.replace_all(&rest, " "))
}

/// 여는 말에 할 답: "설정 > 백업을 열게요."
pub fn opening(card: &Value) -> String {
    let label = st(&card["label"]);
    format!("설정 > {label}{} 열게요.", if jong(label) { "을" } else { "를" })
}

fn search(_: &A, rq: &Rq) -> Res {
    let q = head(rq.q("q").unwrap_or(""), 100);
    // 영어로 쓰는 사람은 영어 이름으로 찾는다
    let mut items: Vec<Value> = find(&q).into_iter().map(|(n, p)| card(n, p)).collect();
    if items.is_empty() && !i18n::is_ko() {
        let want = q.trim().to_lowercase();
        items = PAGES.iter().filter(|p| !want.is_empty() && i18n::t(p.label).to_lowercase().contains(&want)).map(|p| card(1, p)).collect();
    }
    items.truncate(8);
    Ok(json!({"q": q, "items": items}).into())
}

pub const PIECE: Piece = Piece { name: "prefs", routes: |r| r.get("/settings/find", search), ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;

    fn opens(text: &str) -> Option<String> {
        asked(text, false).map(|v| st(&v["id"]).to_string())
    }

    #[test]
    fn only_a_wish_to_open_a_setting_opens_it() {
        assert_eq!(opens("사용량 보여 줘").as_deref(), Some("usage.read"));
        assert_eq!(opens("plop 설정에서 언어 바꾸고 싶어").as_deref(), Some("lang"));
        assert_eq!(opens("백업 어디서 해?").as_deref(), Some("backup"));
        for other in ["언어 바꾸는 화면 만들어 줘", "내일 날씨 어때?", "이 표를 영어로 바꿔 줘", "사용량을 그래프로 그리는 앱 만들어 줘"]
        {
            assert_eq!(opens(other), None, "{other}");
        }
    }

    #[test]
    fn a_line_that_says_more_is_left_to_the_ai() {
        for yes in ["설정에서 백업 열어 줘", "알림 소리 바꿔 줘", "plop 설정에서 언어 바꾸고 싶어", "권한 단계 어디서 바꿔?"]
        {
            assert!(asked(yes, true).is_some(), "{yes}");
        }
        for no in ["그 언어 어디서 배워?", "카메라 사용량 보여 주는 표 정리해 줘"] {
            assert!(asked(no, true).is_none(), "{no}");
        }
        assert_eq!(opening(&card(1, &PAGES[14])), "설정 > 백업을 열게요.");
        assert_eq!(opening(&card(1, &PAGES[16])), "설정 > 언어를 열게요.");
    }

    #[test]
    fn a_page_that_is_not_there_yet_is_not_offered() {
        assert!(find("언어").iter().any(|h| h.1.id == "lang"));
        let on = features();
        for p in PAGES.iter().filter(|p| !p.needs.is_empty()) {
            assert_eq!(find(p.label).iter().any(|h| h.1.id == p.id), on.contains_key(p.needs), "{}", p.label);
        }
    }
}

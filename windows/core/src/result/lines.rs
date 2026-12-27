//! AI 가 마지막 답 끝에 적는 줄(요약:, 바뀐 것:, 파일: …) 읽기(server/outgate.py 의 parse, prompts/work.md 의 [끝맺는 줄]).
//! AI 마다 적는 모양이 조금씩 다르다: 굵게 쓰거나 목록 점을 붙이거나 전각 쌍점을 쓴다. 모두 같은 줄로 읽는다.
use super::plain::{grp, has, rx, sub};
use fancy_regex::Regex;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// 줄 앞에 붙는 꾸밈(목록 점, 번호, 인용, 제목, 굵게)
const LEAD: &str = r"^[ \t]*(?:(?:[-*•>]|#{1,6}|\d{1,2}[.)])[ \t]+)*(?:\*\*|__)?[ \t]*";
/// 이름 뒤의 쌍점과 굵게 표시
const TAIL: &str = r"[ \t]*(?:\*\*|__)?[ \t]*[:：][ \t]*(?:\*\*|__)?[ \t]*";

/// 사람에게 한 말에서 빼는 줄의 이름.
const KEYS: &str = r"(?:요약|핵심|바뀐\s*것|더\s*알아\s*둘\s*것|보여\s*줄\s*것|근거|파일|못\s*한\s*것|남는\s*것|내가\s*할\s*일|다음|다시\s*켜기|판정|고칠\s*것|판단|확인할\s*것|고르기|일정\s*적기|로그인|예약|맡기기|묻기|시안|검토(?:\s*확인)?|올리기|제목|아이폰)";

rx!(NONE, r"^\s*(없음|없어요|없습니다|해당\s*없음|-)\s*[.]?\s*(?:\*\*)?\s*$");
rx!(END_LINE, format!(r"(?m){LEAD}(?:{KEYS}{TAIL}|필요\s*없음{TAIL}a\d+\b).*$"));
rx!(STAGE, r"(?m)^[ \t]*\[(?:단계[ \t]*\d+|검토|보고)\][ \t]*$");
// 이 줄 뒤가 사람에게 전하는 글이다(prompts/work.md)
rx!(SAID, r"(?m)^[ \t]*\[보고\][ \t]*$");
rx!(PLAN_LINE, r"(?m)^[ \t]*\[이어[ \t]*계획\].*$");
rx!(ARROW, r"\s*(?:→|->|=>|⇒)\s*");
rx!(EMPTY_LINES, r"\n{3,}");

/// 이름마다 정규식 하나를 만들어 두고 다시 쓴다.
fn key_rx(key: &'static str) -> Arc<Regex> {
    static MADE: LazyLock<Mutex<HashMap<&'static str, Arc<Regex>>>> = LazyLock::new(Default::default);
    MADE.lock().entry(key).or_insert_with(|| Arc::new(Regex::new(&format!("(?m){LEAD}{key}{TAIL}(.+)$")).unwrap())).clone()
}

/// 그 이름의 줄들의 값. "없음"은 뺀다.
pub fn all(text: &str, key: &'static str) -> Vec<String> {
    raw(text, key).into_iter().filter(|s| !has(&NONE, s)).collect()
}

/// "없음"도 넣은 그 이름의 줄들.
pub fn raw(text: &str, key: &'static str) -> Vec<String> {
    let re = key_rx(key);
    let clean = |s: &str| {
        let s = s.trim();
        // 줄 전체를 굵게 쓴 꼴("**요약: 했어요**")은 뒤의 표시가 남는다
        let s = if s.matches("**").count() % 2 == 1 { s.strip_suffix("**").unwrap_or(s) } else { s };
        s.trim().to_string()
    };
    re.captures_iter(text).flatten().map(|c| clean(grp(&c, 1))).filter(|s| !s.is_empty()).collect()
}

/// 그 이름의 마지막 줄.
pub fn last(text: &str, key: &'static str) -> Option<String> {
    all(text, key).pop()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub before: String,
    pub after: String,
}

/// '전 → 후' 한 줄. 화살표가 없으면 after 만.
pub fn change(s: &str) -> Option<Change> {
    let s = crate::util::one_line(s);
    let s = s.trim_matches(['-', ' ']);
    let mut parts = ARROW.splitn(s, 2).flatten();
    let (a, b) = (parts.next().unwrap_or("").trim(), parts.next().unwrap_or("").trim());
    if !a.is_empty() && !b.is_empty() {
        return Some(Change { before: a.into(), after: b.into() });
    }
    (!s.is_empty()).then(|| Change { before: String::new(), after: s.into() })
}

/// '이름 | 내용' 한 줄. 막대가 없으면 내용만.
pub fn point(s: &str) -> Option<[String; 2]> {
    let (name, text) = s.split_once('|').unwrap_or(("", s));
    let text = text.trim();
    (!text.is_empty() && !has(&NONE, text)).then(|| [name.trim_matches([' ', '-', '·', '*']).into(), text.into()])
}

/// 칸을 | 로 나눈다. 모자라는 칸은 빈 글.
pub fn columns<const N: usize>(s: &str) -> [String; N] {
    let mut it = s.splitn(N, '|');
    std::array::from_fn(|_| it.next().unwrap_or("").trim().to_string())
}

/// 사람에게 전하는 글이라고 표시한 것이 있나.
pub fn is_said(text: &str) -> bool {
    has(&SAID, text)
}

/// [보고] 표시가 있으면 그 뒤만.
pub fn reported(text: &str) -> &str {
    SAID.find_iter(text).flatten().last().map_or(text, |m| &text[m.end()..])
}

/// [보고] 표시 줄을 뺀 글.
pub fn unmarked(text: &str) -> String {
    sub(&SAID, text, |_| String::new())
}

/// AI 가 마지막에 사람에게 한 말: 마지막 [단계]·[검토]·[보고] 표시 뒤의 글에서 끝맺는 줄을 뺀 것.
pub fn last_words(text: &str) -> String {
    let from = STAGE.find_iter(text).flatten().last().map(|m| m.end()).unwrap_or(0);
    let t = sub(&END_LINE, &text[from..], |_| String::new());
    let t = sub(&PLAN_LINE, &t, |_| String::new());
    let t = sub(&EMPTY_LINES, &t, |_| "\n\n".into());
    let t = t.trim();
    let skip = t.chars().count().saturating_sub(6000);
    t.chars().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_lines_are_read_in_any_dress() {
        let t = "본문이에요.\n\n**요약:** 다 했어요.\n- 바뀐 것: 가 → 나\n**바뀐 것**: 다 -> 라\n근거： 시험을 돌렸어요\n파일: 없음\n**요약: 끝냈어요.**";
        assert_eq!(all(t, "요약"), ["다 했어요.", "끝냈어요."]);
        assert_eq!(all(t, r"바뀐\s*것").iter().filter_map(|s| change(s)).count(), 2);
        assert_eq!(all(t, "근거"), ["시험을 돌렸어요"]);
        assert!(all(t, "파일").is_empty());
        assert_eq!(last_words(t), "본문이에요.");
    }

    #[test]
    fn a_change_without_an_arrow_keeps_the_result() {
        assert_eq!(change("새 글을 만들었어요"), Some(Change { before: String::new(), after: "새 글을 만들었어요".into() }));
        assert_eq!(change("없던 단추 => 생김").unwrap().before, "없던 단추");
        assert_eq!(change("  "), None);
    }

    #[test]
    fn words_after_the_last_stage_are_kept() {
        assert_eq!(last_words("[단계 1]\n찾는 중\n[단계 2]\n다 찾았어요\n요약: 찾았어요"), "다 찾았어요");
        assert_eq!(columns::<3>("이름 | 방법"), ["이름", "방법", ""]);
    }
}

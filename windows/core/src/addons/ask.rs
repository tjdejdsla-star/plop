//! 말로 부르기: 기능이 적어 둔 부르는 말("주간회의 정리")이 든 짧은 부탁이면 지금 한 번 돈다.
use super::book::{self, Addon};
use super::run;
use crate::prelude::*;
use crate::rules;
use crate::threads::text::rx;

rx!(ASKS, r"[?？]|어떻게|뭐야|뭔가요|왜");
rx!(GAP, r"[\s.!~]+");
rx!(HOW, r"시작|돌려|실행|부탁|정리|만들어");

fn bare(s: &str) -> String {
    GAP.replace_all(s, "").into_owned()
}

/// 물음이나 긴 글은 가로채지 않는다.
fn called(s: &Store, text: &str) -> Option<(Addon, String)> {
    let t = text.trim();
    if t.is_empty() || t.contains('\n') || t.chars().count() > 40 || ASKS.is_match(t) {
        return None;
    }
    let said = bare(t);
    book::load(s).into_iter().filter(|a| a.error.is_none() && !a.tool()).find_map(|a| {
        let word = a.asks().into_iter().filter(|w| !bare(w).is_empty() && said.contains(&bare(w))).max_by_key(|w| w.chars().count())?;
        Some((a, word))
    })
}

/// 글이 그 부르는 말뿐인가. "주간회의 정리한 표 고쳐 줘"처럼 다른 부탁이 섞였으면 아니다.
fn only(text: &str, word: &str) -> bool {
    let letters: Vec<String> = bare(word).chars().map(|c| regex::escape(&c.to_string())).collect();
    let rest = regex::Regex::new(&letters.join(r"\s*")).map(|re| re.replace_all(text, " ").into_owned());
    rest.is_ok_and(|rest| rules::only_filler(&HOW.replace_all(&rest, " ")))
}

/// 기능을 부르는 말이면 돌리기 시작하고 (답, 그 기능)을 준다. by_ai 는 이 말을 대화 AI 가 읽을 수 있나.
pub fn at_once(app: &A, text: &str, by_ai: bool) -> Option<(String, String)> {
    let (a, word) = called(&app.store, text)?;
    if by_ai && !only(text, &word) {
        return None;
    }
    let what = format!("{}{}", a.name, if jong(&a.name) { "을" } else { "를" });
    let (to, id) = (a.label().to_string(), a.id.clone());
    let how = if run::start(app, a, true) { "시작할게요" } else { "이미 하고 있어요" };
    Some((format!("{what} {how}. 끝나면 '{to}'에 알릴게요."), id))
}

#[cfg(test)]
pub(super) fn who(s: &Store, text: &str) -> Option<String> {
    called(s, text).map(|(a, _)| a.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_mixed_with_another_wish_is_left_to_the_ai() {
        assert!(only("주간회의 정리해 줘", "주간회의 정리") && only("주간 회의정리 지금 시작해 줘", "주간회의 정리"));
        assert!(!only("주간회의 정리한 표 고쳐 줘", "주간회의 정리"));
    }
}

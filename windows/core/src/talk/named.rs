//! 사람이 말로 정한 AI(server/route.py named·who). "제미나이로 조사해 줘"는 낱말로 알고, 걸음마다 정한 것은 나누는 AI 가 읽고 적는다(plan.md 의 who).
use crate::engines::{self, E};
use crate::prelude::*;
use crate::talk::ATT_MARK;
use regex::Regex;
use std::collections::BTreeSet;

/// 이름 바로 뒤에 와서 "맡겼다"는 뜻이 되는 말.
const HOW: &str = r"\s*(?:로|으로|한테|에게|보고)\S*?(?:\s+\S+?){0,4}?\s*(?:해|시켜|맡겨|물어|부탁|처리|답|돌려|써|만들|찾|조사|정리)";

/// 부르는 말과 모델. 그 AI 면 아무 모델이나 좋으면 모델이 비어 있다.
fn aliases(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "claude_code" => &[
            ("클로드", ""),
            ("claude", ""),
            ("오푸스", "opus"),
            ("opus", "opus"),
            ("소네트", "sonnet"),
            ("소넷", "sonnet"),
            ("sonnet", "sonnet"),
            ("페이블", "fable"),
            ("fable", "fable"),
            ("하이쿠", "haiku"),
            ("haiku", "haiku"),
        ],
        "agy" => &[("제미나이", ""), ("재미나이", ""), ("gemini", "")],
        "codex" => &[("코덱스", ""), ("codex", ""), ("챗지피티", ""), ("gpt", "")],
        "openai" => &[("로컬", ""), ("local", ""), ("내 컴퓨터", ""), ("젬마", ""), ("gemma", "")],
        _ => &[],
    }
}

/// 글에 이름이 나온 AI 들("claude", "claude:opus"). tail 은 이름 바로 뒤에 와야 하는 말.
fn said(text: &str, all: &[E], tail: &str) -> BTreeSet<String> {
    let text = text.split(ATT_MARK).next().unwrap_or("");
    let has = |word: &str| Regex::new(&format!("(?i){}{tail}", regex::escape(word))).is_ok_and(|re| re.is_match(text));
    let mut kinds = BTreeSet::new();
    let mut out = BTreeSet::new();
    for e in all {
        let label = e.label();
        // 같은 AI 의 계정이 여럿이면 두루 부르는 말은 앞의 것 하나로 본다
        let common: &[_] = if kinds.insert(e.kind().to_string()) { aliases(e.kind()) } else { &[] };
        let own = [e.name(), label.as_str()].into_iter().filter(|w| !["", "AI", "로컬 모델"].contains(w)).map(|w| (w, ""));
        for (_, model) in common.iter().copied().chain(own).filter(|(w, _)| has(w)) {
            out.insert(if model.is_empty() { e.name().into() } else { format!("{}:{model}", e.name()) });
        }
    }
    out
}

fn name_of(ai: &str) -> &str {
    ai.split(':').next().unwrap_or(ai)
}

/// 짚은 것이 AI 하나면 그것. 모델까지 하나로 짚었으면 모델도.
fn one(refs: &BTreeSet<String>) -> Option<String> {
    let names: BTreeSet<&str> = refs.iter().map(|r| name_of(r)).collect();
    if names.len() != 1 {
        return None;
    }
    let models: Vec<&String> = refs.iter().filter(|r| r.contains(':')).collect();
    Some(if let [only] = models[..] { only.clone() } else { names.first()?.to_string() })
}

/// 글에서 AI 하나를 짚어 시켰으면 그 AI. 둘 넘게 짚었으면 누가 무엇을 맡는지 낱말로는 알 수 없어 None.
fn asked(text: &str, all: &[E]) -> Option<String> {
    one(&said(text, all, HOW))
}

/// 나누는 AI 가 적은 이름 → 맡길 AI. 받은 글에 그 이름이 정말 나올 때만 믿는다(나누는 AI 가 스스로 고른 것이 아니게).
fn trusted(name: &str, text: &str, all: &[E]) -> Option<String> {
    let ai = one(&said(name, all, ""))?;
    let there = said(text, all, "");
    if there.contains(&ai) {
        return Some(ai);
    }
    there.iter().map(|t| name_of(t)).find(|n| *n == name_of(&ai)).map(String::from)
}

/// 글에서 짚은 AI. 지금 쓸 수 있을 때만.
pub(super) fn named(text: &str) -> Option<String> {
    asked(text, &engines::all()).filter(|ai| engines::get(name_of(ai)).is_some_and(|e| e.available()))
}

/// 나눈 일과 미션에 적힌 who 를 맡길 AI 로 바꾼다. 믿을 수 없으면 비운다.
pub(super) fn mark(items: &mut [Value], text: &str) {
    let all = engines::all();
    let fix = |v: &mut Value| {
        // 이름 하나를 목록으로 적는 AI 도 있다
        let name = v["who"].as_str().or_else(|| v["who"][0].as_str()).unwrap_or("").to_string();
        v["who"] = json!(trusted(&name, text, &all));
    };
    for it in items.iter_mut().filter(|i| i.is_object()) {
        fix(it);
        it["missions"].as_array_mut().into_iter().flatten().filter(|m| m.is_object()).for_each(fix);
    }
}

/// 걸음마다 AI 를 따로 정했나.
pub(super) fn by_step(it: &Value) -> bool {
    it["missions"].as_array().into_iter().flatten().any(|m| truthy(&m["who"]))
}

/// 일마다 맡을 AI. picked 는 화면에서 골랐거나 글에서 낱말로 짐작해 둔 것이다.
/// 짐작은 나누는 AI 가 읽고 적은 것에 지고, 화면에서 고른 것은 늘 이긴다.
pub(super) fn owners(items: &[Value], picked: Option<&str>, guess: Option<&str>) -> Vec<Option<String>> {
    let read = items.iter().any(|i| truthy(&i["who"]) || by_step(i));
    if let Some(p) = picked.filter(|_| picked != guess || !read) {
        return vec![Some(p.into()); items.len()];
    }
    items.iter().map(|i| i["who"].as_str().filter(|_| !by_step(i)).map(String::from)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ais() -> Vec<E> {
        engines::all()
    }

    #[test]
    fn a_name_counts_only_when_the_line_hands_the_work_over() {
        for (text, want) in [
            ("제미나이로 조사해줘", Some("gemini")),
            ("클로드한테 맡겨줘", Some("claude")),
            ("오푸스로 해 줘", Some("claude:opus")),
            ("클로드 오푸스로 해 줘", Some("claude:opus")),
            ("챗지피티로 해 줘", Some("codex")),
            ("클로드로 하고 제미나이로도 해 줘", None),
            ("제미나이로 찾고 클로드로 만들어 줘", None),
            ("제미나이가 뭐야", None),
            ("클로드 요금 알아봐줘", None),
        ] {
            assert_eq!(asked(text, &ais()).as_deref(), want, "{text}");
        }
    }

    #[test]
    fn a_name_from_the_planner_is_trusted_only_when_the_person_wrote_it() {
        for (name, text, want) in [
            ("Claude", "Gemini로 보고 Claude에로 만들어 줘", Some("claude")),
            ("Gemini", "그냥 만들어 줘", None),
            ("", "클로드로 해 줘", None),
            ("Claude Opus", "오푸스로 만들어 줘", Some("claude:opus")),
            ("Claude Fable", "클로드로 만들어 줘", Some("claude")),
            ("claude:opus", "오푸스로 만들어 줘", Some("claude:opus")),
            ("없는 AI", "없는 AI 로 해 줘", None),
        ] {
            assert_eq!(trusted(name, text, &ais()).as_deref(), want, "{name} ← {text}");
        }
    }

    #[test]
    fn the_pick_on_screen_beats_the_planner_and_a_guess_does_not() {
        let mut items = vec![json!({"who": "Claude"}), json!({"who": ""})];
        mark(&mut items, "보고서는 클로드로 써 주고 요금표도 만들어 줘");
        let who = |picked, guess| owners(&items, picked, guess);
        assert_eq!(who(Some("claude"), Some("claude")), [Some("claude".to_string()), None]);
        assert_eq!(who(Some("codex"), Some("claude")), vec![Some("codex".to_string()); 2]);
        assert_eq!(owners(&[json!({}), json!({})], Some("gemini"), Some("gemini")), vec![Some("gemini".to_string()); 2]);
    }
}

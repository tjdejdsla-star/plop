//! 답을 기다리는 필수 질문이 있는 자리에서 한 말. 대화 AI 가 말 전체를 읽고 `[답]` 줄에 적은 판단만 답으로 받는다.
//! 판단이 없거나 알아볼 수 없으면 답하지 않은 것으로 두고 계속 기다린다.
use super::marks::{self, Cut};
use super::{Turn, ATT_MARK};
use crate::choice::{self, Reply};
use crate::prelude::*;
use crate::rules;

const AGAIN: &str = "(방금은 첫 줄에 `[답]` 판단을 적지 않았다. 사용자는 그 답을 보지 못했다. 판단 한 줄부터 다시 적는다.)";
const SEVERAL: &str = "(질문이 여럿이다. 질문마다 판단을 한 줄씩, 번호를 앞에 붙여 적는다. 예: `[답] 질문 1: 보기 2` 다음 줄에 `[답] 질문 2: 아직`. 한 말이 여러 질문의 답이면 모두 적고, 이번 말로 정하지 않은 질문은 `아직` 이다.)";
const WAITING: &str = "괜찮아요. 정해지면 알려 주세요. 그때까지 기다릴게요.";
const LATE: &str = "그사이 이 질문의 답을 이미 받았어요. 먼저 받은 답으로 이어서 할게요.";
/// 보기에 없는 답 앞에 붙이는 말
const OTHER: &str = "다른 답";

/// 말을 읽고 내린 판단.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Pick(usize),
    Words(String),
    NotYet,
}

/// 이 말과 함께 건넬 질문과 가리는 법. 그사이 모두 답을 받았으면 None.
pub(super) fn guide(s: &Store, t: &Turn) -> Option<String> {
    let several = t.asked.len() > 1;
    let one = |(i, id): (usize, &i64)| {
        let a = s.ask(*id).filter(|a| a.s("status") == "pending")?;
        let head = if several { format!("질문 {}. ", i + 1) } else { String::new() };
        Some(format!("{head}{}\n{}", st(&a.json("more")["say"]), choice::rows(&a).join("\n")))
    };
    let all: Vec<String> = t.asked.iter().enumerate().filter_map(one).collect();
    let more = [several.then_some(SEVERAL), t.judged.then_some(AGAIN)].into_iter().flatten().collect::<Vec<_>>().join("\n");
    (!all.is_empty()).then(|| choice::reading(&all.join("\n\n")) + &more)
}

/// 표시 줄에서 질문마다 판단을 뗀다 → ((질문, 판단)들, 남은 줄). 같은 질문에 여러 줄이면 마지막 것을 쓴다.
pub(super) fn take(s: &Store, t: &Turn, mut cuts: Vec<Cut>) -> (Vec<(i64, Heard)>, Vec<Cut>) {
    let mut heard: Vec<(i64, Heard)> = Vec::new();
    for line in cuts.iter().filter(|c| c.mark == marks::ANSWER).map(|c| c.body.as_str()) {
        let Some((id, line)) = whose(&t.asked, line) else { continue };
        let Some(h) = s.ask(id).and_then(|a| read(&a.json("more"), line)) else { continue };
        heard.retain(|(i, _)| *i != id);
        heard.push((id, h));
    }
    heard.sort_by_key(|(id, _)| *id);
    cuts.retain(|c| c.mark != marks::ANSWER);
    (heard, cuts)
}

/// "질문 2: 보기 1" → 둘째 질문과 그 판단. 번호가 없으면 질문이 하나일 때만 안다.
fn whose<'a>(asked: &[i64], line: &'a str) -> Option<(i64, &'a str)> {
    let line = line.trim().trim_matches(['`', '"', '*']).trim();
    let Some(rest) = line.strip_prefix("질문") else { return (asked.len() == 1).then(|| (asked[0], line)) };
    let (n, rest) = rest.split_once([':', '：'])?;
    Some((*asked.get(n.trim().parse::<usize>().ok()?.checked_sub(1)?)?, rest))
}

/// "보기 2", "다른 답: 학교 강당", "아직".
fn read(m: &Value, line: &str) -> Option<Heard> {
    let line = line.trim();
    if let Some(words) = line.strip_prefix(OTHER) {
        let words = words.trim_start_matches([':', '：', ' ']).trim();
        // 보기에 있는 이름을 다른 답으로 적었으면 그 보기를 고른 것이다
        return choice::visible(words).then(|| choice::exact(m, words).map_or_else(|| Heard::Words(words.into()), Heard::Pick));
    }
    if line.starts_with("아직") {
        return Some(Heard::NotYet);
    }
    choice::exact(m, line.strip_prefix("보기").unwrap_or(line)).map(Heard::Pick)
}

/// 판단대로 질문에 답을 붙인다 → (보일 글, 그 답으로 이어 가는 일).
pub(super) fn settle(app: &A, t: &Turn, heard: Vec<(i64, Heard)>, ans: String, others: &[Cut]) -> (String, Option<i64>) {
    let bare = ans.is_empty() && others.is_empty();
    // 따로 넘기는 부탁이 있으면 그 줄이 전한다. 여기에도 실으면 같은 일을 두 번 한다
    let typed = rules::strip_tag(t.text.split(ATT_MARK).next().unwrap_or("").trim_end()).0.trim();
    let mut said = if others.is_empty() { typed } else { "" };
    let decided: Vec<&(i64, Heard)> = heard.iter().filter(|(_, h)| *h != Heard::NotYet).collect();
    if decided.is_empty() {
        let mut told = Vec::new(); // 한 일에는 한 번만 적는다
        for (id, _) in &heard {
            let job = app.store.ask(*id).and_then(|a| a.oi("job_id"));
            if !told.contains(&job) {
                choice::keep(&app.store, *id, said);
                told.push(job);
            }
        }
        return (if bare && !heard.is_empty() { WAITING.into() } else { ans }, None);
    }
    let mut got: Vec<i64> = Vec::new();
    for (id, h) in decided {
        let reply = match h {
            Heard::Pick(i) => Reply::Pick(*i),
            Heard::Words(w) => Reply::Words(w),
            Heard::NotYet => continue,
        };
        let with = if matches!(h, Heard::Words(w) if w == typed) { "" } else { said };
        if choice::settle(app, *id, &reply, choice::TALK, with) {
            got.push(*id);
            said = ""; // 함께 한 말은 한 번만 전한다
        }
    }
    let Some(job) = got.first().and_then(|id| app.store.ask(*id)).and_then(|a| a.oi("job_id")) else { return (LATE.into(), None) };
    (if bare { received(&app.store, &got) } else { ans }, Some(job))
}

/// 답을 받았다는 말.
fn received(s: &Store, asks: &[i64]) -> String {
    let what = |id: &i64| {
        let m = s.ask(*id).map(|a| a.json("more")).unwrap_or_default();
        let word = m["picked"].as_u64().map_or(st(&m["words"]), |i| st(&m["options"][i as usize]["label"]));
        format!("‘{word}’")
    };
    format!("{} 답을 받았어요. 이어서 할게요.", asks.iter().map(what).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_is_read_only_in_its_own_shape() {
        let m = json!({"options":[{"label":"도서관"},{"label":"교실"}]});
        let of = |line: &str| read(&m, whose(&[7], line).unwrap().1);
        assert_eq!((of("보기 2"), of("2번 교실"), of("`보기 1`")), (Some(Heard::Pick(1)), Some(Heard::Pick(1)), Some(Heard::Pick(0))));
        assert_eq!(of("다른 답: 학교 강당"), Some(Heard::Words("학교 강당".into())));
        assert_eq!(of("다른 답: 교실"), Some(Heard::Pick(1)));
        assert_eq!((of("아직"), of("아직 (설문 중)")), (Some(Heard::NotYet), Some(Heard::NotYet)));
        // 없는 번호, 빈 답, 알아볼 수 없는 말로는 일을 이어 가지 않는다
        for line in ["보기 7", "보기", "다른 답:", "", "교실인 것 같음"] {
            assert_eq!(of(line), None, "{line}");
        }
    }

    #[test]
    fn with_several_questions_a_verdict_must_name_its_question() {
        let asked = [7, 9];
        assert_eq!(whose(&asked, "질문 2: 보기 1"), Some((9, " 보기 1")));
        assert_eq!(whose(&asked, "`질문 1: 다른 답: 학교 강당`"), Some((7, " 다른 답: 학교 강당")));
        for line in ["보기 1", "질문 3: 보기 1", "질문 0: 보기 1", "질문: 보기 1"] {
            assert_eq!(whose(&asked, line), None, "{line}");
        }
        assert_eq!(whose(&[7], "질문 1: 보기 2"), Some((7, " 보기 2")));
    }
}

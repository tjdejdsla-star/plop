//! 답을 기다리는 질문에 한 말과, 이어 맡긴 긴 말의 첫 대꾸. 가짜 AI 는 뜻을 읽지 못해 어림한다.
//! 헷갈리면 늘 `아직` 이다. 말의 뜻을 제대로 가리는지는 진짜 AI 로 켠 본체에서 본다.
use plop_core::prelude::*;

/// 정했다고 볼 말끝
const SURE: [&str; 6] = ["할게요", "정했어요", "해 주세요", "해 줘", "부탁해요", "부탁해"];
/// 하나라도 있으면 정했다고 보지 않는 말
const UNSURE: [&str; 9] = ["아직", "나중", "중입", "중이", "대로", "물어", "되면", "고민", "말고"];

/// 질문이 붙어 온 말이면 그 답.
pub fn of(prompt: &str, said: &str) -> Option<String> {
    let (_, asked) = prompt.rsplit_once("\n[질문]\n")?;
    let (asked, _) = asked.split_once("\n\n")?;
    let whose = if asked.starts_with("질문 1. ") { "질문 1: " } else { "" };
    let options = asked.lines().filter_map(|l| l.split_once(". ").filter(|(n, _)| n.parse::<usize>().is_ok()));
    let names: Vec<&str> = options.map(|(_, name)| name.split(" - ").next().unwrap_or(name).trim_end_matches(" (추천)")).collect();
    let sure = |part: &str| !part.ends_with('?') && SURE.iter().any(|w| part.contains(w)) && !UNSURE.iter().any(|w| part.contains(w));
    let mut hits = Vec::new();
    for part in said.split_inclusive(['.', '!', '?', '\n']).map(str::trim).filter(|part| sure(part)) {
        hits.extend((0..names.len()).filter(|i| part.contains(names[*i])));
    }
    Some(match hits[..] {
        [i] => format!("[답] {whose}보기 {}\n‘{}’로 알고 이어서 할게요.", i + 1, names[i]),
        _ => format!("[답] {whose}아직\n알겠어요. 정해지면 알려 주세요. 그때 이어서 할게요."),
    })
}

/// 받은 말을 통째로 짚는 대꾸.
pub fn greet(prompt: &str) -> Value {
    let said = prompt.rsplit_once("<<<\n").and_then(|(_, rest)| rest.split_once("\n>>>")).map_or("", |(said, _)| said);
    json!({"asks": [said], "say": format!("‘{said}’ 이 내용을 빠짐없이 반영할게요.")})
}

#[test]
fn only_a_plain_choice_is_taken_as_an_answer() {
    let prompt = "(멈춰 있다.\n\n[질문]\n모임 장소는 어디인가요?\n1. 도서관 (추천)\n2. 교실 - 가까워요\n\n답의 첫 줄에 판단을 적는다.)\n\n[받은 말]\n";
    let pick = |said: &str| of(prompt, said).unwrap().lines().next().unwrap().to_owned();
    assert_eq!(pick("2번 교실로 할게요. 모임 시간은 나중에 정하죠"), "[답] 보기 2");
    for said in ["장소는 설문 조사 중입니다", "도서관이 되면 도서관으로 할게요", "도서관 말고 교실로 할게요", "교실로 할까요?"]
    {
        assert_eq!(pick(said), "[답] 아직", "{said}");
    }
    assert!(of("[받은 말]\n안녕", "안녕").is_none());
}

//! 그 밖의 JSON 물음: 메모를 읽은 생각, 찾아 올 것, 보고 다듬기처럼 정해진 모양으로 답해야 하는 것.
use super::sort::title;
use super::Tool;
use plop_core::prelude::*;

/// system 은 지시문. 메모와 찾아 올 것은 읽을 글이 거기에 들어 있다.
pub fn answer(t: &Tool, system: &str, prompt: &str, schema: Option<&Value>) -> Value {
    if prompt.contains("이 메모를 읽고 따져 본 생각") {
        return memo(t, system);
    }
    if prompt.starts_with("[제안 찾기]") {
        return found(t);
    }
    if let Some((report, _)) = prompt.split_once("<<<REPORT").and_then(|(_, r)| r.split_once("REPORT>>>")) {
        return tidied(t, report);
    }
    schema.map_or_else(|| json!({}), empty)
}

/// 다듬어 달라는 보고. 쓴 대로 돌려주고, 바뀐 것이 비었으면 한 줄을 채운다.
fn tidied(t: &Tool, report: &str) -> Value {
    let (body, said) = report.split_once("\n\n[").map_or((report, ""), |(b, s)| (b, s.split_once("]\n").map_or("", |(_, s)| s)));
    let mut r = parse(body);
    if r["changes"].as_array().is_none_or(Vec::is_empty) {
        r["changes"] = json!([{"before": t.t("없었어요", "Nothing yet"), "after": t.t("새로 생겼어요", "Now it is there")}]);
    }
    r["said"] = json!(said.trim());
    r
}

/// 모양만 맞춘 빈 답. 부른 쪽은 "없음"으로 읽는다.
fn empty(schema: &Value) -> Value {
    let kind = match &schema["type"] {
        Value::Array(any) => st(&any[0]),
        one => st(one),
    };
    match kind {
        "object" => {
            let need: Vec<&str> = schema["required"].as_array().into_iter().flatten().map(st).collect();
            let all = schema["properties"].as_object().into_iter().flatten();
            Value::Object(all.filter(|(k, _)| need.contains(&k.as_str())).map(|(k, v)| (k.clone(), empty(v))).collect())
        }
        "array" => json!([]),
        "integer" | "number" => json!(0),
        "boolean" => json!(false),
        "string" => schema["enum"][0].as_str().map_or(json!(""), |s| json!(s)),
        _ => Value::Null,
    }
}

/// 인터넷에서 찾아 온 것처럼 지어낸 자료. 주소는 보기용(example)이다.
fn found(t: &Tool) -> Value {
    let one = |title: (&str, &str), why: (&str, &str), url: &str, kind: &str, topic: (&str, &str), apply: (&str, &str)| json!({"title": t.t(title.0, title.1), "why": t.t(why.0, why.1), "url": url, "kind": kind, "topic": t.t(topic.0, topic.1), "apply": t.t(apply.0, apply.1), "source": ""});
    json!({"items": [
        one(("작은 가게의 예약 주문 화면 열 가지", "Ten pre-order pages from small shops"), ("고를 것이 적을수록 끝까지 주문해요", "Fewer choices, more finished orders"), "https://shops.example.com/ten-order-pages", "글", ("빵집", "Bakery"), ("첫 화면의 단추를 하나로 줄여 보기", "Cut the first screen down to one button")),
        one(("모임 소식지, 한 장이면 충분해요", "One page is enough for a club newsletter"), ("읽는 시간이 3분을 넘지 않게 짜는 법", "How to keep it under three minutes"), "https://letters.example.org/one-page", "자료", ("독서 모임", "Reading club"), ("다음 호를 한 장으로 줄여 보기", "Try a one-page next issue")),
        one(("느린 기차로 도는 가을 여행", "Autumn by slow train"), ("넷이서 다니기 좋은 길이에요", "A good route for four"), "https://travel.example.net/slow-train", "영상", ("여행", "Trip"), ("둘째 날 길에 넣어 보기", "Fit it into day two")),
    ]})
}

/// 새로 적은 메모를 읽고 낸 생각과 제안.
fn memo(t: &Tool, system: &str) -> Value {
    let text = system.split_once("[담긴 것]\n").map_or("", |(_, rest)| rest);
    let line = one_line(text.lines().map(|l| l.trim_start_matches(|c: char| !c.is_alphanumeric())).find(|l| l.chars().count() > 1).unwrap_or(""));
    let name = if line.is_empty() { t.t("새 메모", "New note") } else { title(&line) };
    json!({
        "title": name,
        "gist": t.t("나중에 다시 볼 만한 생각이에요. 지금 하는 일과 이어 두면 잊지 않아요.", "A thought worth coming back to. Tied to what you are doing now, it will not get lost."),
        "line": t.t("지금 하는 일과 이어 두면 좋아요", "Best tied to something you are already doing"),
        "where": "", "cost": t.t("10분", "10 minutes"), "block": "", "step": t.t("한 가지만 먼저 해 보기", "Try one small thing first"), "act": "keep",
        "topic": "", "ask": "", "why": t.t("급하지 않지만 버리기에는 아까워요", "Not urgent, but too good to drop"), "project": "", "small": true, "safe": true,
        "needs": [], "fit": 62, "same": [],
        "proposals": [{"program": "", "idea": t.t("한 가지만 골라 이번 주에 해 보기", "Pick one part and try it this week"), "why": t.t("작게 해 보면 맞는지 금방 알아요", "A small try tells you quickly whether it fits")}],
        "reply": t.t("적어 두었어요. 다시 볼 때 이어서 이야기해요.", "Noted. We can pick this up when you come back to it."),
    })
}

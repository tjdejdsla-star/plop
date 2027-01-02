//! 일이 끝난 시각, 검토 판정, 원본 반영은 서로 다르다. 검토 결과는 다음 판을
//! 검토하기 전까지 보존한다. 확인하지 못한 것은 고칠 점으로 넘기지 않는다.
use super::{key, Found, Verdict};
use crate::prelude::*;
use crate::store::scrub;

pub(crate) fn record(s: &Store, id: i64, v: &Verdict, who: &str, human: &[String]) -> bool {
    let mut checks: Vec<_> = v
        .checks
        .iter()
        .map(|c| {
            let state = match c.found {
                Found::Pass => "pass",
                Found::Bad => "fail",
                Found::Unsure => "unknown",
            };
            json!({"state":state, "what":scrub(&c.what,240), "how":scrub(&c.how,360)})
        })
        .collect();
    checks.extend(human.iter().map(|what| json!({"state":"human","what":scrub(what,240),"how":"직접 확인한 뒤 알려 주세요."})));
    let state = match v.ok {
        Some(false) => "fail",
        _ if !human.is_empty() => "human",
        Some(true) if !checks.is_empty() => "pass",
        _ => "unknown",
    };
    save(s, id, state, who, checks)
}

pub(crate) fn interrupted(s: &Store, j: &Row, who: &str) {
    let checks = super::wanted(s, j).into_iter().map(|w| json!({"state":"interrupted","what":scrub(&w,240),"how":"검토를 마치지 못했어요."})).collect();
    save(s, j.i("id"), "interrupted", who, checks);
}

fn save(s: &Store, id: i64, state: &str, who: &str, checks: Vec<Value>) -> bool {
    let _one = s.lock();
    let mut data = s.get(&key(id));
    if !data.is_object() {
        data = json!({});
    }
    data["decision"] = json!({"state":state,"by":who,"at":now(),"checks":checks});
    s.x("INSERT OR REPLACE INTO kv(k,v) VALUES(?,?)", (key(id), data.to_string())) == 1
}

/// 이전 판의 실패 표시도 읽는다. 성공, 미확인, 중단을 같은 값으로 지우지 않는다.
pub(crate) fn decision(data: &Value) -> Value {
    if data["bad"] == true && data["decision"]["state"] != "fail" {
        json!({"state":"fail","checks":[]})
    } else {
        data["decision"].clone()
    }
}

pub(crate) fn label(state: &str) -> Option<&'static str> {
    Some(match state {
        "fail" => "실행 검토를 통과하지 못한 항목이 있어요",
        "unknown" => "확인하지 못한 기준이 남았어요",
        "interrupted" => "검토가 중단됐어요",
        "human" => "직접 확인할 기준이 남았어요",
        _ => return None,
    })
}

pub(crate) fn blocker(s: &Store, id: i64) -> Option<(&'static str, String)> {
    let states = std::iter::once(id).chain(s.children(id).into_iter().map(|j| j.i("id")));
    states
        .filter_map(|n| {
            let d = decision(&s.get(&key(n)));
            let state = st(&d["state"]);
            let line = label(state)?;
            Some((if state == "fail" { "review" } else { "unchecked" }, line.to_string()))
        })
        .min_by_key(|(code, _)| *code != "review")
}

/// 결과 아래의 한 줄. 검토가 안 끝난 일을 완료 문구만으로 덮지 않는다.
pub(crate) fn line(d: &Value) -> Option<Value> {
    let state = st(&d["state"]);
    let text = if state == "pass" { "검토 통과" } else { label(state)? };
    let note = d["checks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["state"] != "pass")
        .take(3)
        .map(|c| head(&one_line(&format!("{} · {}", st(&c["what"]), st(&c["how"]))), 200))
        .collect::<Vec<_>>()
        .join("\n");
    Some(json!({"id":"verification","text":text,"note":note,"state":"doc","acts":[]}))
}

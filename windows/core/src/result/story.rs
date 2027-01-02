//! 지나온 과정을 사람의 말로(server/cardrole.py 의 story): 끝난 일이 무엇을 하기로 했고 단계마다 무엇을 했는지 가벼운 AI 가 한 번 적는다.
//! 적지 못한 단계는 규칙으로 고른 말(threads/process.rs)이 그대로 보인다.
use super::rewrite::LIMIT;
use crate::app::A;
use crate::engines;
use crate::store::{Row, Store};
use crate::threads::process::{clean, fit, goal, head_of, noise, HEAD_MAX};
use crate::threads::text::rx;
use crate::util::*;
use serde_json::{json, Value};

const BODY: usize = 7000;
const SAID: usize = 6;
const TOOLS: usize = 8;

rx!(CODE, r"~/|/Users/|[A-Z]:\\|\.(py|js|md|json|sh|swift|rs|html|txt)\b|`|https?://|\$\(|\{|\}");
rx!(WHOLE, r"[요다죠까음함됨임][.!?]?$|[.!?]$");

pub fn key(job: i64) -> String {
    format!("phasestory:{job}")
}

/// 적어 둔 설명 (기획, 단계마다). 그 뒤에 더 한 일이면 맞지 않는 글이라 쓰지 않는다.
pub fn of(s: &Store, j: &Row, steps: usize) -> Option<(String, Vec<String>)> {
    let kept = s.get(&key(j.i("id")));
    let lines: Vec<String> = kept["steps"].as_array()?.iter().map(|t| st(t).to_string()).collect();
    (lines.len() == steps && int(&kept["until"]) == j.f("finished") as i64).then(|| (st(&kept["plan"]).to_string(), lines))
}

pub fn write(app: &A, id: i64) {
    ask(&app.store, id, |prompt, shape| engines::once_for(app, id, prompt, shape, LIMIT).ok()?.data);
}

fn ask(s: &Store, id: i64, ai: impl Fn(&str, Value) -> Option<Value>) {
    let Some(j) = s.job(id).filter(|j| j.s("status") == "done") else { return };
    let plan = s.job_public(&j)["plan"].as_array().cloned().unwrap_or_default();
    if plan.is_empty() || of(s, &j, plan.len()).is_some() {
        return;
    }
    let text = json!({"type": "string"});
    let shape = json!({
        "type": "object", "additionalProperties": false, "required": ["plan", "steps"],
        "properties": {"plan": text, "steps": {"type": "array", "items": text}},
    });
    let prompt = include_str!("story.txt").replace("{count}", &plan.len().to_string()).replace("{body}", &body(s, &j, &plan));
    let got = ai(&prompt, shape).unwrap_or_default();
    let steps: Vec<String> = got["steps"].as_array().into_iter().flatten().map(|t| tidy(st(t))).collect();
    if steps.len() == plan.len() {
        s.set(&key(id), json!({"plan": tidy(st(&got["plan"])), "steps": steps, "until": j.f("finished") as i64}));
        s.changed();
    }
}

/// 끝맺은 문장만 받는다. 길이나 명령이 섞인 글은 버린다.
fn tidy(t: &str) -> String {
    let said = crate::voice::polish(&clean(t), true);
    if said.is_empty() || CODE.is_match(t) || !WHOLE.is_match(&said) || said.contains('…') {
        return String::new();
    }
    fit(&said, HEAD_MAX)
}

fn body(s: &Store, j: &Row, plan: &[Value]) -> String {
    let (details, _) = s.job_step_details(j, plan);
    let tools = s.tool_calls(j.i("id"), 400);
    let mut out = vec![format!("요청: {}", head(&one_line(j.os("raw").unwrap_or(j.s("title"))), 500))];
    out.extend(goal(j).map(|g| format!("이해한 목표: {}", head(&g, 300))));
    out.push(format!("결과(되풀이 금지): {}", head(&head_of(&j.json("report"), j.s("summary")), 200)));
    for (i, p) in plan.iter().enumerate() {
        out.push(format!("[단계 {}] {}", i + 1, one_line(st(&p["t"]))));
        let notes = details.iter().find(|d| d["index"] == i).and_then(|d| d["notes"].as_array()).into_iter().flatten();
        let said = notes.map(|n| one_line(st(&n["t"]))).filter(|t| !t.is_empty() && !noise(t));
        out.extend(said.take(SAID).map(|t| format!("  말: {}", head(&t, 160))));
        let used: Vec<String> = tools.iter().filter(|t| t["step_idx"] == i).map(tool).collect();
        let (first, last) = if used.len() > TOOLS { (TOOLS / 2, used.len() - TOOLS / 2) } else { (used.len(), used.len()) };
        out.extend(used[..first].iter().cloned());
        if last > first {
            out.push(format!("  (도구 {}번 더)", last - first));
        }
        out.extend(used[last..].iter().cloned());
    }
    head(&out.join("\n"), BODY)
}

fn tool(t: &Value) -> String {
    let result = st(&t["result"]).trim().lines().next().unwrap_or("");
    let result = if result.is_empty() { String::new() } else { format!(" → {}", head(&one_line(result), 80)) };
    format!("  도구 {}: {}{result}", st(&t["tool"]), head(&one_line(st(&t["input"])), 100))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::threads::process::process;

    #[test]
    fn only_whole_plain_sentences_are_kept() {
        assert_eq!(tidy("**자료**를 모아 견줘 봤어요."), "자료를 모아 비교해 봤어요.");
        for no in ["app.py 를 고쳤어요.", "자료를 모으고", "`ls` 를 돌렸어요.", "자료를 모아…"] {
            assert_eq!(tidy(no), "", "{no}");
        }
    }

    #[test]
    fn the_way_it_went_is_told_once_in_plain_words() {
        let s = memory_store();
        s.x(
            "INSERT INTO jobs(id,title,raw,status,summary,plan,finished) VALUES(7,'가게 이름','가게 이름 지어 줘','done','셋을 골랐어요',?,90)",
            [json!([{"t": "이름 모으기", "s": "d"}, {"t": "줄이기", "s": "d"}]).to_string()],
        );
        ask(&s, 7, |prompt, _| {
            assert!(prompt.contains("요청: 가게 이름 지어 줘") && prompt.contains("[단계 2] 줄이기") && !prompt.contains("{body}"), "{prompt}");
            Some(json!({"plan": "모아서 줄이기로 했어요.", "steps": ["동네 이름을 비교해 봤어요.", "`rg` 로"]}))
        });
        let phases = |j: &Row| process(&s, j, &Value::Null, 0.0, 90.0)["phases"].clone();
        let mut j = s.job(7).unwrap();
        let v = phases(&j);
        assert_eq!((&v[0]["desc"], &v[1]["desc"], &v[2]["desc"]), (&json!("모아서 줄이기로 했어요."), &json!("동네 이름을 비교해 봤어요."), &Value::Null));
        ask(&s, 7, |_, _| panic!("한 번만 묻는다"));
        j.set("finished", 150.0);
        assert_ne!(phases(&j)[0]["desc"], v[0]["desc"], "그 뒤에 더 한 일에는 맞지 않는 글이다");
    }
}

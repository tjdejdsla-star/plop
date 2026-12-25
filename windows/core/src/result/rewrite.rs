//! 가벼운 AI 의 손: 규칙만으로 다듬어지지 않는 보고를 한 번 고쳐 쓰고(끝나기 앞), 비어 있는 '다음'을 채운다(끝난 뒤)
//! (server/outgate.py 의 REWRITE, server/worker.py 의 _report, server/nextact.py 의 Filler).
//! AI 가 답하지 않으면 규칙으로 다듬은 것을 그대로 쓴다. 이 때문에 일이 멈추지는 않는다.
use super::gate::{self, Report, HEAD_MAX, LINES, MISSED_MAX, NAME_MAX, POINTS, POINT_MAX, SAID_MAX, SIDE_MAX};
use super::lines::{change, last_words, Change};
use super::words::{hard, Level};
use super::{next, report_of, story, summary_of};
use crate::app::{App, A};
use crate::conf;
use crate::engines;
use crate::store::{Finish, Row};
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::time::Duration;

/// 끝남 알림이 이만큼 늦어질 수 있다
pub const LIMIT: Duration = Duration::from_secs(60);
/// 다음 걸음을 물을 때 채운 판. 묻는 글이 달라지면 올려 옛 것을 다시 채운다
const NEXT_VERSION: i64 = 2;

/// 이 일의 보고를 AI 에게 보여도 되나. 나눠 한 일의 미션은 다음 미션이 읽는 글이라 규칙으로만 다듬고,
/// 이 PC 밖으로 내보내지 않기로 한 분류의 일은 보고도 내보내지 않는다.
fn allowed(j: &Row) -> bool {
    let c = conf::get();
    let g = &c["report_gate"];
    let inside_only = c["local_only_cats"].as_array().is_some_and(|a| a.iter().any(|x| x == j.s("cat")));
    !j.b("parent") && !["quick", "review"].contains(&j.s("kind")) && !inside_only && g["off"] != true && g["rewrite"] != false
}

/// 일이 끝나기 앞: 걸린 것이 있으면 한 번 고쳐 쓴다.
pub fn finishing(app: &A, j: &Row, f: &mut Finish) {
    let Some(text) = f.text.clone().filter(|_| allowed(j) && truthy(j.v("report"))) else { return };
    let ask = |prompt: &str, shape: Value| engines::once_for(app, j.i("id"), prompt, shape, LIMIT).ok().and_then(|o| o.data);
    let level = Level::now();
    let Some(r) = improve(j.s("title"), &text, level, ask) else { return };
    let kinds: Vec<&str> = r.fixed().iter().filter_map(|k| WORDS.iter().find(|w| w.0 == *k)).map(|w| w.1).collect();
    app.store.note_quiet(j.i("id"), &format!("보고를 다듬었어요 ({})", kinds.join(", ")));
    app.store.update_job_quiet(j.i("id"), json!({"report": report_of(&r, &text, level)}));
    f.summary = Some(head(&r.head, 300));
}

const WORDS: [(&str, &str); 6] =
    [("lang", "한국어로"), ("long", "짧게"), ("nochange", "바뀐 것 정리"), ("plain", "쉬운 말로"), ("inner", "문서 안 번호를 풀어"), ("thin", "핵심을 채워")];

/// 걸린 것이 없거나 AI 가 답하지 않으면 None.
fn improve(title: &str, text: &str, level: Level, ask: impl Fn(&str, Value) -> Option<Value>) -> Option<Report> {
    let mut r = gate::read(text, &summary_of(text), level);
    if r.broken || r.found.is_empty() {
        return None;
    }
    let with_said = r.found.contains(&("lang", "said"));
    let got = ask(&prompt(&r, title, text, level), shape(with_said))?;
    r.accept(&got, with_said);
    r.rewritten = true;
    Some(gate::finish(r, text, level))
}

fn shape(with_said: bool) -> Value {
    let text = json!({"type": "string"});
    let mut s = json!({
        "type": "object", "additionalProperties": false, "required": ["head", "points", "changes", "evidence", "missed"],
        "properties": {
            "head": text, "missed": text, "evidence": {"type": "array", "items": text},
            "points": {"type": "array", "items": {
                "type": "object", "additionalProperties": false, "required": ["name", "text"], "properties": {"name": text, "text": text},
            }},
            "changes": {"type": "array", "items": {
                "type": "object", "additionalProperties": false, "required": ["before", "after"], "properties": {"before": text, "after": text},
            }},
        },
    });
    if with_said {
        s["properties"]["said"] = text;
        s["required"].as_array_mut().into_iter().for_each(|r| r.push(json!("said")));
    }
    s
}

fn prompt(r: &Report, title: &str, text: &str, level: Level) -> String {
    let changes: Vec<Value> = r.changes.iter().map(|c| json!({"before": c.before, "after": c.after})).collect();
    let points: Vec<Value> = r.points.iter().map(|[name, text]| json!({"name": name, "text": text})).collect();
    let report = json!({"head": r.head, "points": points, "changes": changes, "evidence": r.evidence, "missed": r.missed});
    let mut body = serde_json::to_string_pretty(&report).unwrap_or_default();
    let with_said = r.found.contains(&("lang", "said"));
    // 빈 칸은 AI 가 마지막에 한 말에서 찾아 채운다
    let more = match (with_said, r.changes.is_empty() || r.points.is_empty()) {
        (true, _) => head(&r.said, 4000),
        (_, true) => tail(&last_words(text), 3000),
        _ => String::new(),
    };
    if !more.is_empty() {
        body += &format!("\n\n[{}]\n{more}", if with_said { "AI 가 마지막에 한 말" } else { "결과 글의 끝부분" });
    }
    let names = if level == Level::Easy {
        pc!("고유한 이름(Claude, Gemini, Windows 등)")
    } else {
        pc!("코드, 명령, 파일 이름, 고유한 이름(Claude, Gemini, Windows 등)")
    };
    let said_rule = if with_said {
        format!("- said: [AI 가 마지막에 한 말] 을 한국어로 옮겨 다듬은 글({SAID_MAX}자 안, 줄바꿈 유지). 문단 짜임은 그대로 둔다.")
    } else {
        String::new()
    };
    let fills = [
        ("{names}", names.to_string()),
        ("{head}", HEAD_MAX.to_string()),
        ("{side}", SIDE_MAX.to_string()),
        ("{lines}", LINES.to_string()),
        ("{points}", POINTS.to_string()),
        ("{name}", NAME_MAX.to_string()),
        ("{point}", POINT_MAX.to_string()),
        ("{missed}", MISSED_MAX.to_string()),
        ("{said_rule}", said_rule),
        ("{level_rule}", format!("{}{} (said 는 이 규칙과 상관없이 한국어로만 옮긴다)", level.rule(), hard_words(r, &more, level))),
        ("{said_key}", if with_said { r#", "said": """#.into() } else { String::new() }),
        ("{title}", title.to_string()),
        ("{body}", body),
    ];
    fills.iter().fold(include_str!("rewrite.txt").to_string(), |t, (k, v)| t.replace(k, v))
}

/// 풀어 써야 할 낱말을 짚어 준다. 아주 많으면 통째로 영어인 글이라 짚는 것이 뜻이 없다.
fn hard_words(r: &Report, more: &str, level: Level) -> String {
    if level != Level::Easy {
        return String::new();
    }
    let changes = r.changes.iter().map(|c| format!("{} {}", c.before, c.after));
    let all: Vec<String> = [r.head.clone(), r.told(), r.missed.clone(), more.to_string()].into_iter().chain(r.evidence.clone()).chain(changes).collect();
    match hard(&all.join(" ")) {
        w if w.is_empty() || w.len() > 12 => String::new(),
        w => format!(" 아래 보고에서 그대로 옮기지 말고 뜻으로 풀거나 뺄 말: {}.", w.join(", ")),
    }
}

fn tail(s: &str, n: usize) -> String {
    s.chars().skip(s.chars().count().saturating_sub(n)).collect()
}

impl Report {
    /// 고쳐 쓴 답을 받아들인다. 모양이 틀린 칸은 앞의 것을 그대로 둔다.
    fn accept(&mut self, got: &Value, with_said: bool) {
        let word = |k: &str| got[k].as_str().map(|s| s.trim().to_string());
        if let Some(h) = word("head").filter(|h| !h.is_empty()) {
            self.head = h;
        }
        if let Some(list) = got["changes"].as_array() {
            let read = |c: &Value| match c {
                Value::String(s) => change(s),
                c => Some(Change { before: st(&c["before"]).trim().into(), after: st(&c["after"]).trim().into() }),
            };
            self.changes = list.iter().filter_map(read).filter(|c| !c.after.is_empty()).take(LINES).collect();
            self.silent = false;
        }
        if let Some(list) = got["points"].as_array() {
            let read = |p: &Value| [st(&p["name"]).trim().to_string(), st(&p["text"]).trim().to_string()];
            self.points = list.iter().map(read).filter(|p| !p[1].is_empty()).take(POINTS).collect();
        }
        if let Some(list) = got["evidence"].as_array() {
            self.evidence = list.iter().map(|e| st(e).trim().to_string()).filter(|e| !e.is_empty()).take(LINES).collect();
        }
        if let Some(m) = word("missed") {
            self.missed = m;
        }
        if let Some(s) = word("said").filter(|s| with_said && !s.is_empty()) {
            self.said = s;
        }
    }
}

// ---------------------------------------------------------------- 다음 걸음
/// 한 번에 하나씩만 묻는다.
#[derive(Default)]
struct Turn(Mutex<()>);

/// 일이 끝난 뒤 뒤에서: 일한 AI 가 '다음:' 줄을 안 썼으면 묻고, 지나온 과정을 사람의 말로 적는다.
pub fn finished(app: &A, j: &Row, _: &Finish) {
    let next = &conf::get()["next_actions"];
    if !allowed(j) || !truthy(&j.json("report")["head"]) {
        return;
    }
    let ask_next = next["off"] != true && next["fill_off"] != true;
    let (app, id) = (app.clone(), j.i("id"));
    App::thread("다음 걸음", move || {
        let turn = app.of::<Turn>();
        let _one = turn.0.lock();
        if ask_next {
            fill_next(&app, id);
        }
        story::write(&app, id);
    });
}

fn needs_next(rep: &Value) -> bool {
    let old = ["model", "none"].contains(&st(&rep["next_by"])) && int(&rep["next_v"]).max(1) < NEXT_VERSION;
    truthy(&rep["head"]) && rep["broken"] != true && (rep["next"].is_null() || old)
}

fn fill_next(app: &A, id: i64) {
    let read = || app.store.job(id).filter(|j| j.s("status") == "done").map(|j| (j.s("title").to_string(), j.json("report")));
    let Some((title, rep)) = read().filter(|(_, r)| needs_next(r)) else { return };
    let item = json!({"type": "object", "additionalProperties": false, "required": ["label", "text"], "properties": {"label": {"type": "string"}, "text": {"type": "string"}}});
    let shape = json!({"type": "object", "additionalProperties": false, "required": ["next"], "properties": {"next": {"type": "array", "items": item}}});
    let got = engines::once_for(app, id, &next::ask_text(&title, &rep), shape, LIMIT).ok().and_then(|o| o.data);
    let steps = got.as_ref().and_then(|d| d["next"].as_array()).map(|a| next::clean(a.clone()));
    // 묻는 사이에 다시 맡겨 보고가 새로 쓰였으면 그것은 그대로 둔다
    if read().is_none_or(|(_, now)| now != rep) {
        return;
    }
    let mut new = rep;
    new["next_by"] = json!(if steps.is_some() { "model" } else { "none" });
    new["next"] = json!(steps.unwrap_or_default());
    new["next_v"] = json!(NEXT_VERSION);
    app.store.update_job_quiet(id, json!({"report": new}));
    app.store.changed();
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;

    const ENGLISH: &str = "All tests pass now and the build is green.\n요약: Fixed the login button so that it responds on the first click.\n바뀐 것: 없음";

    #[test]
    fn an_english_report_is_rewritten_once() {
        let _work = room();
        let asked = std::cell::RefCell::new(String::new());
        let r = improve("로그인 단추", ENGLISH, Level::Easy, |p, shape| {
            *asked.borrow_mut() = p.into();
            assert!(shape["properties"]["said"].is_object());
            Some(json!({"head": "로그인 단추가 한 번에 눌리게 고쳤어요.", "changes": [{"before": "두 번 눌러야 했음", "after": "한 번에 눌려요"}, {"before": "", "after": ""}], "evidence": ["시험을 돌려 봤어요"], "missed": "", "said": "이제 시험이 모두 통과해요."}))
        })
        .unwrap();
        let p = asked.into_inner();
        assert!(p.contains("[맡긴 일] 로그인 단추") && p.contains("AI 가 마지막에 한 말") && !p.contains("{body}"), "{p}");
        assert_eq!((r.head.as_str(), r.changes.len(), r.said.as_str()), ("로그인 단추가 한 번에 눌리게 고쳤어요.", 1, "이제 시험이 모두 통과해요."));
        let v = r.value(Level::Easy);
        assert_eq!((&v["gate"]["by"], &v["gate"]["ok"], &v["gate"]["fixed"][0]), (&json!("model"), &json!(true), &json!("lang")));
    }

    #[test]
    fn a_good_report_is_left_alone() {
        let _work = room();
        let good = "다 썼어요.\n요약: 안내문을 다 썼어요.\n바뀐 것: 없음 → 안내문 한 장\n다음: 없음";
        assert!(improve("안내문", good, Level::Easy, |_, _| panic!("묻지 않아야 해요")).is_none());
        assert!(improve("안내문", "Quota reached. Try again later.", Level::Easy, |_, _| panic!("묻지 않아야 해요")).is_none());
        // 답을 받지 못하면 규칙으로 다듬은 것이 남는다
        assert!(improve("로그인 단추", ENGLISH, Level::Easy, |_, _| None).is_none());
    }

    #[test]
    fn what_was_found_reaches_the_card() {
        let _work = room();
        let easy = "살펴봤어요.\n요약: 카드 12건 가운데 10건이 어려웠어요.\n핵심: 왜 | 검토한 AI 의 말이 그대로 보여서예요.\n핵심: 괜찮은 곳 | 첫 화면은 읽기 쉬웠어요.\n바뀐 것: 없음\n다음: 짧게 줄이기 | 줄여 줘\n다음: 마저 고치기 | 마저 고쳐 줘";
        let v = gate::finish(gate::read(easy, &summary_of(easy), Level::Easy), easy, Level::Easy).value(Level::Easy);
        assert_eq!((&v["points"][1]["name"], v["gate"]["issues"].as_array().unwrap().len()), (&json!("괜찮은 곳"), 0), "{v}");
        assert_eq!(v["next"][0]["label"], "마저 고치기");
        let thin =
            format!("{}\n요약: 점검한 것을 정리했어요.\n바뀐 것: 없음\n못 한 것: 점검표 4절 884번이 남았어요.", "여러 곳을 하나씩 살펴보았어요. ".repeat(20));
        let r = improve("점검", &thin, Level::Easy, |p, shape| {
            assert!(shape["properties"]["points"].is_object() && p.contains("하나씩 살펴보았어요"), "{p}");
            Some(json!({"head": "세 곳이 어려웠어요.", "points": [{"name": "어디에", "text": "설정 화면이에요."}, {"name": "", "text": ""}], "changes": [], "evidence": [], "missed": "한 곳은 열리지 않았어요."}))
        })
        .unwrap();
        assert_eq!(r.found, [("inner", "missed"), ("thin", "points")]);
        assert_eq!((r.points.len(), r.told().as_str(), r.value(Level::Easy)["gate"]["ok"].as_bool()), (1, "어디에 설정 화면이에요.", Some(true)));
    }

    #[test]
    fn next_steps_are_asked_only_when_the_line_is_missing() {
        assert!(needs_next(&json!({"head": "했어요."})));
        assert!(!needs_next(&json!({"head": "했어요.", "next": []})));
        assert!(!needs_next(&json!({"head": "한도에 닿았어요.", "broken": true})));
        assert!(needs_next(&json!({"head": "했어요.", "next": [], "next_by": "none", "next_v": 1})));
    }
}

//! 결과에 이어 누를 단추 고르기(server/nextact.py).
//! 결과의 모양(열 파일, 링크, 기획, 실패)에서 바로 아는 것과, 일한 AI 가 적은 '다음:' 줄을 합쳐 점수로 고른다.
//!   [{"id", "label", "do", "primary"?, "place": "dock"|"row", …}]  앞에서부터 중요한 차례. 화면은 모르는 do 를 건너뛴다.
use super::gate;
use super::plain::{has, rx, sub};
use crate::util::*;
use serde_json::{json, Value};

const DOCK: usize = 2;
const NEXT_MAX: usize = 2;
const LABEL_MAX: usize = 14;
const TEXT_MAX: usize = 300;
const BUILD: &str = "위에서 정리한 기획·설계 그대로 이제 실제로 만들어 줘. 다 만들면 무엇을 만들었는지 알려 줘.";
/// 아래 자리에 두지 않고 늘 한 줄 단추로 두는 것
const ROW_ONLY: [&str; 3] = ["share", "talk", "redo"];

rx!(PLAN, r"(설계|기획|계획|구상|방안|전략|로드맵|청사진|개편안|개선안|제안)(안|서)?\s*(짜기|세우기|잡기|하기|정리|작성|만들기)?$");
rx!(BUILT, r"(넣었|넣고|적용했|적용됐|고쳤|올렸|반영했|붙였|바꿨|바꾸었|구현했|설치했|들어갔|되게 했|있게 했)");
rx!(PLAN_WORD, r"(기획|설계|계획|구상|방안|초안|시안|청사진|로드맵)");
rx!(NO_LABEL, r"^(없음|없어요|해당 없음|-)$");
rx!(LINK_IN_TEXT, r#"https?://[^\s<>()\[\]"'`]+"#);
rx!(LOCAL_LINK, r"(?i)^https?://(localhost|127\.|0\.0\.0\.0|\[?::1)");

/// '다음: 단추 | 말' 을 쓸 수 있는 모양으로. 글과 {label, text} 를 모두 받는다.
pub fn clean(items: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for it in items {
        let (label, text) = match &it {
            Value::String(s) => s.split_once('|').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((s.clone(), String::new())),
            Value::Object(o) => (st(o.get("label").unwrap_or(&Value::Null)).into(), st(o.get("text").unwrap_or(&Value::Null)).into()),
            _ => continue,
        };
        let quotes = [' ', '"', '\'', '*', '`'];
        let label = cut(&one_line(label.trim_matches(quotes).trim_matches([' ', '-', '·', '"', '\''])), LABEL_MAX);
        let text = match text.trim_matches(quotes) {
            "" => label.clone(),
            t => cut(&one_line(t), TEXT_MAX),
        };
        if label.is_empty() || has(&NO_LABEL, &label) || out.iter().any(|x| x["label"] == label) {
            continue;
        }
        out.push(json!({"label": label, "text": text}));
        if out.len() >= NEXT_MAX {
            break;
        }
    }
    out
}

/// 끝난 일 하나에서 단추를 고르는 데 쓰는 것.
#[derive(Clone, Debug, Default)]
pub struct Done<'a> {
    pub id: i64,
    pub title: &'a str,
    pub summary: &'a str,
    /// 결과 파일의 종류(image, html, pdf, text, video …)
    pub file: Option<&'a str>,
    pub rate: i64,
    /// jobs.report 전체
    pub report: &'a Value,
    pub text: &'a str,
    /// 이 일이 남긴, 아직 열린 확인할 것
    pub mine: Option<i64>,
}

impl Done<'_> {
    fn head(&self) -> String {
        one_line([st(&self.report["head"]), self.summary].into_iter().find(|s| !s.is_empty()).unwrap_or(""))
    }

    fn said(&self) -> &str {
        [st(&self.report["said"]), self.text].into_iter().find(|s| !s.is_empty()).unwrap_or("")
    }

    /// 결과가 비었거나 한도·오류 글뿐인가. 한도를 다룬 일의 보고는 걸리지 않는다.
    fn broken(&self) -> bool {
        let head = self.head();
        if self.report["broken"] == true || gate::is_broken(&head) || gate::is_broken(self.summary) {
            return true;
        }
        if head.chars().count() > 8 && !head.starts_with("끝났어요") {
            return false;
        }
        let body = self.said().trim();
        gate::is_broken(body) || (body.is_empty() && self.file.is_none() && head.is_empty())
    }

    /// 기획·설계를 끝내고 아직 만들기 전인가(이대로 만들기 단추를 붙일지).
    pub fn is_plan(&self) -> bool {
        let head = self.head();
        has(&PLAN, self.title.trim()) && !(has(&BUILT, &head) && !has(&PLAN_WORD, &head))
    }

    /// 결과 말 속에 열어 볼 링크가 뚜렷하게 하나면 그것.
    fn one_link(&self) -> Option<String> {
        let mut urls: Vec<String> = LINK_IN_TEXT
            .find_iter(self.said())
            .flatten()
            .map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '」', '』']).to_string())
            .filter(|u| !has(&LOCAL_LINK, u))
            .collect();
        let mut seen = std::collections::HashSet::new();
        urls.retain(|u| seen.insert(u.clone()));
        (urls.len() == 1).then(|| urls.remove(0))
    }

    pub fn buttons(&self) -> Vec<Value> {
        let mut all: Vec<(i64, Value)> = vec![];
        let plan = self.is_plan();
        let bad = self.broken() || self.rate == -1;
        let steps = clean(self.report["next"].as_array().cloned().unwrap_or_default());
        if bad {
            let about = [self.head(), self.summary.into(), head(self.said(), 400)].join(" ");
            let label = if gate::about_limit(&about) { "다른 AI로 다시 하기" } else { "다시 하기" };
            all.push((95, json!({"id": "rerun", "label": label, "do": "rerun"})));
        }
        if plan && !steps.iter().any(|n| has(&PLAN, st(&n["label"])) || st(&n["label"]).contains("만들")) {
            all.push((85, json!({"id": "build", "label": "이대로 만들기", "do": "follow", "text": BUILD})));
        }
        for (i, n) in steps.iter().enumerate() {
            all.push((80 - 18 * i as i64, json!({"id": format!("next{}", i + 1), "label": n["label"], "do": "follow", "text": n["text"]})));
        }
        if let Some(m) = self.mine {
            all.push((72, json!({"id": "mine", "label": "확인할 것 보기", "do": "mine", "mine": format!("m{m}")})));
        }
        if let Some(kind) = self.file.filter(|_| !bad) {
            let label = match kind {
                "image" => "크게 보기",
                "html" => "화면 열기",
                "pdf" | "text" => "문서 열기",
                "video" => "영상 보기",
                _ => "열어 보기",
            };
            all.push((66, json!({"id": "open", "label": label, "do": "open"})));
            // 무엇을 고쳤는지 적은 보고 글은 남에게 보낼 거리가 아니다
            if ["image", "pdf", "html", "video"].contains(&kind) || (kind == "text" && !truthy(&self.report["changes"])) {
                all.push((18, json!({"id": "share", "label": "다른 앱으로 보내기", "do": "share"})));
            }
        } else if let Some(url) = self.one_link().filter(|_| !bad) {
            all.push((64, json!({"id": "link", "label": "링크 열기", "do": "link", "url": url})));
        }
        all.push((40, json!({"id": "write", "label": if plan { "묻거나 고치기" } else { "이어서 말하기" }, "do": "write"})));
        if !bad {
            all.push((12, json!({"id": "redo", "label": "AI 바꿔 다시 하기", "do": "redo"})));
        }
        place(all)
    }
}

/// 멈춘 일의 단추.
pub fn for_failed(error: &str) -> Vec<Value> {
    let limit = gate::about_limit(error);
    let first = if limit { ("rerun", "다른 AI로 다시 하기") } else { ("retry", "다시 하기") };
    place(vec![
        (90, json!({"id": first.0, "label": first.1, "do": first.0})),
        (50, json!({"id": "cancel", "label": "그만두기", "do": "cancel"})),
        (12, json!({"id": "redo", "label": "AI 바꿔 다시 하기", "do": "redo"})),
    ])
}

/// 점수 차례로 줄 세우고 아래 자리(dock) 둘, 나머지는 한 줄(row)로.
fn place(mut all: Vec<(i64, Value)>) -> Vec<Value> {
    all.sort_by_key(|x| -x.0);
    let (mut dock, mut row) = (vec![], vec![]);
    for (_, mut b) in all {
        let low = ROW_ONLY.contains(&st(&b["do"])) || dock.len() >= DOCK;
        b["place"] = json!(if low { "row" } else { "dock" });
        if low {
            row.push(b)
        } else {
            dock.push(b)
        }
    }
    dock.append(&mut row);
    if let Some(b) = dock.first_mut() {
        b["primary"] = json!(true);
    }
    dock
}

/// 가벼운 AI 에게 '다음' 을 물을 글. 일한 AI 가 줄을 안 썼을 때만 쓴다.
pub fn ask_text(title: &str, report: &Value) -> String {
    let changes: Vec<String> = report["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| match st(&c["before"]) {
            "" => st(&c["after"]).to_string(),
            b => format!("{b} → {}", st(&c["after"])),
        })
        .collect();
    let said = st(&report["said"]);
    let tail: String = said.chars().skip(said.chars().count().saturating_sub(1500)).collect();
    let or = |s: &str| if s.is_empty() { "없음".to_string() } else { s.to_string() };
    let fills = [
        ("{title}", title.to_string()),
        ("{head}", st(&report["head"]).into()),
        ("{changes}", or(&changes.join("; "))),
        ("{missed}", or(st(&report["missed"]))),
        ("{said}", or(&tail)),
    ];
    fills.iter().fold(include_str!("next.txt").to_string(), |t, (k, v)| t.replace(k, v))
}

rx!(FENCES, r"^```(?:json)?\s*|\s*```$");

/// 그 답에서 다음 걸음. 모양이 틀리면 None.
pub fn answer(text: &str) -> Option<Vec<Value>> {
    let s = sub(&FENCES, text.trim(), |_| String::new());
    let v = parse(s.get(s.find('{')?..=s.rfind('}')?)?);
    v["next"].as_array().map(|a| clean(a.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(b: &[Value]) -> Vec<String> {
        b.iter().map(|x| format!("{}:{}", st(&x["id"]), st(&x["place"]))).collect()
    }

    #[test]
    fn buttons_follow_the_result() {
        let rep = json!({"head": "보고서를 다 썼어요.", "next": [{"label": "짧게 다듬기", "text": "절반으로 줄여 줘"}], "said": "다 썼어요"});
        let d = Done { id: 1, title: "보고서 쓰기", file: Some("text"), report: &rep, ..Default::default() };
        let b = d.buttons();
        assert_eq!(ids(&b), ["next1:dock", "open:dock", "write:row", "share:row", "redo:row"]);
        assert_eq!(b[0]["primary"], true);
    }

    #[test]
    fn a_plan_offers_to_build_it() {
        let rep = json!({"head": "앱 기획을 정리했어요."});
        let d = Done { title: "앱 화면 기획하기", report: &rep, ..Default::default() };
        assert_eq!(ids(&d.buttons())[0], "build:dock");
        let rep = json!({"head": "기능을 넣었어요."});
        assert!(!Done { title: "앱 화면 기획하기", report: &rep, ..Default::default() }.is_plan());
    }

    #[test]
    fn a_limit_message_offers_another_ai() {
        let d = Done { title: "조사", summary: "You've hit your usage limit", report: &Value::Null, ..Default::default() };
        assert_eq!(d.buttons()[0]["label"], "다른 AI로 다시 하기");
        assert_eq!(for_failed("한도에 닿았어요")[0]["do"], "rerun");
        assert_eq!(for_failed("멈췄어요")[0]["do"], "retry");
    }

    #[test]
    fn one_link_is_offered_and_two_are_not() {
        let rep = json!({"head": "주소를 찾아 두었어요.", "said": "여기예요: https://a.com/x."});
        let d = Done { title: "찾기", report: &rep, ..Default::default() };
        assert_eq!(d.buttons()[0]["url"], "https://a.com/x");
        let rep = json!({"head": "주소를 찾아 두었어요.", "said": "https://a.com https://b.com http://localhost:1"});
        assert_eq!(Done { title: "찾기", report: &rep, ..Default::default() }.buttons()[0]["id"], "write");
    }

    #[test]
    fn next_steps_are_cleaned() {
        let got = clean([json!("이대로 만들기 | 만들어 줘"), json!("없음"), json!("이대로 만들기"), json!({"label": "캘린더에 넣기"}), json!("셋째")]);
        assert_eq!(got, vec![json!({"label": "이대로 만들기", "text": "만들어 줘"}), json!({"label": "캘린더에 넣기", "text": "캘린더에 넣기"})]);
        assert_eq!(answer("```json\n{\"next\": []}\n```"), Some(vec![]));
        assert_eq!(answer("모르겠어요"), None);
    }
}

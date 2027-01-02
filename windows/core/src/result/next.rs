//! 결과에 이어 누를 단추 고르기(server/nextact.py).
//! 결과의 모양(열 파일, 링크, 기획, 실패)에서 바로 아는 것과, 일한 AI 가 적은 '다음:' 줄을 합쳐 점수로 고른다.
//!   [{"id", "label", "do", "primary"?, "place": "dock"|"row", …}]  앞에서부터 중요한 차례. 화면은 모르는 do 를 건너뛴다.
use super::gate;
use super::plain::{has, rx};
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
rx!(FULL_WIDTH, r"[가-힣ぁ-んァ-ヶ一-鿿]");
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
        let label = one_line(label.trim_matches(quotes).trim_matches([' ', '-', '·', '"', '\'']));
        // 라틴 글자는 폭이 절반쯤이다
        let label = cut(&label, if has(&FULL_WIDTH, &label) { LABEL_MAX } else { LABEL_MAX * 2 });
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

/// 검토기가 붙인 포괄적인 재시도만 식별한다. 사람이 쓴 후속 지시와 원본 충돌의 /more는 별개다.
pub(crate) const CHECK_AGAIN: &str = "확인에서 맞지 않다고 한 곳을 마저 고치고, 같은 잘못이 더 없는지 전체를 다시 확인해 주세요.";

fn automatic(b: &Value) -> bool {
    b["label"] == "마저 고치기" && st(&b["text"]).trim() == CHECK_AGAIN
}

// 설치·승인·다른 담당의 반영은 같은 AI에게 다시 시켜 해결할 수 없다.
// 고칠 점과 검토 도장은 그대로 두고, 반복해서 누르게 되는 추천만 거른다.
fn waiting(report: &Value) -> bool {
    let missed = st(&report["missed"]).trim();
    if missed.is_empty() || matches!(missed, "없음" | "-" | "없어요") {
        return true;
    }
    let pending = |s: &str| {
        let s = s.split_whitespace().collect::<String>();
        [
            "전담작업에서",
            "담당작업에서만",
            "전담배포",
            "배포권한이없",
            "승인이필요",
            "승인을기다",
            "허락을기다",
            "허용을기다",
            "반영대기",
            "설치대기",
            "심사대기",
            "배포대기",
            "시험판에아직",
            "미반영",
            "아직반영되지",
            "아직배포되지",
            "실기기에서만확인",
            "로그인이필요",
            "잠금을풀어",
        ]
        .iter()
        .any(|w| s.contains(w))
    };
    let delegated = |p: &Value| {
        let text = st(&p["text"]).split_whitespace().collect::<String>();
        // 실제 지적과 별개로 적용 담당이 따로 있는 경우가 있다.
        let assigned = ["별도앱담당", "전담작업", "앱전담", "담당작업에서만"].iter().any(|w| text.contains(w));
        // 검증을 마친 뒤 자동 반영만 기다리는 안내가 요약 대신 세부 항목에 올 수도 있다.
        // 화면 자체에 대기 문구가 있거나 검증 중인 경우와 구분한다.
        let rollout = ["자동반영", "자동적용"].iter().any(|step| {
            let Some((before, after)) = text.split_once(step) else { return false };
            ["을기다리고있", "을기다려", "만남"].iter().any(|w| after.starts_with(w))
                && ["검증을마쳤", "검증완료", "검사를통과", "시험을마쳤"].iter().any(|w| before.contains(w))
        });
        pending(st(&p["name"])) || rollout || (assigned && ["반영해야", "넣어야", "기다", "이어", "전달했"].iter().any(|w| text.contains(w)))
    };
    crate::ship::prerequisite::waiting_for(missed, missed)
        || pending(missed)
        || pending(st(&report["head"]))
        || report["points"].as_array().into_iter().flatten().any(delegated)
}

/// 설치·전송을 실제로 다시 시키는 추천만 본다. 등록 방법, 연결 확인, 미리보기는 그대로 둔다.
fn needs_prerequisite(button: &Value, missed: &str) -> bool {
    let label = crate::threads::text::key(st(&button["label"]));
    if !["올리기", "전송하기", "제출하기", "보내기", "배포하기", "설치하기", "업로드", "업로드하기", "설치", "배포", "전송"]
        .iter()
        .any(|verb| label.ends_with(verb))
    {
        return false;
    }
    let task = format!("{label} {}", st(&button["text"]));
    crate::ship::prerequisite::waiting_for(&task, missed)
}

/// 새 보고와 저장된 앞 판의 보고에 같은 규칙을 쓴다. 빈 배열을 남겨 다시 추천을 만들지 않는다.
pub(crate) fn filter_retry(job: &crate::store::Row, report: &mut Value) {
    let missed = st(&report["missed"]).trim();
    if !missed.is_empty() {
        let missed = missed.to_owned();
        if let Some(buttons) = report.get_mut("next").and_then(Value::as_array_mut) {
            buttons.retain(|b| !needs_prerequisite(b, &missed));
        }
    }
    if !report["next"].as_array().is_some_and(|a| a.iter().any(automatic)) {
        return;
    }
    let repeated = || {
        job.s("followup").contains(CHECK_AGAIN)
            || job
                .json("plan")
                .as_array()
                .into_iter()
                .flatten()
                .rev()
                .take_while(|p| truthy(&p["followup"]))
                .any(|p| st(&p["t"]).starts_with("확인에서 맞지 않다고 한 곳을 마저 고치고"))
    };
    if waiting(report) || repeated() {
        if let Some(buttons) = report["next"].as_array_mut() {
            buttons.retain(|b| !automatic(b));
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(b: &[Value]) -> Vec<String> {
        b.iter().map(|x| format!("{}:{}", st(&x["id"]), st(&x["place"]))).collect()
    }

    #[test]
    fn review_retry_preserves_help_and_removes_impossible_transfer() {
        let job = crate::store::Row::default();
        let upload =
            json!({"label":"시험판 올리기","text":"신규 앱 등록을 마쳤으니 확인 카드를 별도 시험판으로 올리고 아이폰 설치 가능 여부까지 확인해 주세요."});
        let help = json!({"label":"앱 등록 방법 보기","text":"App Store Connect에 올리기 전 등록 절차를 알려 주세요."});
        let install = json!({"label":"아이폰에 설치","text":"연결된 아이폰에 직접 설치해 주세요."});
        let mut report = json!({"missed":"애플에 신규 앱 등록이 완료되지 않아 시험판 배포와 실제 진동 확인을 마치지 못했어요.","next":[upload, help, install]});
        filter_retry(&job, &mut report);
        assert_eq!(report["next"], json!([help, install]));
        let flight = json!({"label":"TestFlight에 올리기","text":"시험판을 올려 주세요."});
        let mut report = json!({"missed":"아이폰에 연결할 수 없어요.","next":[install, flight]});
        filter_retry(&job, &mut report);
        assert_eq!(report["next"], json!([flight]));
        let mut ready = json!({"missed":"앱에서 소리가 겹쳐요.","next":[upload]});
        filter_retry(&job, &mut ready);
        assert_eq!(ready["next"], json!([upload]));
    }

    #[test]
    fn review_retry_is_not_a_release_button_or_a_loop() {
        let mut job = crate::store::Row::default();
        let retry = json!({"label":"마저 고치기","text": CHECK_AGAIN});
        let own = json!({"label":"고칠 곳 말하기","text":"사진을 넓혀 줘"});
        for (head, missed) in [
            ("허용을 물어보도록 고쳤어요.", ""),
            ("시험용 앱을 만들었어요.", "아이폰이 연결되지 않아 설치와 실제 진동 확인을 마치지 못했어요."),
            ("파일이 준비됐어요.", "App Store Connect에 앱 등록이 필요해요."),
            ("앱에는 아직 반영되지 않았어요.", "앱에서 단계가 달라 보일 수 있어요."),
            ("시안은 준비됐어요.", "앱 원본은 담당 작업에서만 고칠 수 있어요."),
        ] {
            let mut report = json!({"head":head,"missed":missed,"next":[retry,own]});
            filter_retry(&job, &mut report);
            assert_eq!(report["next"], json!([own]));
            assert_eq!(report["missed"], missed);
        }
        let mut delegated = json!({"missed":"앱에서는 첫 결과만 보일 수 있어요.",
            "points":[{"name":"앱 반영", "text":"맥과 아이폰은 별도 앱 담당에서 같은 내용을 반영해야 보여요."}],"next":[retry]});
        filter_retry(&job, &mut delegated);
        assert_eq!(delegated["next"], json!([]));
        let mut real = json!({"head":"버튼을 만들었어요.","missed":"두 번 누르면 둘이 생겨요.","next":[retry]});
        filter_retry(&job, &mut real);
        assert_eq!(real["next"], json!([retry]));
        job.0.insert("followup".into(), json!(CHECK_AGAIN));
        filter_retry(&job, &mut real);
        assert_eq!(real["next"], json!([]));
        let mut own = json!({"next":[{"label":"마저 고치기", "text":"표의 날짜도 고쳐 줘"}]});
        filter_retry(&job, &mut own);
        assert_eq!(own["next"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn verified_rollout_in_a_detail_does_not_request_the_same_work_again() {
        let job = crate::store::Row::default();
        let retry = json!({"label":"마저 고치기", "text":CHECK_AGAIN});
        let own = json!({"label":"마저 고치기", "text":"다른 화면의 글자도 고쳐 줘"});
        let report = json!({
            "head":"겹쳐 보이던 단추를 고쳤어요.",
            "points":[{"name":"적용 시점","text":"수정본 검증을 마쳤고 자동 반영을 기다리고 있어요."}],
            "missed":"단추가 계속 겹쳐 보일 수 있어요.", "next":[retry,own]
        });
        let mut ready = report.clone();
        filter_retry(&job, &mut ready);
        assert_eq!(ready["next"], json!([own]));
        assert_eq!(ready["missed"], report["missed"]);
        for text in [
            "자동 반영을 기다리는 동안 검증을 진행하고 있어요.",
            "자동 반영을 기다리는 화면의 글자를 고쳤어요.",
            "검증을 마쳤지만 자동 반영을 기다리는 화면에 줄이 남아요.",
            "수정본 검증을 마쳤지만 자동 반영에 실패했어요.",
        ] {
            let mut other = report.clone();
            other["points"][0]["text"] = json!(text);
            filter_retry(&job, &mut other);
            assert_eq!(other["next"], report["next"]);
        }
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
    }
}

//! 끝까지 가지 못한 일의 지금: 왜 멈췄고 다시 해도 되는지.
//! 그냥 멈춘 일은 하던 데서 이어 할 수 있다. 승인받아 실행하던 일은 겹쳐 하지 않는 것이 확인된 때에만 다시 시도한다.
use super::text::{plain, rx};
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Value};

rx!(REFUSED, r"(?i)사용자.{0,12}(?:거절|취소)|user.{0,12}(?:rejected|cancel)|approval denied|승인.{0,6}거절");
rx!(CONSENT, r"(?i)승인\s*창|approval.*(?:unavailable|not available)|elicitation|non.interactive");
rx!(LOGIN, r"(?i)로그인|인증|invalid_grant|접근.*거부|권한.*(?:거절|막|없)|permission denied");
rx!(CANCELED, r"(?i)거절|취소|rejected|cancelled|canceled");
// plop 이 사람에게 적은 까닭
rx!(TOLD, r"[가-힣].*요\.?$");
rx!(OFFLINE, r"(?i)연결|network|connection|일시|응답.*없");

/// 겹쳐 보낼 수 있는 일에는 두지 않는 단추
const AGAIN: [&str; 6] = ["ship", "install", "retry", "rerun", "redo", "follow"];
/// 멈춘 채 이어서 시킬 때의 말.
const RETRY: &str = "기존 승인으로 남은 실행을 다시 시도해 줘.";

pub struct Stopped {
    /// failed, waiting, retrying, action
    pub state: String,
    pub reason: String,
    pub can_retry: bool,
    /// 승인을 받아 실행하던 것인가. 다시 하면 같은 것이 두 번 갈 수 있다
    approved: bool,
    /// 사람이 취소하거나 거절해서 멈췄다. 같은 것을 다시 권하지 않는다.
    refused: bool,
}

impl Stopped {
    fn new(state: &str, reason: &str) -> Stopped {
        Stopped { state: state.into(), reason: reason.into(), can_retry: false, approved: false, refused: false }
    }

    fn refused() -> Stopped {
        Stopped { refused: true, ..Stopped::new("action", "실행이 취소됐어요. 같은 요청을 다시 보내지 않아요.") }
    }

    pub fn label(&self) -> &'static str {
        match self.state.as_str() {
            "waiting" => "연결을 기다리고 있어요",
            "retrying" => "다시 해 보고 있어요",
            "action" => "직접 확인해 주세요",
            _ => "끝내지 못했어요",
        }
    }

    /// 보통의 다시 하기를 막는가. 승인받아 실행한 것과 하다가 연결이 끊긴 것은 다시 하면 두 번 될 수 있다.
    fn held(&self) -> bool {
        self.approved || self.can_retry || ["waiting", "retrying"].contains(&self.state.as_str())
    }

    /// 그냥 멈춘 일인가: 사람이 하던 데서 이어 하게 할 수 있다.
    fn plain(&self, j: &Row) -> bool {
        j.s("status") == "failed" && !self.refused && !self.held()
    }

    /// 카드와 결과에 쓸 까닭 한 줄. 그냥 멈춘 일은 일에 적힌 말 그대로.
    pub fn why(&self, j: &Row) -> String {
        match j.s("error").trim() {
            e if !e.is_empty() && self.plain(j) => plain(e, Some(200)),
            _ => self.reason.clone(),
        }
    }

    /// 사람이 볼 것이 없으면(저절로 다시 하는 중) 내 차례로 올리지 않는다.
    pub fn card(&self, j: &Row) -> Option<Value> {
        if self.state == "retrying" || (self.state == "waiting" && !self.can_retry) {
            return None;
        }
        let id = j.i("id");
        let (path, body) = match j.s("status") {
            "done" => (format!("/jobs/{id}/followup"), json!({"text": RETRY})),
            _ => (format!("/jobs/{id}/retry"), json!({})),
        };
        let label = if self.plain(j) { "다시 하기" } else { "다시 시도" };
        let acts = if self.can_retry || self.plain(j) { vec![json!({"id": "retry", "label": label, "call": {"path": path, "body": body}})] } else { vec![] };
        Some(json!({"kind": "stuck", "text": self.label(), "note": self.why(j), "acts": acts, "ref": format!("job:{id}"), "step": self.label()}))
    }
}

impl Stopped {
    /// 일 화면이 읽는 꼴(execution): 까닭과, 어디까지 했고 이제 무엇을 하면 되는지.
    fn told(&self, j: &Row) -> Value {
        let plan = j.json("plan");
        let plan = plan.as_array().map(Vec::as_slice).unwrap_or_default();
        // 앞 차례에서 마친 것을 이번에 마친 것으로 읽지 않는다
        let turn = |p: &Value| int(&p["followup"]).max(0);
        let this = plan.last().map(turn);
        let done = plan.iter().rev().find(|p| Some(turn(p)) == this && p["s"] == "d" && !st(&p["t"]).trim().is_empty());
        let done = done.map(|p| cut(&one_line(st(&p["t"])), 80));
        let (completed, next) = if self.plain(j) {
            let so_far = done.map(|t| format!(" 「{t}」 단계까지는 했어요.")).unwrap_or_default();
            (self.why(j) + &so_far, "다시 하기를 누르면 하던 데서 이어서 해요.")
        } else {
            let so_far = done.map_or_else(|| "어디까지 끝났는지 확인하지 못했어요.".into(), |t| format!("‘{t}’ 단계를 마쳤어요."));
            let next = match self.state.as_str() {
                "retrying" => "실행 상태를 계속 확인해요.",
                _ if self.can_retry => "다시 시도 단추로 이어서 할 수 있어요.",
                "action" if !self.reason.is_empty() => &self.reason,
                "waiting" => "연결과 앞선 처리 결과를 확인해야 해요.",
                _ => "앞선 처리 결과를 확인해야 해요.",
            };
            (so_far, next)
        };
        json!({
            "state": self.state, "label": self.label(), "reason": self.why(j), "can_retry": self.can_retry || self.plain(j),
            "approved": self.approved, "completed": completed, "next_step": next,
        })
    }

    /// 겹쳐 보낼 수 있으면 다시 하는 단추를 거두고, 다시 해도 되는 것이 확인된 때에만 하나를 둔다.
    fn offered(&self, j: &Row, mut next: Vec<Value>) -> Vec<Value> {
        if !self.held() {
            return next;
        }
        next.retain(|b| !AGAIN.contains(&st(&b["id"])) && !AGAIN.contains(&st(&b["do"])));
        if self.can_retry && self.state != "retrying" {
            let how = if j.s("status") == "done" { "follow" } else { "retry" };
            next.insert(0, json!({"id": "execution-retry", "label": "다시 시도", "do": how, "text": RETRY, "place": "dock", "primary": true}));
        }
        next
    }
}

/// 멈춘 일이면 일과 그 보고에 까닭(execution)을 싣고 단추를 거른다.
pub fn decorate(s: &Store, j: &Row, d: &mut Value) {
    let Some(stopped) = of(s, j) else { return };
    let told = stopped.told(j);
    if !d["report"].is_object() {
        let head = [st(&d["summary"]), j.s("summary")].into_iter().find(|t| !t.is_empty()).unwrap_or("실행을 마치지 못했어요.");
        d["report"] = json!({"head": head});
    }
    d["report"]["execution"] = told.clone();
    d["execution"] = told;
    let next = d["next"].as_array_mut().map(std::mem::take).unwrap_or_default();
    d["next"] = json!(stopped.offered(j, next));
}

/// 멈춘 일의 단추에서 겹쳐 보낼 수 있는 것을 거른다.
pub fn buttons(s: &Store, j: &Row, next: Vec<Value>) -> Vec<Value> {
    match of(s, j) {
        Some(stopped) => stopped.offered(j, next),
        None => next,
    }
}

/// 다시 해도 되는 것이 확인되지 않아 막아야 하는가.
pub fn barred(s: &Store, j: &Row) -> bool {
    of(s, j).is_some_and(|x| x.held() && !x.can_retry)
}

/// 오류 글에서 까닭을 가른다.
fn classify(text: &str) -> Stopped {
    if REFUSED.is_match(text) {
        Stopped::refused()
    } else if CONSENT.is_match(text) {
        Stopped::new("action", "연결 서비스에서 직접 승인을 확인해야 해요.")
    } else if LOGIN.is_match(text) {
        Stopped::new("action", "연결된 계정의 로그인과 접근 권한을 확인해야 해요.")
    } else if CANCELED.is_match(text) {
        Stopped::refused()
    } else if OFFLINE.is_match(text) {
        Stopped::new("waiting", "연결되지 않아 실행을 마치지 못했어요.")
    } else {
        Stopped::new("failed", "실행을 마치지 못했어요. 앞선 처리 결과를 확인해야 해요.")
    }
}

/// 이 일이 멈춘 까닭. 일을 돌린 쪽이 적어 둔 것(kv execution:<일>)이 이번 차례의 것이면 그것을 믿는다.
pub fn of(s: &Store, j: &Row) -> Option<Stopped> {
    let id = j.i("id");
    let same = |rec: &Value| truthy(rec) && num(&rec["finished"]) == j.f("finished");
    let rec = s.get(&format!("execution:{id}"));
    if same(&rec) {
        let approved = truthy(&rec["approved"]) || same(&s.get(&format!("ship_done:{id}")));
        return Some(Stopped { can_retry: truthy(&rec["can_retry"]), approved, ..Stopped::new(st(&rec["state"]), st(&rec["reason"])) });
    }
    let ship = s.get(&format!("ship_done:{id}"));
    if same(&ship) && ship["outcome"] == "blocked" {
        let rep = super::text::report(j);
        let got = classify(&format!("{}\n{}\n{}\n{}", st(&rep["head"]), st(&rep["missed"]), st(&rep["said"]), j.s("error")));
        return Some(Stopped { approved: true, ..got });
    }
    if j.s("status") != "failed" {
        return None;
    }
    // 적어 둔 것은 멈춘 미션에 있다. 프로젝트의 글만 보면 끊긴 것을 저절로 다시 하는 줄 알고 카드도 단추도 없이 멈춰 있다
    let kids = if j.s("kind") == "project" { s.children(id) } else { vec![] };
    kids.iter().find(|k| k.s("status") == "failed").and_then(|k| of(s, k)).or_else(|| {
        let (found, why) = (classify(j.s("error")), cut(&one_line(j.s("error")), 120));
        Some(match found.state == "failed" && !why.is_empty() {
            true if TOLD.is_match(&why) => Stopped::new("failed", &why),
            true => Stopped::new("failed", &format!("실행을 마치지 못했어요: {why}")),
            false => found,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn failed(error: &str) -> Row {
        let mut j = Row::default();
        for (k, v) in [("id", json!(7)), ("status", json!("failed")), ("error", json!(error)), ("finished", json!(10.0))] {
            j.set(k, v);
        }
        j
    }

    #[test]
    fn what_was_approved_is_not_offered_again() {
        let s = memory_store();
        s.set("ship_done:7", json!({"outcome": "blocked", "finished": 10.0}));
        let card = of(&s, &failed("승인을 거절했어요")).unwrap().card(&failed("")).unwrap();
        assert_eq!((st(&card["text"]), card["acts"].as_array().unwrap().len()), ("직접 확인해 주세요", 0));
    }

    #[test]
    fn what_may_go_twice_loses_its_buttons_and_a_safe_one_gets_one() {
        let s = memory_store();
        let mut j = failed("승인을 거절했어요");
        j.set("plan", json!([{"t": "글 올리기", "s": "d", "followup": 0}, {"t": "주소 바꾸기", "s": "f", "followup": 1}]).to_string());
        let shown = || json!({"next": [{"id": "retry", "do": "retry"}, {"id": "next1", "do": "follow"}, {"id": "cancel", "do": "cancel"}]});
        let ids = |d: &Value| d["next"].as_array().unwrap().iter().map(|b| st(&b["id"]).to_string()).collect::<Vec<_>>();
        s.set("ship_done:7", json!({"outcome": "blocked", "finished": 10.0}));
        let mut d = shown();
        decorate(&s, &j, &mut d);
        assert_eq!((ids(&d), barred(&s, &j)), (vec!["cancel".to_string()], true));
        assert_eq!(d["execution"]["completed"], "어디까지 끝났는지 확인하지 못했어요.", "앞 차례에 마친 것은 치지 않는다");
        assert_eq!((&d["report"]["head"], &d["report"]["execution"]["approved"]), (&json!("실행을 마치지 못했어요."), &json!(true)));
        s.set("execution:7", json!({"state": "waiting", "reason": "연결이 끊겼어요.", "can_retry": true, "finished": 10.0}));
        let mut d = shown();
        decorate(&s, &j, &mut d);
        assert_eq!((ids(&d), barred(&s, &j)), (vec!["execution-retry".to_string(), "cancel".into()], false));
        let (mut d, plain) = (shown(), failed("창고 문이 잠겨 있어요"));
        decorate(&memory_store(), &plain, &mut d);
        assert_eq!((ids(&d).len(), &d["execution"]["can_retry"]), (3, &json!(true)));
        assert_eq!(d["execution"]["next_step"], "다시 하기를 누르면 하던 데서 이어서 해요.");
    }

    #[test]
    fn a_job_that_just_stopped_says_why_and_goes_on() {
        let s = memory_store();
        let j = failed("사진이 너무 커서 읽지 못했어요.");
        let card = of(&s, &j).unwrap().card(&j).unwrap();
        assert_eq!((st(&card["text"]), st(&card["note"])), ("끝내지 못했어요", "사진이 너무 커서 읽지 못했어요."));
        assert_eq!((st(&card["acts"][0]["label"]), st(&card["acts"][0]["call"]["path"])), ("다시 하기", "/jobs/7/retry"));
    }

    #[test]
    fn a_project_says_what_stopped_its_mission() {
        let s = memory_store();
        s.x("INSERT INTO jobs(id,parent,kind,title,status,error,finished,created) VALUES(8,7,'mission','값 표','failed','연결 끊김',20,1)", []);
        let mut j = failed("미션 「값 표」: 연결 끊김");
        j.set("kind", "project");
        j.set("finished", Value::Null);
        let card = |state: &str| {
            s.set("execution:8", json!({"state": state, "reason": "연결이 끊겼어요.", "can_retry": true, "finished": 20.0}));
            of(&s, &j).unwrap().card(&j)
        };
        assert_eq!(card("waiting").unwrap()["acts"][0]["call"]["path"], "/jobs/7/retry");
        assert!(card("retrying").is_none(), "저절로 다시 하는 동안에는 내 차례가 아니다");
    }

    #[test]
    fn a_plain_failure_tells_why_and_can_be_done_again() {
        let s = memory_store();
        let card = of(&s, &failed("창고 문이\n잠겨 있어요")).unwrap().card(&failed("")).unwrap();
        assert_eq!((st(&card["note"]), st(&card["acts"][0]["label"])), ("창고 문이 잠겨 있어요", "다시 하기"), "사람에게 적은 말은 그대로");
        let card = of(&s, &failed("exit code 3")).unwrap().card(&failed("")).unwrap();
        assert!(st(&card["note"]).starts_with("실행을 마치지 못했어요"), "{card}");
    }

    #[test]
    fn a_job_that_never_started_can_be_tried_again() {
        let s = memory_store();
        s.set("execution:7", json!({"state": "waiting", "reason": "연결이 끊겼어요.", "can_retry": true, "finished": 10.0}));
        let j = failed("연결 끊김");
        assert_eq!(of(&s, &j).unwrap().card(&j).unwrap()["acts"][0]["call"]["path"], "/jobs/7/retry");
        s.set("execution:7", json!({"state": "retrying", "reason": "", "can_retry": true, "finished": 10.0}));
        assert!(of(&s, &j).unwrap().card(&j).is_none());
    }
}

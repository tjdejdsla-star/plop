//! 가벼운 부탁(kind=quick): 일 목록에 올리지 않고 그 답을 대화 말풍선에 적는다(server/worker.py 의 _quick_end·_quick_say).
use crate::app::A;
use crate::store::Row;
use crate::util::*;
use regex::Regex;
use serde_json::json;
use std::sync::LazyLock;

/// 말풍선을 어떻게 닫나.
#[derive(Clone, Copy, PartialEq)]
pub enum End {
    Done,
    Failed,
    Canceled,
}

fn bubble(j: &Row) -> Option<i64> {
    (j.s("kind") == "quick").then(|| j.oi("talk_id")).flatten()
}

/// 답이 늘어나는 동안 말풍선에 보인다.
pub fn saying(app: &A, j: &Row, text: &str) {
    if let Some(t) = bubble(j) {
        app.store.set_talk(t, &answer(text), false, false, Some(json!({"quick": {"state": "doing", "job": j.i("id")}})));
    }
}

/// 말풍선을 닫는다. 가벼운 부탁이 아니면 아무 일도 없다.
pub fn say(app: &A, j: &Row, text: &str, end: End) {
    let Some(t) = bubble(j) else { return };
    let state = match end {
        End::Done => "done",
        End::Failed => "failed",
        End::Canceled => "canceled",
    };
    app.store.set_talk(t, text, true, end == End::Failed, Some(json!({"quick": {"state": state, "job": j.i("id")}})));
}

/// 한도가 풀리기를 기다린다고 말풍선에 적는다.
pub fn waiting(app: &A, j: &Row, until: f64) {
    if let Some(t) = bubble(j) {
        let text = format!("사용 한도에 닿아 기다리는 중이에요. {}쯤 풀리면 자동으로 이어서 할게요.", fmt("%m월 %d일 %H:%M", until));
        app.store.set_talk(t, &text, false, false, Some(json!({"quick": {"state": "doing", "job": j.i("id")}})));
    }
}

/// 끝맺는 줄(파일:, 일정 적기:, 요약:)을 떼고 답만.
fn answer(text: &str) -> String {
    static FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*(?:파일|(?:일정|할 일) 적기)\s*[:：].*$").unwrap());
    static SUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*요약\s*[:：]\s*").unwrap());
    SUM.replace_all(&FILE.replace_all(text, ""), "").trim().to_string()
}

pub fn finish(app: &A, j: &Row, text: &str) {
    let (s, jid) = (&app.store, j.i("id"));
    let mut said = answer(text);
    if said.is_empty() {
        said = "했어요.".into();
    }
    let line = one_line(&said);
    s.update_job_quiet(
        jid,
        json!({"status": "done", "step": 4, "summary": head(&line, 300), "result_text": head(text, 20000), "finished": now(), "error": null, "followup": null}),
    );
    s.mark_job(jid, "done", None);
    say(app, j, &said, End::Done);
    s.changed();
    s.notify("done", j.s("title"), &head(&line, 160), json!({"quick": true, "id": jid}));
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_answer_is_shown() {
        assert_eq!(super::answer("서울은 맑아요.\n요약: 맑음이에요\n파일: 없음"), "서울은 맑아요.\n맑음이에요");
        assert_eq!(super::answer("적어 뒀어요.\n일정 적기: 치과 | 스케일링 | 12월 30일 15시"), "적어 뒀어요.");
    }
}

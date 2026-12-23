//! 한 줄을 받는 곳(server/worker.py 의 받기·대화·계획). 물음이면 바로 답하고, 일이면 나눠 줄에 세운다.
use crate::app::A;
use crate::http::Bad;
use serde_json::{json, Value};

/// 받은 한 줄.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub text: String,
    /// 어디서 왔나: web, phone, windows, schedule …
    pub src: String,
    /// auto(알아서), ask(대화), task(일)
    pub mode: String,
    /// 정해 준 AI
    pub want: Option<String>,
    /// 함께 온 첨부를 저장하고 만든 [첨부] 글
    pub att: String,
    /// 보고 있던 자리: {"thread": 3, "job": 12, "project": "여행"}
    pub here: Value,
}

/// 받아서 처리를 시작하고 바로 답한다(POST /capture 의 답과 같은 모양).
pub fn take(app: &A, line: Line) -> Result<Value, Bad> {
    let _ = (app, line);
    Err(Bad::new(503, "아직 받을 수 없어요."))
}

/// plop 이 먼저 말한다(예약이 끝났거나 알릴 것이 있을 때).
pub fn say(app: &A, text: &str, extra: Value) -> i64 {
    let extra = if extra.is_null() { json!({}) } else { extra };
    app.store.add_talk("hub", text, true, extra)
}

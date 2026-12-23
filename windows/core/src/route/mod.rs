//! 어느 AI 의 어느 모델에게 얼마나 생각하게 할지 고른다(server/route.py, alloc.py, choice 는 cards.json).
//! 고르기만 한다. 돌리는 것은 work 와 talk.
use crate::app::A;
use crate::engines::Role;
use serde_json::Value;

/// 무엇을 맡기려는가.
#[derive(Clone, Debug, Default)]
pub struct Want {
    pub cat: String,
    /// 받은 글과 제목(일의 모습을 본다)
    pub text: String,
    /// light, normal, heavy
    pub size: String,
    /// 사용자가 정한 AI("claude" 또는 "claude:opus")와 노력
    pub engine: Option<String>,
    pub effort: Option<String>,
    /// 계획이 적은 필요(jobs.need)
    pub need: Value,
    /// 몇 번째 다시 하는 것인가
    pub redo: i64,
    /// 이미 안 된 AI(한도, 꺼짐)
    pub skip: Vec<String>,
}

/// 고른 것. jobs.pick 에 그대로 적힌다.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Pick {
    pub engine: String,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model_label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effort: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effort_label: String,
    /// 왜 이 AI 인지 한 줄
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// user(사용자가 정함), card(분배표), only(하나뿐)
    pub by: String,
}

/// 고른다. 쓸 수 있는 AI 가 없으면 화면에 보일 까닭.
pub fn pick(app: &A, role: Role, want: &Want) -> Result<Pick, String> {
    let _ = app;
    let first = crate::engines::chain(role, want.engine.as_deref()).into_iter().find(|(e, _)| !want.skip.iter().any(|s| s == e.name()));
    let Some((e, model)) = first else {
        return Err("지금 쓸 수 있는 AI 가 없어요. 설정 > AI 에서 연결해 주세요.".into());
    };
    let effort = want.effort.clone().unwrap_or_default();
    Ok(Pick {
        engine: e.name().into(),
        label: e.label(),
        model_label: crate::models::label(e.name(), &model),
        effort_label: crate::models::effort_label(&effort).into(),
        model,
        effort,
        why: String::new(),
        by: if want.engine.is_some() { "user" } else { "only" }.into(),
    })
}

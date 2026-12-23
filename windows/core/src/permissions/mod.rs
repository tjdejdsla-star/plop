//! 맡긴 일이 도구를 쓰기 앞에 해도 되는지 정한다(server/permissions.py). 묻는 것은 허용 카드(asks)로.
use crate::app::A;
use serde_json::Value;

/// 도구를 쓰겠다는 것 하나.
pub struct Call<'a> {
    pub job: Option<i64>,
    /// 도구 이름(Claude 의 이름으로 맞춘다: Bash, Write, Edit, WebFetch, mcp__…)
    pub tool: &'a str,
    pub input: &'a Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Allow,
    /// 까닭(AI 가 읽는다)
    Deny(String),
    /// 카드를 냈다(asks 번호). wait 로 답을 기다린다
    Ask(i64),
}

/// 바로 정하거나, 카드를 낸다.
pub fn judge(app: &A, call: &Call<'_>) -> Verdict {
    let _ = (app, call);
    Verdict::Deny("허용을 확인할 수 없어 하지 않았어요.".into())
}

/// 카드의 답을 기다린다. 허용이면 Ok, 아니면 AI 에게 줄 말.
pub fn wait(app: &A, ask: i64) -> Result<(), String> {
    let _ = (app, ask);
    Err("허용을 확인할 수 없어 하지 않았어요.".into())
}

/// 정하고, 물었으면 기다리기까지. 엔진이 스스로 허용을 물을 때(Codex, 로컬 AI) 부른다.
pub fn ask(app: &A, call: &Call<'_>) -> Result<(), String> {
    match judge(app, call) {
        Verdict::Allow => Ok(()),
        Verdict::Deny(why) => Err(why),
        Verdict::Ask(id) => wait(app, id),
    }
}

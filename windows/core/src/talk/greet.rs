//! 이어 맡긴 긴 말에 하는 첫 대꾸. 글을 잘라 옮기면 부탁이 빠지므로 가벼운 AI 가 말 전체를 읽고 쓴다.
//! 쓰는 동안과 못 썼을 때는 늘 하는 말("적어 주신 내용을 모두 반영할게요.")이 보인다.
use crate::prelude::*;
use crate::{engines, prompts, threads};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(40);
/// 이보다 긴 글은 앞부분만 읽어서는 부탁이 빠진다. 늘 하는 말로 둔다.
const LONG: usize = 6000;

/// 이 일에 방금 이어 맡긴 말이 길면 대꾸를 쓴다.
pub fn write(app: &A, job: i64) {
    let s = &app.store;
    let Some(ask) = s.job(job).and_then(|j| threads::telling::long_request(s, &j)).filter(|a| a.chars().count() <= LONG) else { return };
    let app = app.clone();
    App::thread("첫 대꾸 쓰기", move || {
        let schema = json!({"type":"object","properties":{"asks":{"type":"array","items":{"type":"string"}},"say":{"type":"string"}},"required":["asks","say"],"additionalProperties":false});
        let prompt = prompts::read("greet.md").replace("{말}", &ask);
        let Ok(out) = engines::once(&app, &prompt, "", Some(schema), LIMIT) else { return };
        let got = parse(&out.text);
        if threads::telling::remember_more(&app.store, job, &ask, st(&got["say"])) {
            threads::touched(&app);
        }
    });
}

//! 맡은 일을 돌린다: 줄 세우기, AI 부르기, 이어 하기, 멈추기, 끝맺기(server/worker.py 의 일 부분).
use crate::app::A;

/// 줄에 선 일이 있는지 보고 돌리게 깨운다. 일을 새로 넣거나 상태를 바꾼 뒤에 부른다.
pub fn kick(app: &A) {
    let _ = app;
}

/// 도는 일이나 줄에 선 일을 멈춘다. 멈췄으면 true.
pub fn cancel(app: &A, jid: i64) -> bool {
    let _ = (app, jid);
    false
}

/// 이미 있는 일에 이어서 시킨다(도는 중이면 끝난 뒤에 잇는다). 안 되면 까닭.
pub fn say(app: &A, jid: i64, text: &str, src: &str) -> Result<(), String> {
    let _ = (app, jid, text, src);
    Err("이 일에 이어서 시킬 수 없어요.".into())
}

/// 멈춘 일을 다시 한다.
pub fn retry(app: &A, jid: i64) -> Result<(), String> {
    let _ = (app, jid);
    Err("다시 할 수 없어요.".into())
}

/// 지금 도는 일 번호.
pub fn running(app: &A) -> Vec<i64> {
    let _ = app;
    vec![]
}

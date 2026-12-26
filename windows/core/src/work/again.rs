//! 다시 켜기. 고친 본체를 넣은 뒤 부른다: 새 일은 멈춰 세우고, 하던 일과 쓰던 답이 끝나면 저를 그 자리에서 새로 켠다.
use super::desk::desk;
use crate::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

/// 하던 일을 기다려 주는 때까지(초). 넘으면 끊고, 켜진 뒤에 하던 데서 이어 한다
const PATIENCE: f64 = 20.0 * 60.0;
/// 쓰던 답을 기다려 주는 때까지(초)
const ANSWER: f64 = 120.0;

#[derive(Default)]
struct Again {
    able: AtomicBool,
    asked: parking_lot::Mutex<Option<f64>>,
    ready: Notify,
}

/// 스스로 다시 켤 수 있는 프로그램이 기다리는 자리. 켤 때가 되면 끝난다.
pub async fn wanted(app: &A) {
    let again = app.of::<Again>();
    again.able.store(true, Ordering::Relaxed);
    again.ready.notified().await;
}

pub fn ask(app: &A) -> Result<(), Bad> {
    let again = app.of::<Again>();
    if !again.able.load(Ordering::Relaxed) {
        return bad(400, "이 plop 은 앱에서 껐다가 켜 주세요.");
    }
    again.asked.lock().get_or_insert_with(now);
    desk(app).ring();
    Ok(())
}

/// 다시 켜기를 기다리는 중인가. 이때는 새 일을 시작하지 않는다.
pub fn asked(app: &A) -> bool {
    app.of::<Again>().asked.lock().is_some()
}

/// 줄을 한 바퀴 돌 때마다: 다 끝났으면 다시 켜라고 알린다.
pub fn look(app: &A) {
    let again = app.of::<Again>();
    let Some(since) = *again.asked.lock() else { return };
    let waited = now() - since;
    let writing = waited < ANSWER && app.store.n("SELECT COUNT(*) FROM talk WHERE done=0", ()) > 0;
    if !writing && (desk(app).ids().is_empty() || waited > PATIENCE) {
        again.ready.notify_one();
    }
}

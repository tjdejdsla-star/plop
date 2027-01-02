//! 다시 켜기. 고친 본체를 넣은 뒤 부른다: 하던 일과 쓰던 답이 끝나면 저를 그 자리에서 새로 켠다.
//! 새 일은 잠깐만 세워 둔다. 하던 일이 길면 새 일도 시작하고, 끊어야 할 때는 이어 할 수 있는 것만 끊는다.
use super::desk::{checking, desk};
use crate::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

/// 하던 일이 곧 끝나기를 바라며 새 일을 세워 두는 때까지(초)
const STILL: f64 = 120.0;
/// 하던 일을 기다려 주는 때까지(초). 넘으면 끊고, 켜진 뒤에 하던 데서 이어 한다
const PATIENCE: f64 = 20.0 * 60.0;
/// 결과를 확인하는 중이면 더 기다려 주는 때까지(초). 확인은 끊기면 처음부터 다시 한다. 새 판을 넣는 명령이 기다리는 45분보다 짧아야 한다
const CHECKED: f64 = PATIENCE + 15.0 * 60.0;
/// 쓰던 답을 기다려 주는 때까지(초)
const ANSWER: f64 = 120.0;

#[derive(Default)]
struct Again {
    able: AtomicBool,
    asked: parking_lot::Mutex<Option<f64>>,
    /// 켜라고 알렸다. 이제 시작하는 일은 곧바로 끊긴다
    off: AtomicBool,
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

/// 다시 켜려고 새 일을 세워 두는 중인가.
pub fn holds(app: &A) -> bool {
    let again = app.of::<Again>();
    let asked = *again.asked.lock();
    again.off.load(Ordering::Relaxed) || asked.is_some_and(|since| now() - since < STILL)
}

/// 줄을 한 바퀴 돌 때마다: 켤 때가 됐으면 다시 켜라고 알린다.
pub fn look(app: &A) {
    let again = app.of::<Again>();
    let Some(since) = *again.asked.lock() else { return };
    let ids = desk(app).ids();
    let writing = app.store.n("SELECT COUNT(*) FROM talk WHERE done=0", ()) > 0;
    if due(now() - since, ids.is_empty(), ids.iter().any(|id| checking(app, *id)), writing) {
        again.off.store(true, Ordering::Relaxed);
        again.ready.notify_one();
    }
}

/// 부탁받고 waited 초가 지난 지금 켤까. idle 은 하던 일이 없다, checks 는 결과를 확인하는 중이다, writing 은 답을 쓰는 중이다.
fn due(waited: f64, idle: bool, checks: bool, writing: bool) -> bool {
    !(writing && waited < ANSWER) && (idle || waited > if checks { CHECKED } else { PATIENCE })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::desk::Seat;

    #[test]
    fn a_check_in_progress_is_not_cut_but_other_work_is_after_a_while() {
        assert!(due(1.0, true, false, false) && !due(1.0, true, false, true), "쓰던 답은 마저 쓴다");
        assert!(due(ANSWER, true, false, true) && !due(PATIENCE, false, false, false));
        assert!(due(PATIENCE + 1.0, false, false, false) && !due(PATIENCE + 1.0, false, true, false));
        assert!(due(CHECKED + 1.0, false, true, false) && CHECKED < 2700.0);
    }

    #[test]
    fn new_work_is_held_only_for_a_moment_and_again_once_the_restart_begins() {
        let app = &crate::engines::own_app();
        let again = app.of::<Again>();
        assert!(!holds(app));
        *again.asked.lock() = Some(now());
        assert!(desk(app).sit(1, Seat::default()));
        look(app);
        assert!(holds(app));
        *again.asked.lock() = Some(now() - STILL - 1.0);
        look(app);
        assert!(!holds(app), "하던 일이 길면 새 일도 시작한다");
        desk(app).leave(1);
        look(app);
        assert!(holds(app), "곧 꺼진다");
    }
}

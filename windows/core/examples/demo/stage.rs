//! 채워 둔 일 가운데 답을 기다리는 것은 뒤에 일하는 AI 가 없다. 답이 오면 그 일을 다시 줄에 세워, 이어서 하는 것이 정말 보이게 한다.
use plop_core::prelude::*;
use plop_core::work;
use std::collections::HashSet;
use std::time::Duration;

pub fn watch(app: &A, ko: bool) {
    let waiting = "SELECT a.id, a.job_id FROM asks a JOIN jobs j ON j.id=a.job_id WHERE a.status='pending' AND a.blocking=1 AND j.status='running'";
    let mut asks: HashSet<(i64, i64)> = app.store.q(waiting, []).iter().map(|r| (r.i("id"), r.i("job_id"))).collect();
    let app = app.clone();
    std::thread::spawn(move || {
        while !asks.is_empty() {
            std::thread::sleep(Duration::from_millis(300));
            asks.retain(|(ask, job)| match app.store.ask(*ask) {
                Some(a) if a.s("status") == "pending" => true,
                Some(a) => {
                    go_on(&app, *job, a.s("status"), ko);
                    false
                }
                None => false,
            });
        }
    });
}

fn go_on(app: &A, job: i64, said: &str, ko: bool) {
    let Some(j) = app.store.job(job).filter(|j| j.s("status") == "running") else { return };
    let text = match (said == "denied", ko) {
        (false, true) => "답을 받았어요. 이어서 해 주세요",
        (true, true) => "그 방법은 쓰지 않고 다른 방법으로 해 주세요",
        (false, false) => "Got the answer. Please go on",
        (true, false) => "Please do it another way",
    };
    app.store.requeue_followup(&j, text, None, json!({}));
    work::kick(app);
}

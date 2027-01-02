//! 허락을 기다리는 호출과 작업이 끝날 때 남은 카드 정리.
use super::{Row, A, EXPIRED, REFUSED, STEP};

/// 답이 난 카드 → AI 에게 줄 말.
fn answer(a: &Row) -> Result<(), String> {
    match a.s("status") {
        "allowed" => Ok(()),
        "expired" => Err(EXPIRED.into()),
        _ => Err(match a.s("note") {
            "" => REFUSED.into(),
            note => format!("{REFUSED} 사용자의 말: {note}"),
        }),
    }
}

/// 카드를 낸 뒤에 그 일이 끝났거나 멈췄는가(기다리는 쪽이 사라졌다).
fn over(job: &Row, ask: &Row) -> bool {
    match job.s("status") {
        "canceled" => true,
        "done" | "failed" => job.f("finished") > ask.f("created"),
        _ => false,
    }
}

/// 답이 날 때까지(또는 seconds 초) 기다린다. 물은 일이 이미 멈췄으면 카드를 거둔다.
pub fn poll(app: &A, ask: i64, seconds: f64) -> Option<Row> {
    let s = &app.store;
    let a = if seconds > 0.0 { s.wait_ask(ask, seconds) } else { s.ask(ask) }?;
    if a.s("status") == "pending" && a.b("blocking") && a.oi("job_id").and_then(|j| s.job(j)).is_some_and(|j| over(&j, &a)) {
        s.expire_ask(ask);
        return s.ask(ask);
    }
    Some(a)
}

/// 카드의 답을 기다린다. 일이 멈추면 카드를 거두고 끝낸다.
pub fn wait(app: &A, ask: i64) -> Result<(), String> {
    loop {
        match poll(app, ask, STEP) {
            Some(a) if a.s("status") == "pending" => {}
            Some(a) => return answer(&a),
            None => return Err(EXPIRED.into()),
        }
    }
}

/// 기한이 지난 카드를 닫고, 물은 일이 이미 멈춘 카드를 거둔다.
pub fn tick(app: &A) {
    app.store.expire_asks();
    for a in app.store.q("SELECT * FROM asks WHERE status='pending' AND blocking=1 AND job_id IS NOT NULL", []) {
        if app.store.job(a.i("job_id")).is_some_and(|j| over(&j, &a)) {
            app.store.expire_ask(a.i("id"));
        }
    }
}

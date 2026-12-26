//! 내 차례 카드. 홈, 내 차례, 스레드, 알림 어디서 보든 같은 카드 한 장이 나간다.
//!
//!   card    허용·고르기·올리기 카드 한 장 만들기      close   X 를 눌러 내 차례에서 빼기와 되돌리기
//!   hold    밖으로 보내는 허용은 5초 뒤에, 그사이 취소      missed  답이 없어 건너뛴 일과 다시 하기
//!
//! 무엇을 지금의 카드로 고를지는 threads/need 가, 허용할지 물을지는 permissions 가 정한다.
pub mod card;
pub mod close;
pub mod hold;
pub mod missed;

use crate::permissions::memory;
use crate::prelude::*;
use crate::threads;

/// 나중에 하기와 같은 뜻의 단추. 카드에 이것이 있으면 X 도 같은 일을 한다.
const NO: [&str; 3] = ["later", "skip", "drop"];

/// 물음 카드가 아닌 것(멈춘 일, 신호, 메모 …)에 한 줄(line)과 X(close)를 얹는다.
pub fn dress(mut need: Value, thread: i64) -> Value {
    let (kind, at) = (st(&need["kind"]).to_string(), st(&need["ref"]).to_string());
    if at.starts_with("ask:") && kind != "missed" {
        return need; // card 가 다 채웠다
    }
    if truthy(&need["note"]) && !truthy(&need["where"]) && !truthy(&need["line"]) {
        need["line"] = need["note"].clone();
    }
    let no = need["acts"].as_array().into_iter().flatten().find(|a| NO.contains(&st(&a["id"])) && truthy(&a["call"]));
    let call = no.filter(|_| kind != "merge").map(|a| a["call"].clone());
    if let Some(call) = call.or_else(|| close::call(thread, &at)) {
        need["close"] = call;
    }
    need
}

/// 카드를 미룰 수 있는 때: 단추에 적을 말과 서버가 읽을 말
const SNOOZE: [(&str, &str); 3] = [("내일 아침", "내일 아침 8시"), ("오늘 저녁", "오늘 저녁 7시"), ("다음 주 월요일", "다음 주 월요일 아침 8시")];

/// 카드에 미룰 때를 얹는다. 때가 지나면 스스로 지나가는 카드와, '나중에'가 따로 있는 메모는 그대로 둔다.
pub fn snooze(mut need: Value, thread: i64) -> Value {
    if need["kind"] == "memo" || truthy(&need["until"]) || truthy(&need["hold"]) {
        return need;
    }
    let mut seen = vec![];
    let mut options = vec![];
    for (label, until) in SNOOZE {
        let Some(at) = crate::schedule::when::read(until, now()).map(|w| w.next as i64).filter(|at| !seen.contains(at)) else { continue };
        seen.push(at);
        options.push(json!({"label": label, "until": until}));
    }
    need["later"] = json!({"path": format!("/threads/{thread}/later"), "options": options});
    need
}

/// 카드에 답했거나 닫은 스레드는 결과도 본 것이다. 내 차례에서 빠지자마자 새 결과로 다시 나오지 않게 한다.
pub fn looked(s: &Store, job: Option<i64>) {
    let Some(j) = job.and_then(|j| s.job(j)).filter(|j| ["done", "failed", "canceled"].contains(&j.s("status"))) else { return };
    let thread = [j.oi("parent"), Some(j.i("id"))].into_iter().flatten().find_map(|id| threads::of(s, "job", id));
    if let Some(t) = thread {
        threads::edit::seen(s, t);
        s.changed();
    }
}

/// 확인마다 카드 한 장과 제 스레드. 스레드가 없는 물음도, 한 스레드에 둘 이상인 물음도 같은 카드로 그린다.
fn state(app: &A, out: &mut Map<String, Value>) {
    let s = &app.store;
    for a in out.get_mut("asks").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(row) = s.ask(int(&a["id"])) else { continue };
        a["card"] = card::of(s, &row);
        if let Some(t) = row.oi("job_id").and_then(|j| thread_of(s, j)) {
            a["thread"] = json!(t);
        }
    }
}

/// 일이 든 스레드. 미션이면 나누기 앞의 일이 든 곳.
pub fn thread_of(s: &Store, job: i64) -> Option<i64> {
    threads::of(s, "job", job).or_else(|| s.job(job)?.oi("parent").and_then(|p| threads::of(s, "job", p)))
}

/// 방금 한 허용을 이번만으로 바꾸는 부름. 허용의 답이나 기다림(hold)에 실린다.
pub fn once_call(ask: i64) -> Value {
    json!({"path": format!("/ask/{ask}/once"), "body": {}})
}

fn once(app: &A, rq: &Rq) -> Res {
    if !memory::unlearn(&app.store, rq.n(0)) {
        return bad(409, "기억한 것이 없어요.");
    }
    Ok(json!({"ok": true, "say": "이번만 허용했어요"}).into())
}

fn undo(app: &A, rq: &Rq) -> Res {
    if !hold::drop(&app.store, rq.n(0)) {
        return bad(409, "벌써 보냈어요.");
    }
    Ok(json!({"ok": true, "say": "취소했어요"}).into())
}

fn again(app: &A, rq: &Rq) -> Res {
    if !missed::again(app, rq.n(0)) {
        return bad(409, "지금은 다시 할 수 없어요.");
    }
    Ok(json!({"ok": true, "say": "다시 하고 있어요"}).into())
}

pub const PIECE: Piece = Piece {
    name: "turncard",
    routes: |r| {
        r.post("/ask/{n}/undo", undo);
        r.post("/ask/{n}/once", once);
        r.post("/ask/{n}/again", again);
        close::routes(r);
    },
    state,
    start: |app| hold::forget(&app.store),
    every: 60,
    tick: crate::site::settle_held,
    ..Piece::NONE
};

#[cfg(test)]
mod tests;

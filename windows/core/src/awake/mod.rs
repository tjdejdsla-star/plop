//! 맡은 일이 도는 동안 PC 가 잠들지 않게 한다(server/awake.py). 화면은 꺼져도 둔다.
//!
//! 설정 awake = {"on": true, "always": false}. always 면 일이 없어도 늘(밖에서 아이폰으로 이을 때).
use crate::os;
use crate::prelude::*;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Held(AtomicBool);

/// 알아 둔 잠들 때까지의 시간과, 알아본 때
#[derive(Default)]
struct Sleeps(Mutex<(f64, Option<i64>)>);

fn on() -> bool {
    conf::get()["awake"]["on"] != json!(false)
}

fn always() -> bool {
    conf::get()["awake"]["always"] == json!(true)
}

/// 켜고 끄기. 실제로 붙드는 것은 다음 차례(tick)에 한다: 윈도우는 부른 스레드에 표시를 매달아 두기 때문이다.
pub fn set(on: Option<bool>, always: Option<bool>) -> Result<(), String> {
    let part: Map<String, Value> = [("on", on), ("always", always)].into_iter().filter_map(|(k, v)| Some((k.into(), json!(v?)))).collect();
    conf::patch("awake", Value::Object(part))
}

fn tick(app: &A) {
    let busy = always() || app.store.n("SELECT COUNT(*) FROM jobs WHERE status IN ('planning','running')", []) > 0;
    let want = busy && on();
    if app.of::<Held>().0.swap(want, Ordering::Relaxed) != want {
        os::keep_awake(want);
    }
}

/// 앱은 이것으로 이 컴퓨터에 닿지 않을 때 잠든 것인지 꺼진 것인지 가려 말한다.
pub fn power(app: &A) -> Value {
    const FRESH: f64 = 600.0;
    let sleeps = app.of::<Sleeps>();
    let mut known = sleeps.0.lock();
    if now() - known.0 > FRESH {
        *known = (now(), os::sleeps_after());
    }
    json!({"sleep_min": known.1, "awake_since": app.born, "holding": app.of::<Held>().0.load(Ordering::Relaxed)})
}

pub fn status(app: &A) -> Value {
    let power = power(app);
    json!({"on": on(), "always": always(), "holding": power["holding"], "available": true, "power": power})
}

fn save(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    let given = |k: &str| d.get(k).map(Value::as_bool);
    let (on, always) = (given("on"), given("always"));
    if (on, always) == (None, None) || on == Some(None) || always == Some(None) {
        return bad(400, "on·always 는 true 또는 false 여야 해요.");
    }
    set(on.flatten(), always.flatten()).map_err(|e| Bad::new(500, e))?;
    Ok(status(app).into())
}

pub const PIECE: Piece = Piece {
    name: "awake",
    routes: |r| {
        r.get("/awake", |app, _| Ok(status(app).into()));
        r.post("/awake", save);
    },
    every: 10,
    tick,
    ..Piece::NONE
};

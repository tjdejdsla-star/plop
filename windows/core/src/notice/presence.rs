//! 누가 지금 화면을 보고 있나(server/presence.py). 보고 있으면 폰으로 알림을 보내지 않는다. 메모리에만 둔다.
//! 화면과 앱이 보이는 동안 30초마다 기척을 보낸다.
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::{BTreeSet, HashMap};

pub const PIECE: Piece = Piece { name: "presence", routes, ..Piece::NONE };

/// 이 초 안에 온 기척만 보고 있는 것으로 친다.
const SEEN: f64 = 60.0;
const FORGET: f64 = 3600.0;
/// 이 PC 에서 도는 앱이 스스로 부르는 이름.
const HERE: [&str; 2] = ["mac", "pc"];

struct Look {
    at: f64,
    visible: bool,
    thread: Option<i64>,
    app: String,
}

#[derive(Default)]
struct Looks(Mutex<HashMap<String, Look>>);

fn off() -> bool {
    truthy(&conf::get()["presence"]["off"])
}

/// 보고 있나. away 는 이 PC 를 한동안 만지지 않았다는 뜻이고, 그러면 창만 열어 둔 이 PC 의 앱은 세지 않는다.
pub fn watching(app: &A, away: bool) -> bool {
    let edge = now() - SEEN;
    !off() && app.of::<Looks>().0.lock().values().any(|l| l.visible && l.at >= edge && !(away && HERE.contains(&l.app.as_str())))
}

/// 지금 화면에 띄워 둔 스레드들.
pub fn viewing(app: &A) -> BTreeSet<i64> {
    let edge = now() - SEEN;
    if off() {
        return BTreeSet::new();
    }
    app.of::<Looks>().0.lock().values().filter(|l| l.visible && l.at >= edge).filter_map(|l| l.thread).collect()
}

fn routes(r: &mut Router) {
    r.get("/presence", list);
    r.post("/presence", note);
}

fn list(app: &A, _: &Rq) -> Res {
    let mut all: Vec<(f64, Value)> = {
        let looks = app.of::<Looks>();
        let g = looks.0.lock();
        let row = |(k, l): (&String, &Look)| (l.at, json!({"device": k, "app": l.app, "visible": l.visible, "thread": l.thread, "ago": (now() - l.at) as i64}));
        g.iter().map(row).collect()
    };
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let devices: Vec<Value> = all.into_iter().map(|(_, v)| v).collect();
    Ok(json!({"devices": devices, "watching": watching(app, false), "threads": viewing(app)}).into())
}

fn note(app: &A, rq: &Rq) -> Res {
    let b = rq.json()?;
    if !truthy(&b["device"]) {
        return bad(400, "device 가 없어요");
    }
    let device = head(b["device"].as_str().unwrap_or(&b["device"].to_string()), 80);
    let look = Look {
        at: now(),
        visible: b["visible"].is_null() || truthy(&b["visible"]),
        thread: Some(int(&b["thread"])).filter(|n| *n > 0),
        app: head(st(&b["app"]), 20),
    };
    let before = viewing(app);
    {
        let looks = app.of::<Looks>();
        let mut g = looks.0.lock();
        g.insert(device, look);
        g.retain(|_, l| now() - l.at <= FORGET);
    }
    if viewing(app) != before {
        app.store.changed(); // 다른 기기가 그 스레드의 알림을 띄우지 않게
    }
    Ok(json!({"ok": true, "watching": watching(app, false)}).into())
}

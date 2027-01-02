//! Mac 에 뜬 허용 창을 알아채 폰에 알린다(server/macask_push.py 와 옛 Mac 도우미가 하던 일).
//!
//! 보는 것은 창을 띄운 프로그램의 이름과 자리뿐이다. 창 안의 글은 읽지 않고, 대신 누르지도 않는다.
//! 누르는 것은 사람이다: 폰의 화면 보기(macview)를 Mac 암호로 열어 그 자리를 손가락으로 누른다.
#[cfg(test)]
mod tests;

use crate::os::mac_displays::{self, Place};
use crate::os::mac_windows::{self, Window};
use crate::prelude::*;
use crate::{link, os};
use parking_lot::Mutex;
use std::ops::Range;

/// 시험과 연습에서는 적어 준 창만 본다. 진짜 화면을 살피지 않게
const MADE_UP: bool = cfg!(any(test, feature = "practice"));
/// 알림의 이름표. 같은 이름의 앞 알림을 바꾸고, 창이 닫히면 이 이름으로 거둔다
const NID: &str = "mac-ask";
/// 사람이 Mac 을 이만큼 만지지 않았으면 자리에 없는 것으로 보고 폰을 울린다. 앞에 있으면 창이 이미 보인다
const AWAY: f64 = 30.0;
/// 묻는 창의 너비와 높이. 이보다 작은 것은 표시, 큰 것은 물음이 아니다
const WIDE: Range<f64> = 180.0..1400.0;
const HIGH: Range<f64> = 70.0..1200.0;

/// 시스템이 물을 때 띄우는 창의 종류.
struct Kind {
    /// 창을 띄우는 프로그램
    owner: &'static str,
    /// 폰 앱과 정한 이름
    name: &'static str,
    /// 알림에 적을 말
    says: &'static str,
    /// 폰의 화면 보기에서 누를 수 있나
    can: bool,
}

const KINDS: [Kind; 5] = [
    Kind { owner: "UserNotificationCenter", name: "permission", says: "앱이 권한을 묻고 있어요", can: true },
    Kind { owner: "CoreServicesUIAgent", name: "app", says: "처음 여는 앱을 열어도 되는지 묻고 있어요", can: true },
    Kind { owner: "universalAccessAuthWarn", name: "control", says: "앱이 이 Mac 을 다루게 할지 묻고 있어요", can: true },
    Kind { owner: "SecurityAgent", name: "password", says: "Mac 암호를 묻고 있어요", can: false },
    Kind { owner: "coreautha", name: "touch", says: "Touch ID 나 암호를 묻고 있어요", can: false },
];

#[derive(Clone)]
struct Found {
    id: i64,
    kind: &'static Kind,
    /// 모니터를 모두 이은 네모에서 차지하는 자리(0~1): 왼쪽, 위, 너비, 높이
    at: [f64; 4],
}

impl Found {
    fn out(&self) -> Value {
        let [x, y, w, h] = self.at;
        json!({"id": self.id, "kind": self.kind.name, "x": x, "y": y, "w": w, "h": h})
    }
}

impl PartialEq for Found {
    fn eq(&self, other: &Found) -> bool {
        (self.id, self.at) == (other.id, other.at)
    }
}

#[derive(Default)]
struct Watch {
    now: Vec<Found>,
    /// 폰에 알린 창들
    told: Vec<i64>,
}

#[derive(Default)]
struct Asks(Mutex<Watch>);

fn on() -> bool {
    conf::get()["macask"]["on"] != false
}

// ---------------------------------------------------------------- 고르기
fn far(p: &Place) -> (f64, f64) {
    (p.x + p.width, p.y + p.height)
}

/// 조금 어긋난 것까지 안에 든 것으로 본다.
fn within(a: &Place, b: &Place) -> bool {
    a.x >= b.x - 2.0 && a.y >= b.y - 2.0 && far(a).0 <= far(b).0 + 2.0 && far(a).1 <= far(b).1 + 2.0
}

/// 모니터를 모두 품는 네모.
fn whole(displays: &[Place]) -> Option<Place> {
    displays.iter().copied().reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Place { x, y, width: far(&a).0.max(far(&b).0) - x, height: far(&a).1.max(far(&b).1) - y }
    })
}

/// 허용 창만 골라 앞에 있는 것부터. 화면 밖으로 잘린 것과, 같은 물음의 안쪽 틀은 뺀다.
fn find(windows: &[Window], displays: &[Place]) -> Vec<Found> {
    let Some(all) = whole(displays) else { return vec![] };
    let part = |v: f64, of: f64| (v / of * 1e5).round() / 1e5;
    let seat = |p: &Place| [part(p.x - all.x, all.width), part(p.y - all.y, all.height), part(p.width, all.width), part(p.height, all.height)];
    let is_whole = |p: &Place| WIDE.contains(&p.width) && HIGH.contains(&p.height) && displays.iter().any(|d| within(p, d));
    let asks: Vec<_> = windows.iter().filter(|w| is_whole(&w.place)).filter_map(|w| KINDS.iter().find(|k| k.owner == w.owner).map(|kind| (w, kind))).collect();
    let is_inner = |w: &Window| asks.iter().any(|(o, _)| o.id != w.id && within(&w.place, &o.place) && (o.place != w.place || o.id < w.id));
    asks.iter().filter(|(w, _)| !is_inner(w)).map(|(w, kind)| Found { id: w.id, kind, at: seat(&w.place) }).collect()
}

fn seen() -> Vec<Found> {
    if !MADE_UP {
        return find(&mac_windows::all(), &mac_displays::all());
    }
    let number = |v: &Value| v.as_f64().unwrap_or(0.0);
    let given = conf::get()["macask"]["windows"].as_array().cloned().unwrap_or_default();
    let window = |v: &Value| Window {
        id: int(&v["id"]),
        owner: st(&v["owner"]).into(),
        pid: 0,
        place: Place { x: number(&v["x"]), y: number(&v["y"]), width: number(&v["w"]), height: number(&v["h"]) },
    };
    find(&given.iter().map(window).collect::<Vec<_>>(), &[Place { x: 0.0, y: 0.0, width: 1920.0, height: 1200.0 }])
}

// ---------------------------------------------------------------- 살피기
/// 뜬 창을 살펴 달라졌으면 화면에 알리고, 자리를 비운 사람의 폰을 창마다 한 번 울린다.
fn look(app: &A, away: bool) {
    // 이어 둔 폰이 없으면 알릴 데가 없다
    let is_wanted = on() && (MADE_UP || link::of(app).is_some_and(|l| !l.listening().is_empty()));
    let new = if is_wanted { seen() } else { vec![] };
    let asks = app.of::<Asks>();
    let mut kept = asks.0.lock();
    // 막 뜬 창은 다음에 볼 때까지 그대로 있어야 알린다. 앞에 있는 사람이 바로 닫는 일이 많다
    let is_new = new.iter().any(|f| !kept.told.contains(&f.id) && kept.now.iter().any(|old| old.id == f.id));
    let is_changed = kept.now != new;
    let (ring, clear) = (away && is_new, !kept.told.is_empty() && new.is_empty());
    if ring || clear {
        kept.told = new.iter().map(|f| f.id).collect();
    }
    let first = new.first().cloned();
    kept.now = new;
    drop(kept);
    if is_changed {
        app.store.bus.dirty();
    }
    match first {
        Some(f) if ring => {
            let how = if f.kind.can { "눌러서 어떤 창인지 보고 답해 주세요" } else { "암호는 Mac 앞에서 넣어 주세요" };
            app.store.notify(
                "msg",
                "Mac 에 허용 창이 떴어요",
                &format!("{}. {how}", f.kind.says),
                json!({"level": 1, "agent": "mac", "nid": NID, "open": "ask"}),
            );
        }
        _ if clear => app.store.notify("clear", "", "", json!({"nids": [NID]})),
        _ => {}
    }
}

fn is_away() -> bool {
    os::idle().is_none_or(|s| s >= AWAY)
}

fn listed(app: &A) -> Vec<Value> {
    app.of::<Asks>().0.lock().now.iter().map(Found::out).collect()
}

// ---------------------------------------------------------------- 끼울 자리
fn now_open(app: &A, _: &Rq) -> Res {
    Ok(json!({"ok": true, "on": on(), "asks": listed(app)}).into())
}

/// {"on": …} 켜고 끄기. {"event": "new"|"gone"} 는 창을 함께 살피는 Mac 화면 도우미가 알려 오는 것이다.
/// 폰을 울리는 것은 살피기가 맡으므로 바로 한 번 살피기만 한다. 거절하면 도우미가 창이 닫힐 때까지 되풀이해 알린다.
fn set(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    if matches!(d["event"].as_str(), Some("new" | "gone")) {
        look(app, is_away());
        return Ok(json!({"ok": true, "sent": 0, "why": "plop 이 자동으로 확인해요"}).into());
    }
    let on = d["on"].as_bool().ok_or_else(|| Bad::new(400, "on 은 true 또는 false 여야 해요."))?;
    conf::patch("macask", json!({"on": on})).map_err(|e| Bad::new(500, e))?;
    look(app, false);
    ok()
}

pub const PIECE: Piece = Piece {
    name: "macask",
    routes: |r| {
        r.get("/internal/macask", now_open);
        r.post("/internal/macask", set);
    },
    state: |app, out| {
        out.insert("macask".into(), json!(listed(app)));
    },
    every: 3,
    tick: |app| look(app, is_away()),
    ..Piece::NONE
};

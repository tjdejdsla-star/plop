//! 켜고 끄기(server/controls.py): 설정(config.json 의 controls)에 적어 둔 프로그램을 보고, 켜고, 끈다.
//! 무엇을 실행할지는 이 PC 의 설정 파일만 정한다. 화면이나 폰은 이름(id, action)만 고른다.
//!
//!   {"id": "lmstudio", "label": "LM Studio", "check": {"http": "http://127.0.0.1:1234/v1/models"},
//!    "actions": {"start": {"label": "켜기", "steps": [["~/.lmstudio/bin/lms.exe", "server", "start"]], "expect": "on"},
//!                "stop":  {"label": "끄기", "steps": [["~/.lmstudio/bin/lms.exe", "server", "stop"]], "expect": "off", "confirm": true}}}
//!
//! check 는 하나만: http(200 이면 켜짐), port(열려 있으면), process(그 글이 든 이름의 프로그램이 돌면), command(끝난 코드가 0 이면).
//! "detach": true 인 동작은 띄워 놓고 기다리지 않는다(계속 도는 프로그램).
mod run;
mod watch;

use crate::prelude::*;
use crate::{os, outside};
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::process::Command;
use std::time::{Duration, Instant};

pub const PIECE: Piece = Piece { name: "controls", routes, start: watch::load, every: 60, tick: watch::tick, ..Piece::NONE };

/// 화면이 자주 물어도 이 안에서는 다시 두드리지 않는다.
const FRESH: Duration = Duration::from_secs(10);

/// 하나의 형편.
#[derive(Default)]
struct Doing {
    busy: Option<String>,
    last: Value,
    seen: Option<(Instant, &'static str)>,
}

#[derive(Default)]
struct Panel {
    doing: Mutex<HashMap<String, Doing>>,
    /// 꺼지면 알리기로 한 것
    watched: Mutex<BTreeMap<String, watch::Watch>>,
}

fn items() -> Vec<Value> {
    let fits = |id: &str| (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    conf::get()["controls"].as_array().into_iter().flatten().filter(|c| fits(st(&c["id"]))).cloned().collect()
}

fn find(id: &str) -> Option<Value> {
    items().into_iter().find(|c| c["id"] == id)
}

fn label(c: &Value) -> &str {
    c["label"].as_str().filter(|l| !l.is_empty()).unwrap_or(st(&c["id"]))
}

/// 적어 둔 명령. 셸을 거치지 않는다.
fn command(step: &Value) -> Option<Command> {
    let mut words = step
        .as_array()?
        .iter()
        .map(|w| w.as_str().map_or_else(|| w.to_string(), |w| if w.starts_with('~') { conf::expand(w).to_string_lossy().into_owned() } else { w.into() }));
    let mut cmd = Command::new(words.next()?);
    cmd.args(words);
    Some(cmd)
}

/// "on" · "off" · "unknown"
fn check(how: &Value) -> &'static str {
    let on = if let Some(url) = how["http"].as_str() {
        outside::agent(3, Duration::from_millis(2500)).get(url).call().is_ok_and(|r| r.status() == 200)
    } else if let Some(port) = how["port"].as_u64().and_then(|p| u16::try_from(p).ok()) {
        let at = (how["host"].as_str().unwrap_or("127.0.0.1"), port);
        std::net::ToSocketAddrs::to_socket_addrs(&at)
            .is_ok_and(|mut all| all.any(|a| std::net::TcpStream::connect_timeout(&a, Duration::from_millis(1500)).is_ok()))
    } else if let Some(name) = how["process"].as_str().map(str::to_lowercase).filter(|n| !n.is_empty()) {
        os::processes().iter().any(|p| p.pid != std::process::id() && p.name.to_lowercase().contains(&name))
    } else if let Some(mut cmd) = command(&how["command"]) {
        os::proc::output(&mut cmd, None, Duration::from_secs(15)).is_ok_and(|o| o.ok())
    } else {
        return "unknown";
    };
    if on {
        "on"
    } else {
        "off"
    }
}

fn status(panel: &Panel, c: &Value, fresh: bool) -> &'static str {
    let id = st(&c["id"]);
    let kept = panel.doing.lock().get(id).and_then(|d| d.seen).filter(|(at, _)| !fresh && at.elapsed() < FRESH);
    if let Some((_, state)) = kept {
        return state;
    }
    let state = check(&c["check"]);
    panel.doing.lock().entry(id.into()).or_default().seen = Some((Instant::now(), state));
    state
}

/// 화면에 보일 목록.
pub fn listing(app: &A, fresh: bool) -> Vec<Value> {
    let panel = app.of::<Panel>();
    let one = |c: Value| {
        let id = st(&c["id"]);
        let actions: Vec<Value> = c["actions"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, a)| a.is_object())
            .map(|(k, a)| json!({"id": k, "label": a["label"].as_str().unwrap_or(k), "confirm": truthy(&a["confirm"])}))
            .collect();
        let mut d = json!({"id": id, "label": label(&c), "state": status(&panel, &c, fresh), "actions": actions});
        if truthy(&c["note"]) {
            d["note"] = c["note"].clone();
        }
        if let Some(now) = panel.doing.lock().get(id) {
            if let Some(busy) = &now.busy {
                d["busy"] = json!(busy);
            }
            if !now.last.is_null() {
                d["last"] = now.last.clone();
            }
        }
        if let Some(w) = panel.watched.lock().get(id) {
            d["watch"] = json!(true);
            d["watch_do"] = json!(watch::way(&app.store, id));
            if let Some(at) = w.down() {
                d["down_since"] = json!(hm(at));
            }
        }
        d
    };
    items().into_iter().map(one).collect()
}

/// 바뀌었다고 화면에 알린다.
fn told(app: &A, fresh: bool) {
    app.store.emit("controls", json!({"controls": listing(app, fresh)}));
    app.store.changed();
}

fn routes(r: &mut Router) {
    r.get("/controls", |app, rq| {
        let disk = os::disk(&conf::data()).map(|(free, total)| {
            let gb = |b: u64| b as f64 / 1e9;
            json!({"total_gb": gb(total).round(), "free_gb": (gb(free) * 10.0).round() / 10.0, "used_pct": ((total - free.min(total)) as f64 * 100.0 / total.max(1) as f64).round()})
        });
        Ok(json!({"controls": listing(app, rq.q("fresh").is_some()), "storage": {"disk": disk}}).into())
    });
    r.post("/controls/{s}/watch", watch::set);
    r.post("/controls/{s}/{s}", run::start);
}

#[cfg(test)]
mod tests;

//! 화면에 보일 예약(server/schedule.py public).
use super::row::Booked;
use super::when::say;
use super::{event, history};
use crate::prelude::*;

fn iso(at: f64) -> String {
    fmt("%Y-%m-%dT%H:%M", at)
}

pub fn card(s: &Store, b: &Booked) -> Value {
    let at = now();
    let said = b.event().filter(|_| b.next.is_some()).map_or_else(|| b.say(at), |e| event::say(e, at));
    let mut d = json!({
        "id": b.id, "text": b.text, "title": crate::rules::tidy(&b.text), "kind": b.kind, "say": said,
        "repeat": b.rule.repeats(), "status": b.status, "runs": b.runs, "rule": rule(b),
    });
    if let Some(e) = b.event() {
        d["event"] = json!(e);
        d["title"] = json!(e.title);
    }
    if let Some(next) = b.next.filter(|_| b.live()) {
        d["next"] = json!(iso(next));
        d["next_say"] = json!(say::time(next, at));
    }
    if let Some(last) = b.last {
        d["last"] = json!({"at": iso(last)});
        if !b.note.is_empty() {
            d["last"]["note"] = json!(b.note);
        }
    }
    if let Some(ai) = &b.want {
        d["engine"] = json!(ai);
    }
    if let Some(t) = b.more.until {
        d["until_say"] = json!(format!("{}까지", say::time(t, at)));
    }
    if b.checks.any() {
        d["checks"] = json!(b.checks);
    }
    if b.quiet {
        d["quiet"] = json!(true);
    }
    d["project"] = json!(b.project);
    for (k, v) in history::health(s, b.id) {
        d[k] = v;
    }
    if b.note.contains("건너") {
        d["skipped"] = json!(b.note);
    }
    history::more(b, &mut d);
    d
}

/// 화면이 때를 고칠 때 쓰는 칸만.
fn rule(b: &Booked) -> Value {
    let mut v = json!(b.rule);
    if let Some(m) = v.as_object_mut() {
        m.retain(|k, _| !matches!(k.as_str(), "anchor" | "tz_say" | "event"));
    }
    v
}

//! 기억을 하나씩 읽고 고치는 주소(server/aboutme.py, server.py r_me). 한 장을 통째로 고치는 것은 pages 다.
use super::book::{self, Item, Put};
use super::words::{clean, kind, refuse, KINDS};
use super::Memory;
use crate::prelude::*;

const NO_ITEM: &str = "그런 기억은 없어요.";

pub(super) fn routes(r: &mut Router) {
    r.get("/me", |app, _| Ok(list(app).into()));
    r.post("/me", add);
    r.post("/me/forget", forget_all);
    r.post("/me/undo", |app, _| {
        let back = book::change(app, |b| (b.undo("forget"), true));
        Ok(json!({"ok": true, "back": shown(&back)}).into())
    });
    r.post("/me/settings", settings);
    r.post("/me/maybe/{n}", decide);
    r.post("/me/{n}", edit);
    r.post("/me/{n}/forget", |app, rq| {
        let gone = book::change(app, |b| (b.forget(|i| i.id == rq.n(0)), true));
        if gone.is_empty() {
            return bad(404, NO_ITEM);
        }
        Ok(json!({"ok": true, "gone": shown(&gone)}).into())
    });
}

fn label(kind: &str) -> &'static str {
    KINDS.iter().find(|(id, _)| *id == kind).map_or("그 밖", |(_, name)| name)
}

fn show(it: &Item) -> Value {
    let from = match it.src.as_str() {
        "noticed" => "대화에서 알아챔",
        "screen" => "설정에서 적음",
        "sheet" => "한 장에서 고침",
        _ => "직접 말함",
    };
    let mut v = json!({"id": it.id, "text": it.text, "kind": it.kind, "kind_label": label(&it.kind), "src": it.src, "src_label": from, "day": day(it.at)});
    if it.pin {
        v["pin"] = json!(true);
    }
    if let Some(last) = it.last {
        v["last_day"] = json!(day(last));
    }
    v
}

fn shown(items: &[Item]) -> Vec<Value> {
    items.iter().map(show).collect()
}

/// 고정한 것부터, 그다음 새것부터.
fn list(app: &A) -> Value {
    let (mut b, rules) = (book::read(app), book::rules());
    b.items.sort_by(|x, y| (y.pin, y.at).partial_cmp(&(x.pin, x.at)).unwrap_or(std::cmp::Ordering::Equal));
    json!({
        "on": rules.on, "learn": rules.learn, "max": rules.most, "items": shown(&b.items),
        "maybe": b.maybe.iter().map(|m| json!({"id": m.id, "text": m.text})).collect::<Vec<_>>(),
        "undo": b.trash.iter().filter(|i| i.by.as_deref() == Some("forget")).count(),
        "kinds": KINDS.iter().map(|(id, name)| json!({"id": id, "label": name})).collect::<Vec<_>>(),
        "sheet": {"id": "me", "skipped": b.sheet_skipped},
    })
}

/// 적어 본 결과를 화면의 말로.
fn told(put: Put) -> Res {
    Ok(match put {
        Put::New(it) => json!({"ok": true, "item": show(&it)}),
        Put::Same(it) => json!({"ok": true, "same": true, "item": show(&it)}),
        Put::Changed(it, old) => json!({"ok": true, "item": show(&it), "replaced": show(&old)}),
        Put::No(why) => return bad(400, why),
    }
    .into())
}

/// 사람이 고른 칸. 모르는 이름이면 낱말로 짐작한 칸을 둔다.
fn chosen(d: &Value) -> Option<&'static str> {
    KINDS.iter().find(|(id, _)| d["kind"] == *id).map(|(id, _)| *id)
}

fn add(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let Some(text) = d["text"].as_str() else { return bad(400, "기억할 말(text)이 필요해요.") };
    let most = book::rules().most;
    told(book::change(app, |b| {
        let mut put = b.put(text, "screen", None, most);
        if let (Some(kind), Put::New(it) | Put::Changed(it, _)) = (chosen(&d), &mut put) {
            it.kind = kind.into();
            b.items.iter_mut().filter(|i| i.id == it.id).for_each(|i| i.kind = kind.into());
        }
        (put, true)
    }))
}

fn edit(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let text = d["text"].as_str().map(clean);
    if let Some(why) = text.as_deref().and_then(refuse) {
        return bad(400, why);
    }
    let done = book::change(app, |b| {
        let Some(it) = b.items.iter_mut().find(|i| i.id == rq.n(0)) else { return (None, false) };
        if let Some(t) = text {
            (it.kind, it.text) = (kind(&t).into(), t);
        }
        if let Some(k) = chosen(&d) {
            it.kind = k.into();
        }
        it.pin = d["pin"].as_bool().unwrap_or(it.pin);
        (Some(show(it)), true)
    });
    match done {
        Some(it) => Ok(json!({"ok": true, "item": it}).into()),
        None => bad(404, NO_ITEM),
    }
}

fn forget_all(app: &A, rq: &Rq) -> Res {
    if rq.json()?["all"] != true {
        return bad(400, "all:true 가 필요해요. 하나만 지우려면 /me/번호/forget 으로 보내요.");
    }
    let gone = book::change(app, |b| (b.forget(|_| true), true));
    Ok(json!({"ok": true, "gone": shown(&gone)}).into())
}

/// 대화에서 알아챈 말을 적을지 답한다.
fn decide(app: &A, rq: &Rq) -> Res {
    let Some(keep) = rq.json()?["keep"].as_bool() else { return bad(400, "keep 은 true 또는 false 여야 해요.") };
    let most = book::rules().most;
    let put = book::change(app, |b| {
        let Some(at) = b.maybe.iter().position(|m| m.id == rq.n(0)) else { return (None, false) };
        let text = b.maybe.remove(at).text;
        (Some(keep.then(|| b.put(&text, "noticed", None, most))), true)
    });
    match put {
        None => bad(404, "그런 물음은 없어요."),
        Some(None) => Ok(json!({"ok": true, "dropped": true}).into()),
        Some(Some(put)) => told(put),
    }
}

fn settings(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    let mut part = Map::new();
    if let Some(on) = d.get("on") {
        if !on.is_boolean() {
            return bad(400, "on 은 true 또는 false 여야 해요.");
        }
        part.insert("on".into(), on.clone());
    }
    if let Some(learn) = d.get("learn") {
        if !["auto", "ask", "off"].iter().any(|l| learn == l) {
            return bad(400, "learn 은 auto, ask, off 가운데 하나여야 해요.");
        }
        part.insert("learn".into(), learn.clone());
    }
    conf::patch("me", Value::Object(part)).map_err(|e| Bad::new(500, e))?;
    *app.of::<Memory>().hint.lock() = None;
    app.store.changed();
    Ok(list(app).into())
}

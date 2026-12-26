//! 다시 할 일: 한도 때문에 원래 맡을 AI 대신 다른 AI 가 끝냈고 결과가 그만 못할 것 같은 일의 목록.
//! 저절로 다시 하지는 않는다. 이미 받아 쓴 결과를 덮거나 한도를 말없이 쓰지 않게, 풀렸다고 알리고 사람이 고른다.
use super::{clock, held, name};
use crate::engines::{self, E};
use crate::prelude::*;
use crate::route::{self, words, Want};
use crate::store::Finish;
use crate::work;
use parking_lot::Mutex;

const KEY: &str = "redo";
const KEEP: f64 = 14.0 * 86400.0;
const MOST: usize = 30;

/// 읽고 고쳐 쓰는 사이에 다른 일의 것이 끼지 않게.
#[derive(Default)]
struct Writing(Mutex<()>);

fn load(s: &Store) -> Vec<Value> {
    let edge = now() - KEEP;
    let all: Vec<Value> = s.get(KEY).as_array().into_iter().flatten().filter(|e| num(&e["at"]) >= edge).cloned().collect();
    let over = all.len().saturating_sub(MOST);
    all.into_iter().skip(over).collect()
}

fn change(app: &A, f: impl FnOnce(&mut Vec<Value>)) {
    let writing = app.of::<Writing>();
    let _one = writing.0.lock();
    let mut all = load(&app.store);
    let was = all.clone();
    f(&mut all);
    if all != was {
        app.store.set(KEY, json!(all));
        app.store.changed();
    }
}

fn drop_one(app: &A, id: i64) {
    change(app, |all| all.retain(|e| e["id"] != id));
}

/// 원래 맡을 AI 가 아직 한도에 걸려 있으면 풀리는 때. 이제 없는 AI 면 바깥의 None.
fn waits(app: &A, e: &Value) -> Option<Option<f64>> {
    engines::get(st(&e["engine"])).map(|ai| held(app, &ai, st(&e["model"])))
}

/// 새것부터.
pub fn listing(app: &A) -> Vec<Value> {
    let row = |e: Value| {
        let back = waits(app, &e)?;
        let mut d = json!({"id": e["id"], "title": e["title"], "did": e["did"], "want": e["label"], "ready": back.is_none()});
        if let Some(at) = back {
            d["when"] = json!(clock(at));
        }
        Some(d)
    };
    load(&app.store).into_iter().rev().filter_map(row).collect()
}

/// 일이 끝났을 때: 한도만 아니면 더 잘할 AI 가 맡았을 일이면 목록에 올린다.
pub fn finished(app: &A, j: &Row, _: &Finish) {
    let (engine, model) = (j.s("engine"), j.s("model"));
    let own = !engine.is_empty() && !["quick", "review", "project"].contains(&j.s("kind")) && !work::finish::on(j); // 완주는 다른 AI 들이 직접 해 봤다
                                                                                                                    // 한도에 걸린 것이 하나도 없으면(거의 늘 그렇다) 더 볼 것이 없다
    if !own || !engines::all().iter().any(|e| held(app, e, "").is_some() || !engines::resting_models(app, e.name()).is_empty()) {
        return;
    }
    let Some(did) = engines::get(engine) else { return };
    let Some((ideal, wanted)) = route::better(app, &Want::of_job(app, j), (&did, model)) else { return };
    if held(app, &ideal, &wanted).is_some() {
        put(app, j, (&did, model), (&ideal, &wanted));
    }
}

fn put(app: &A, j: &Row, did: (&E, &str), ideal: (&E, &str)) {
    let (id, label, by) = (j.i("id"), name(ideal.0, ideal.1), name(did.0, did.1));
    let e = json!({"id": id, "title": head(j.s("title"), 80), "did": by, "engine": ideal.0.name(), "model": ideal.1, "label": label, "at": now()});
    change(app, |all| {
        all.retain(|e| e["id"] != id);
        all.push(e);
    });
    app.store.note_quiet(id, &format!("{label} 한도 때문에 {} 대신 했어요. 한도가 풀리면 다시 할 수 있게 '다시 할 일'에 올렸어요.", words::ga(&by)));
}

/// 화면의 '다시 하기'(go)와 '두기'(drop).
pub fn answer(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    match st(&rq.json()?["act"]) {
        "drop" => {}
        "go" => go(app, id)?,
        _ => return bad(400, "act 는 go(다시 하기) 또는 drop(그대로 두기) 이어야 해요."),
    }
    drop_one(app, id);
    Ok(json!({"ok": true, "redo": listing(app)}).into())
}

/// 원래 맡을 AI 로 다시 줄에 세운다(끝난 일 다시 하기와 같은 길).
fn go(app: &A, id: i64) -> Result<(), Bad> {
    let Some(e) = load(&app.store).into_iter().find(|e| e["id"] == id) else { return bad(404, "다시 할 일 목록에 없는 일이에요.") };
    let Some(j) = app.store.job(id) else {
        drop_one(app, id);
        return bad(404, "그 일을 찾지 못했어요.");
    };
    work::configure(app, id, &json!({"engine": e["engine"], "model": e["model"], "effort": j.s("effort"), "rerun": true}))
        .map_err(|(code, why)| Bad::new(code, why))
}

/// 한도가 풀린 것을 대화에 한 번 알린다.
pub fn tick(app: &A) {
    let ready = |e: &Value| !truthy(&e["told"]) && waits(app, e) == Some(None);
    let fresh: Vec<Value> = load(&app.store).into_iter().filter(ready).collect();
    if fresh.is_empty() {
        return;
    }
    change(app, |all| all.iter_mut().filter(|e| fresh.iter().any(|f| f["id"] == e["id"])).for_each(|e| e["told"] = json!(true)));
    let mut names: Vec<&str> = fresh.iter().map(|e| st(&e["label"])).collect();
    names.sort_unstable();
    names.dedup();
    let titles: Vec<String> = fresh.iter().take(5).map(|e| format!("· {}", st(&e["title"]))).collect();
    let text = format!(
        "{} 한도가 풀렸어요. 그동안 다른 AI 가 대신 한 일 {}개를 다시 할 수 있어요.\n{}\n사용량 화면의 '다시 할 일'에서 고르면 돼요.",
        names.join(", "),
        fresh.len(),
        titles.join("\n")
    );
    app.store.add_talk("hub", &text, true, Value::Null);
}

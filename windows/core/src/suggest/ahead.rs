//! 미리 대어 보기: 찾아온 자료를 조용히 하나씩 읽고 내 일에 대어 보아(fit), 화면을 열었을 때 이미 구체적인 이야기가 채워져 있게 한다. 알리지 않는다.
use super::shelf::{status, Shelf, FRESH};
use super::{busy, fit, Now, DAY};
use crate::memo;
use crate::prelude::*;

/// 자료 하나에 해 보는 수
const TRIES: i64 = 3;
/// 못 했으면 이만큼 뒤에 다시
const AGAIN: f64 = 3.0 * 3600.0;
/// 나란히 읽는 수
const TOGETHER: usize = 2;
/// 하루에 읽는 수. 쌓여 있던 것을 한꺼번에 읽어 한도를 쓰지 않게
const PER_DAY: usize = 12;

/// 읽어 둘 것이 있으면 뒤에서 읽는다.
pub fn poke(app: &A) {
    if busy(app) || app.of::<Now>().fitting.is_locked() || next(&app.store).is_empty() {
        return;
    }
    let app = app.clone();
    App::thread("자료 대어 보기", move || crate::pieces::safely("suggest", "자료 대어 보기", || work(&app)));
}

/// 읽을 것이 없을 때까지 읽는다. 이미 읽는 중이면 그대로 둔다.
pub fn work(app: &A) {
    let now = app.of::<Now>();
    let Some(_one) = now.fitting.try_lock() else { return };
    loop {
        let some = next(&app.store);
        if some.is_empty() || app.closing() || !super::enabled(&app.store) {
            break;
        }
        std::thread::scope(|t| some.iter().for_each(|i| drop(t.spawn(|| one(app, i)))));
    }
}

fn one(app: &A, i: &Value) {
    tried(&app.store, i); // 읽다가 꺼져도 쉬지 않고 되풀이하지 않게 먼저 적는다
    match fit::look(app, i) {
        Ok(d) => put(&app.store, i, &d),
        Err(why) => note!("자료를 미리 대어 보지 못했어요: {why}"),
    }
}

/// 아직 대어 보지 않은 것. 저장한 자료 중 할 일이 비어 있는 것부터, 같은 조건에서는 최신순.
pub fn next(s: &Store) -> Vec<Value> {
    let shelf = Shelf::read(s);
    let today = shelf.items().iter().filter(|i| now() - num(&i["tried_at"]) < DAY).count();
    let raw = |i: &&Value| {
        ["new", "kept"].contains(&status(i)) && truthy(&i["url"]) && !truthy(&i["fit_at"]) && !truthy(&i["applied"]) && now() - num(&i["at"]) <= FRESH
    };
    let due = |i: &&Value| int(&i["tried"]) == 0 || (int(&i["tried"]) < TRIES && now() - num(&i["tried_at"]) > AGAIN);
    let waiting = shelf.items().iter().rev().filter(raw).filter(due);
    let needs_step = |i: &Value| status(i) == "kept" && st(&i["apply"]).trim().is_empty();
    waiting.clone().filter(|i| needs_step(i)).chain(waiting.filter(|i| !needs_step(i))).take(TOGETHER.min(PER_DAY.saturating_sub(today))).cloned().collect()
}

/// 대어 본 것을 채운다. 저장해 둔 것이면 그 메모에도.
pub fn put(s: &Store, was: &Value, d: &Value) {
    let item = Shelf::change(s, |shelf| {
        let i = shelf.item(int(&was["id"]))?;
        if !truthy(&i["name"]) {
            i["name"] = i["title"].clone();
        }
        if !truthy(&i["fit_at"]) {
            i["first"] = json!({"title": i["title"], "why": i["why"]});
        }
        // 맡길 일이 없다고 본 것이면 찾을 때 적은 것도 거둔다
        for (k, v) in d.as_object().into_iter().flatten() {
            i[k] = v.clone();
        }
        i["fit_at"] = json!(now());
        Some(i.clone())
    });
    if let Some(i) = item {
        memo::fill(s, &i, st(&was["title"]));
    }
}

pub fn tried(s: &Store, i: &Value) {
    Shelf::change(s, |shelf| {
        if let Some(i) = shelf.item(int(&i["id"])) {
            i["tried"] = json!(int(&i["tried"]) + 1);
            i["tried_at"] = json!(now());
        }
    });
}

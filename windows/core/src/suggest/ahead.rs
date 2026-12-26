//! 미리 읽기: 찾을 때 내용을 적어 오지 못한 자료를 조용히 하나씩 열어 읽고, 내용과 핵심을 채워 둔다. 화면을 열었을 때 이미 채워져 있게. 알리지 않는다.
use super::shelf::{status, Shelf, FRESH};
use super::{busy, conf, more, Now};
use crate::memo;
use crate::prelude::*;

/// 자료 하나에 해 보는 수
const TRIES: i64 = 3;
/// 못 읽었으면 이만큼 뒤에 다시
const AGAIN: f64 = 3.0 * 3600.0;
const ASK: &str = "이 자료는 무엇이고, 어떻게 되는 것인가요? 추천한 까닭이 자료와 다르면 그 말은 하지 말고 why 를 맞게 고쳐 적어 주세요. \
points 는 사람이 가장 먼저 궁금해할 것부터 셋이에요. 답 JSON 에 칸을 넷 더해 주세요. \
\"title\": 무엇인지 바로 알 수 있는 쉬운 제목(18자 안), \"one\": 가장 중요한 한 가지 한 문장(42자 안, 제목이나 points 의 말을 되풀이하지 않기), \
\"gets\": \"{apply}\"를 맡기면 받게 되는 것 한 문장(30자 안, …을 만들어 드려요처럼. 맡길 일이 비었으면 빈 칸), \"more\": 이어서 궁금해할 물음(18자 안) 둘.";

/// 읽어 둘 것이 있으면 뒤에서 하나씩 읽는다. 먼저 찾아오기를 껐으면 읽지 않는다.
pub fn poke(app: &A) {
    if !conf(&app.store).on || busy(app) || next(&app.store).is_none() {
        return;
    }
    let now = app.of::<Now>();
    if std::mem::replace(&mut *now.reading.lock(), true) {
        return;
    }
    let app = app.clone();
    App::thread("자료 미리 읽기", move || {
        crate::pieces::safely("suggest", "자료 미리 읽기", || {
            while let Some(i) = next(&app.store) {
                match more::read(&app, &i, &ASK.replace("{apply}", st(&i["apply"]))) {
                    Ok(d) => put(&app.store, &i, &d),
                    Err(why) => {
                        note!("자료를 미리 읽지 못했어요: {why}");
                        miss(&app.store, &i);
                    }
                }
            }
        });
        *now.reading.lock() = false;
    });
}

/// 아직 내용이 비어 있는, 가장 새로 찾은 것.
pub fn next(s: &Store) -> Option<Value> {
    let empty = |i: &&Value| ["new", "kept"].contains(&status(i)) && truthy(&i["url"]) && !truthy(&i["sum"]) && now() - num(&i["at"]) <= FRESH;
    let due = |i: &&Value| int(&i["tried"]) == 0 || (int(&i["tried"]) < TRIES && now() - num(&i["tried_at"]) > AGAIN);
    Shelf::read(s).items().iter().rev().filter(empty).find(due).cloned()
}

/// 읽은 것을 채운다. 저장해 둔 것이면 그 메모에도.
pub fn put(s: &Store, was: &Value, d: &Value) {
    let item = Shelf::change(s, |shelf| {
        let i = shelf.item(int(&was["id"]))?;
        // 예전 자료는 까닭을 한 줄로 보인다. 까닭만 새로 적었으면 그 한 줄은 그대로 있게
        if !truthy(&i["one"]) {
            i["one"] = i["why"].clone();
        }
        if truthy(&d["title"]) && !truthy(&i["name"]) {
            i["name"] = i["title"].clone();
        }
        for k in ["title", "one", "sum", "points", "why", "gets", "more"] {
            if truthy(&d[k]) {
                i[k] = d[k].clone();
            }
        }
        Some(i.clone())
    });
    if let Some(i) = item {
        memo::fill(s, &i, st(&was["title"]));
    }
}

pub fn miss(s: &Store, i: &Value) {
    Shelf::change(s, |shelf| {
        if let Some(i) = shelf.item(int(&i["id"])) {
            i["tried"] = json!(int(&i["tried"]) + 1);
            i["tried_at"] = json!(now());
        }
    });
}

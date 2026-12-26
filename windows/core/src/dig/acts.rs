//! 손짓 하나를 자료의 임자에게 나눠 준다. 담은 자료는 찾아 온 것(s)과 메모(m) 양쪽에 있어 버리기와 복구는 둘을 함께 옮긴다.
use super::art;
use crate::memo::{self, State};
use crate::prelude::*;
use crate::suggest::{self, shelf};
use crate::talk;

const GONE: &str = "그 자료는 이제 없어요.";

enum Key {
    Found(i64),
    Memo(i64),
}

fn key(k: &str) -> Result<Key, Bad> {
    let id = |t: &str| t.parse().ok();
    let found = k.strip_prefix('s').and_then(id).map(Key::Found);
    found.or_else(|| k.strip_prefix('m').and_then(id).map(Key::Memo)).ok_or(Bad::new(404, GONE))
}

pub fn act(app: &A, k: &str, what: &str, d: &Value) -> Result<Value, Bad> {
    let mut out = match key(k)? {
        Key::Found(id) => found(app, id, what, d)?,
        Key::Memo(id) => of_memo(app, id, what, d)?,
    };
    if what == "open" {
        art::wish(app, k);
    }
    app.store.changed();
    out["ok"] = json!(true);
    Ok(out)
}

fn say(words: &str) -> Result<Value, Bad> {
    Ok(json!({"say": words}))
}

fn item(s: &Store, id: i64) -> Result<Value, Bad> {
    shelf::Shelf::read(s).item(id).cloned().ok_or(Bad::new(404, GONE))
}

// ---------------------------------------------------------------- 찾아 온 것
fn found(app: &A, id: i64, what: &str, d: &Value) -> Result<Value, Bad> {
    let (s, i) = (&app.store, item(&app.store, id)?);
    match what {
        "open" => drop(shelf::act(s, id, "open")),
        "keep" => {
            kept(s, id)?;
            return say("담아 뒀어요");
        }
        "unkeep" => {
            memo::acts::forget(s, st(&i["key"]));
            shelf::act(s, id, "unkeep");
            return say("담기를 취소했어요");
        }
        "drop" => {
            if let Some(m) = memo_at(s, st(&i["key"])).filter(|_| shelf::status(&i) == "kept") {
                memo::bin::delete(app, m)?;
            }
            shelf::throw(s, id);
            return say("버렸어요");
        }
        "back" => return rescue(app, id),
        "more" => return say(suggest::dig(app, id, st(&d["q"])).ok_or(Bad::new(404, GONE))?),
        "do" if talk::nobody(app) => return bad(409, "일을 맡을 AI 가 아직 없어요. 설정의 AI 연결에서 이어 주세요."),
        _ => return of_memo(app, kept(s, id)?, what, d),
    }
    Ok(json!({}))
}

/// 담고 그 메모의 번호를 준다. 이미 담았으면 번호만.
fn kept(s: &Store, id: i64) -> Result<i64, Bad> {
    let i = item(s, id)?;
    if shelf::status(&i) != "kept" {
        shelf::act(s, id, "keep");
    }
    memo_at(s, st(&i["key"])).or_else(|| memo::adopt(s, &i)).ok_or(Bad::new(500, "담지 못했어요. 다시 눌러 주세요."))
}

fn memo_at(s: &Store, key: &str) -> Option<i64> {
    s.one("SELECT id FROM memos WHERE norm_url=? AND norm_url!='' ORDER BY updated DESC LIMIT 1", [key]).map(|r| r.i("id"))
}

fn rescue(app: &A, id: i64) -> Result<Value, Bad> {
    let s = &app.store;
    let (i, was_kept) = shelf::rescue(s, id).ok_or(Bad::new(404, "휴지통에 없어요."))?;
    if !was_kept {
        return say("찾아 온 것으로 복구했어요");
    }
    match trashed(s, st(&i["key"])) {
        Some(m) => drop(memo::bin::undelete(app, m)?),
        None => drop(memo::adopt(s, &i)),
    }
    say("담아 둔 것으로 복구했어요")
}

/// 휴지통에 든, 그 주소의 메모.
fn trashed(s: &Store, key: &str) -> Option<i64> {
    let all = s.q("SELECT id, row FROM trash_memos ORDER BY deleted_at DESC", []);
    all.iter().find(|t| st(&t.json("row")["norm_url"]) == key && !key.is_empty()).map(|t| t.i("id"))
}

// ---------------------------------------------------------------- 메모
fn of_memo(app: &A, id: i64, what: &str, d: &Value) -> Result<Value, Bad> {
    let s = &app.store;
    let from = memo::row(s, id).and_then(|m| of_url(s, m.s("norm_url")));
    match what {
        "open" => drop(memo::acts::seen(app, id)?),
        "do" => return memo::acts::apply(app, id, d),
        "note" | "more" => {
            let text = if what == "note" { &d["text"] } else { &d["q"] };
            memo::acts::note(app, id, st(text), &memo::saved(&d["files"])?)?;
        }
        "unkeep" => return found(app, from.ok_or(Bad::new(400, "plop 이 찾아 온 것만 담기를 취소할 수 있어요."))?, "unkeep", d),
        "drop" => {
            let said = memo::bin::delete(app, id)?;
            from.map(|f| shelf::throw(s, f));
            return Ok(json!({"say": "버렸어요", "until": said["until"]}));
        }
        "back" => return undelete(app, id),
        "fold" => {
            memo::acts::fold(app, id, true)?;
            return say("지난 것으로 넘겼어요");
        }
        "front" | "keep" => {
            memo::acts::front(app, id)?;
            return say("다시 꺼내 뒀어요");
        }
        _ => return bad(404, GONE),
    }
    Ok(json!({}))
}

/// 그 주소를 담아 둔 찾아 온 것.
fn of_url(s: &Store, key: &str) -> Option<i64> {
    let shelf = shelf::Shelf::read(s);
    let i = shelf.items().iter().find(|i| !key.is_empty() && i["key"] == key && shelf::status(i) == "kept")?;
    Some(int(&i["id"]))
}

fn undelete(app: &A, id: i64) -> Result<Value, Bad> {
    let s = &app.store;
    let new = int(&memo::bin::undelete(app, id)?["id"]);
    let Some(m) = memo::row(s, new) else { return say("복구했어요") };
    let hidden =
        shelf::Shelf::read(s).hidden().into_iter().find(|i| m.b("norm_url") && i["key"] == m.s("norm_url") && i["was"] == "kept").map(|i| int(&i["id"]));
    hidden.map(|i| shelf::rescue(s, i));
    let tool = super::item::tool(&m, &m.json("think")).is_some();
    say(match State::of(&m) {
        State::Folded => "지난 것으로 복구했어요",
        _ if tool => "설치한 것으로 복구했어요",
        _ => "담아 둔 것으로 복구했어요",
    })
}

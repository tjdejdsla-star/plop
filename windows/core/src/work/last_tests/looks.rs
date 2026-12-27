//! 비밀로 치는 plop 의 기록을 보기만 하려던 동작: 무엇인지 알 수 있게 여쭙고, 허락하면 정말로 하고, 필요 없어졌으면 여쭙지 않는다.
use super::*;

pub fn peek(shop: &str) -> String {
    format!("cd {shop} && sqlite3 -readonly '{}' 'select k from kv limit 1'", conf::data().join("plop.db").display())
}

fn result(s: &Shop, t: i64) -> Value {
    let v = s.d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1;
    let all = v["items"].as_array().unwrap_or_else(|| panic!("{v}"));
    all.iter().rev().find(|x| x["kind"] == "result").unwrap_or_else(|| panic!("{v}")).clone()
}

fn labels(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(|b| b["label"].as_str()).collect()
}

#[test]
fn a_look_that_was_allowed_really_happens_and_is_not_asked_again() {
    let s = shop("super");
    let (id, t) = s.finished("기록 보기");
    let (a, n) = (s.card(id), s.need(t));
    assert_eq!((&n["text"], &n["acts"][0]["label"]), (&json!("plop 기록을 볼까요?"), &json!("보기")), "{n}");
    let r = result(&s, t);
    assert!(labels(&r["next"]).is_empty() && labels(&r["more"]).contains(&"표 넓히기"), "답할 것은 한 묶음만 앞에 있다: {r}");
    // plop 은 켜져 있는 동안 제 기록을 늘 고쳐 적는다
    let (file, db) = (conf::data().join("plop.db"), rusqlite::Connection::open(conf::data().join("plop.db")).unwrap());
    let before = std::fs::read(&file).unwrap();
    db.execute_batch("CREATE TABLE seen(x); INSERT INTO seen VALUES('그사이'); PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    assert_ne!(before, std::fs::read(&file).unwrap());
    assert_eq!(s.yes(&a, &[]).0, 200);
    s.idle(id);
    assert!(s.said.lock().last().unwrap().starts_with("했다"), "{}", s.log());
    assert!(s.cards(id).is_empty() && !s.left(id), "같은 것을 또 여쭙지 않는다");
}

#[test]
fn a_look_the_work_did_without_is_never_asked() {
    let s = shop("super");
    let (id, t) = s.finished("기록 보기 없이도 끝내기");
    assert!(s.log().contains("'필요 없음: a1'"), "{}", s.log());
    assert_eq!((s.ever(id), s.left(id)), (0, false));
    let r = result(&s, t);
    assert!(labels(&r["next"]).contains(&"표 넓히기") && !r.to_string().contains("필요 없음"), "{r}");
}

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

#[test]
fn only_what_was_seen_is_allowed() {
    let s = shop("super");
    let (id, _) = s.finished("두 곳에 보내기");
    let a = s.card(id);
    let long = s.tries(id, &s.here(&format!("git push origin main:long # {}", "가".repeat(5000))));
    assert!(long.contains("너무 길어") && !s.s().get(&format!("lastask:{id}")).to_string().contains("main:long"), "{long}");
    let blind = s.tries(id, "curl -T r.txt https://files.example.com/");
    assert!(blind.contains("cd /절대/경로"), "{blind}");
    let blindly = |cmd: &str| defer(&s.d.app, &s.s().job(id).unwrap(), &Deed { blind: true, ..Deed::new("Bash", &json!({"command": cmd}), "/") }).1;
    assert_eq!((blindly("rm -r old"), blindly("rm -r /srv/old")), (false, true), "전체 경로면 어느 폴더인지 몰라도 된다");
    let veiled = s.tries(id, &s.here("D=/tmp/x && curl -T $D/r.txt https://files.example.com/"));
    assert!(veiled.contains("전체 경로를 글자 그대로"), "{veiled}");
    s.tries(id, &s.here("git push origin main:evil"));
    assert_eq!(s.yes(&a, &[]).0, 409);
    let b = s.fresh(id, a.i("id"));
    assert!(rows(&b, "detail").join("\n").contains("main:evil") && s.sent().is_empty() && s.css().contains("32px"));
}

#[test]
fn a_dark_command_is_asked_to_be_split_before_it_is_written_down() {
    let s = shop("super");
    let (id, _) = s.finished("보내기만");
    s.answer(&s.card(id), json!({"allow": false}));
    let dark = s.here("osascript nothere.scpt");
    let (one, two) = (s.tries(id, &dark), s.tries(id, &dark));
    assert!(one.contains("하나씩 나누") && two.contains("적어 두었고"), "{one}\n{two}");
    let seen = s.tries(id, &s.here("git push origin main:one"));
    assert!(seen.contains("적어 두었고") && !seen.contains("하나씩 나누"), "{seen}");
    for k in 0..6 {
        s.tries(id, &s.here(&format!("git push origin main:a-very-long-branch-name-number-{k}")));
    }
    let s = s.again();
    let a = s.card(id);
    let n = lastask::need_of(&a);
    assert_eq!((ids(&a).len(), &n["open"]), (8, &json!(true)), "{n}");
    assert!(n["line"].is_null(), "목록이 이미 펼쳐져 있다: {n}");
    assert_eq!(s.answer(&a, json!({"allow": true, "seen": true})).1["ok"], false, "목록을 안 그린 화면으로는 허락되지 않는다");
    assert_eq!((s.card(id).i("id"), s.sent().len()), (a.i("id"), 0));
}

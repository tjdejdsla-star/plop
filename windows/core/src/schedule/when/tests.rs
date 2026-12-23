//! Mac 판과 같은 말을 같은 때로 읽는지 견준다. table.tsv 는 Mac 판의 when 이 읽은 것이다: 종류, 지금, 글, 읽은 것.
//! 더 큰 표로 견줄 때는 그 자리를 PLOP_WHEN_TABLE 로 준다.
use super::*;
use chrono::NaiveDateTime;
use serde_json::{json, Value};

const TABLE: &str = include_str!("table.tsv");

fn wall(at: f64) -> String {
    Zone::Here.wall(at).format("%Y-%m-%d %H:%M").to_string()
}

fn told(kind: &str, text: &str, now: f64) -> Value {
    let when = |w: &When| json!({"rule": w.rule, "next": wall(w.next), "say": say::when_in(true, &w.rule, w.next, now)});
    match kind {
        "find" => find(text, now).map_or(Value::Null, |f| {
            let mut v = when(&f.when);
            (v["rest"], v["lenient"]) = (json!(f.rest), json!(f.lenient));
            v
        }),
        "read" => read(text, now).map_or(Value::Null, |w| when(&w)),
        _ => due(text, now).map_or(Value::Null, |d| json!({"day": d.day, "time": d.time, "phrase": d.phrase, "rest": d.rest})),
    }
}

#[test]
fn phrases_are_read_like_the_mac_does() {
    let table = std::env::var("PLOP_WHEN_TABLE").ok().map(|p| std::fs::read_to_string(p).unwrap()).unwrap_or(TABLE.into());
    let mut wrong = vec![];
    for line in table.lines() {
        let [kind, at, text, want] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let now = Zone::Here.epoch(NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M").unwrap());
        let (want, got): (Value, Value) = (serde_json::from_str(want).unwrap(), told(kind, text, now));
        if want != got {
            wrong.push(format!("{kind} [{at}] {text}\n   Mac: {want}\n   여기: {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}개가 달라요\n{}", wrong.len(), wrong.join("\n"));
}

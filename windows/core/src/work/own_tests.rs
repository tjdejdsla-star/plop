//! plop 을 고쳐 달라는 일이 끝까지 가는 길: 원본의 자리에서 고치고, 합쳐지면 새로 짓게 하고, 못 지으면 마저 고친다.
use super::fake::done;
use super::site_tests::{edit, Home, README};
use super::tests::{open, Desk};
use crate::own;
use crate::testing::without_english;
use crate::util::*;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// 원본과, 부르면 받은 말을 적어 두는 짓기 명령을 알려 둔 plop.
fn knows(d: &Desk) -> (Home, PathBuf) {
    let home = Home::new(&[("README.md", README)]);
    let place = crate::temp::folder("own-build");
    let (after, called) = (place.join("after.sh"), place.join("called"));
    std::fs::write(&after, format!("#!/bin/sh\necho \"$1 $2 $PLOP_OWN_KEY\" >> '{}'\n", called.display())).unwrap();
    std::fs::set_permissions(&after, std::fs::Permissions::from_mode(0o755)).unwrap();
    d.app.store.set("own:src", json!({"dir": home.0, "after": after}));
    own::watch(&d.app);
    (home, called)
}

fn talk(d: &Desk) -> String {
    d.app.store.one("SELECT text FROM talk ORDER BY id DESC LIMIT 1", []).unwrap().s("text").to_string()
}

#[test]
fn a_fix_to_plop_is_built_once_it_lands_and_mended_when_it_does_not_build() {
    let d = open(json!({}));
    let (home, called) = knows(&d);
    let first = home.git(&["rev-parse", "HEAD"]);
    let kept = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        assert!(req.system.contains("[plop 고치기]") && !req.cwd.starts_with(&kept), "{:?}", req.cwd);
        if req.prompt.contains("짓다가 멈춘 까닭") {
            edit(&req.cwd, "README.md", "둘째 줄", "고친 둘째 줄");
        } else {
            edit(&req.cwd, "README.md", "첫 줄", "고친 첫 줄");
        }
        done("요약: 글씨를 키웠어요")
    });
    let id = d.add("글씨 키우기");
    d.app.store.update_job_quiet(id, json!({"need": "code"}));
    own::mark(&d.app.store, id);
    own::watch(&d.app);
    assert!(!called.exists(), "바뀐 것이 없으면 짓지 않는다");
    d.start();
    d.until(id, "done");
    own::watch(&d.app);
    let lines = |n: usize| {
        let read = || std::fs::read_to_string(&called).ok().filter(|t| t.lines().count() == n && t.ends_with('\n'));
        d.app.store.wait_for(5.0, read).expect("짓는 명령을 부르지 않았다")
    };
    let key = || d.app.store.get("own:key");
    assert_eq!(lines(1).trim(), format!("{first} {} {}", home.git(&["rev-parse", "HEAD"]), key().as_str().unwrap()));
    own::watch(&d.app);
    let built = |mut body: Value| {
        body["key"] = key();
        d.ask("POST", "/own/built", body)
    };
    assert_eq!(d.ask("POST", "/own/built", json!({"key": "", "ok": true})).0, 403, "열쇠가 없으면 듣지 않는다");
    assert!(!d.ask("GET", "/own", Value::Null).1.to_string().contains(key().as_str().unwrap()), "열쇠는 보여 주지 않는다");
    assert_eq!(built(json!({"restart": true})).0, 400, "스스로 다시 켤 수 없는 plop 이다");
    assert_eq!(built(json!({"ok": false, "why": "짓다가 멈춘 까닭"})).0, 200);
    let failed = talk(&d);
    d.app.store.wait_for(10.0, || home.read("README.md").contains("고친 둘째 줄").then_some(())).expect("까닭을 듣고 마저 고친다");
    d.until(id, "done");
    own::watch(&d.app);
    assert_eq!(lines(2).lines().count(), 2, "짓는 동안에는 또 부르지 않는다");
    assert_eq!((built(json!({"ok": true})).0, built(json!({"ok": true})).0), (200, 409));
    assert_eq!(talk(&d), "「글씨 키우기」\n변경 내용을 적용하고 plop 을 다시 시작했어요.");
    assert!(d.notes(id).contains("변경 내용을 적용하고 plop 을 다시 시작했어요."));
    assert_eq!(without_english([failed.replace("「글씨 키우기」\n", ""), talk(&d).replace("「글씨 키우기」\n", "")]), [""; 0]);
}

#[test]
fn only_this_computer_may_say_where_plop_comes_from() {
    let d = open(json!({}));
    assert_eq!(d.ask("POST", "/own", json!({"dir": "/", "after": "/bin/true"})).0, 403);
    assert_eq!(d.ask("GET", "/own", Value::Null).1["on"], false);
    let id = d.add("글씨 키우기");
    own::mark(&d.app.store, id);
    let j = d.app.store.job(id).unwrap();
    assert!(own::home(&d.app.store, &j).is_none() && own::guide(&d.app.store, &j).is_empty(), "원본을 모르면 여느 일이다");
    assert_eq!((j.s("topic"), head(j.s("body"), 8)), ("플롭 고치기", "[플롭 고치기]".into()));
}

#[test]
fn a_fix_plop_picked_for_itself_is_undone_when_work_gets_worse() {
    let d = open(json!({"evolve": {"on": true}}));
    let (home, _) = knows(&d);
    let s = &d.app.store;
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "고친 첫 줄");
        done("요약: 한 번 더 부르게 했어요")
    });
    let id = d.add("빈 답 다시 부르기");
    s.update_job_quiet(id, json!({"need": "code"}));
    own::mark(s, id);
    s.set(
        "evolve",
        json!({"seq": 1, "trials": [{"id": 1, "lever": "code", "need": "code", "goal": "unmet", "say": "빈 답 다시 부르기", "state": "making", "job": id}]}),
    );
    let look = || {
        (0..60).for_each(|_| (crate::evolve::PIECE.tick)(&d.app));
        s.get("evolve")["trials"][0].clone()
    };
    let old = |days: f64, said: &str| {
        for _ in 0..14 {
            let at = now() - days * 86400.0;
            s.x(
                "INSERT INTO jobs(title,need,status,engine,created,started,finished,result_text) VALUES('빵집 일','code','done','claude',?,?,?,?)",
                (at, at, at, said),
            );
        }
    };
    old(9.0, "요약: 했어요");
    assert_eq!(look()["state"], "making");
    d.start();
    d.until(id, "done");
    let t = look();
    assert_eq!((&t["state"], t["before"].as_array().unwrap().len()), (&json!("trial"), 14));
    assert!(home.read("README.md").contains("고친 첫 줄"));
    let mut book = s.get("evolve");
    book["trials"][0]["started"] = json!(now() - 5.0 * 86400.0);
    s.set("evolve", book);
    old(3.0, "요약: 했어요\n못 한 것: 사진 찍기");
    let t = look();
    assert_eq!((&t["state"], home.read("README.md").contains("고친 첫 줄")), (&json!("out"), false), "{t}");
}

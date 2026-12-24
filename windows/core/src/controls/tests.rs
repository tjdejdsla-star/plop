//! 진짜 프로그램 대신 이 시험이 여닫는 문(port)과 짧은 명령으로 본다.
use super::*;
use crate::engines::test_app;
use crate::http::test_call;

/// controls 를 적는다. 설정은 하나라, 돌려준 것을 쥐고 있는 동안 여기의 다른 시험은 기다린다.
fn with(items: Value) -> parking_lot::MutexGuard<'static, ()> {
    static ONE_BY_ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let held = ONE_BY_ONE.lock();
    test_app(); // 자료 폴더의 차례를 먼저 얻는다
    conf::save(json!({"controls": items})).unwrap();
    held
}

fn one(app: &A) -> Value {
    test_call(app, "GET", "/controls?fresh=1", Value::Null).1["controls"][0].clone()
}

#[cfg(unix)]
fn settled(app: &A) -> Value {
    (0..100)
        .map(|_| one(app))
        .find(|c| {
            c["busy"].is_null() || {
                std::thread::sleep(Duration::from_millis(50));
                false
            }
        })
        .unwrap()
}

#[test]
fn an_open_door_is_on_and_a_closed_one_is_off() {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    assert_eq!(check(&json!({"port": port})), "on");
    drop(door);
    assert_eq!(check(&json!({"port": port})), "off");
    assert_eq!(check(&json!({})), "unknown");
    assert_eq!(check(&json!({"process": "no-such-program-here"})), "off");
}

#[cfg(unix)]
#[test]
fn an_action_runs_and_says_how_it_went() {
    let app = test_app();
    let _held = with(json!([{"id": "t1", "label": "시험", "actions": {
        "start": {"label": "켜기", "steps": [["/bin/sh", "-c", "printf '\\033[32mready\\033[0m\\n'"]]},
        "stop": {"label": "끄기", "confirm": true, "steps": [["/bin/sh", "-c", "echo no; exit 3"]]},
    }}, {"id": "../나쁜 이름"}]));
    assert_eq!(test_call(app, "GET", "/controls", Value::Null).1["controls"].as_array().unwrap().len(), 1);
    assert_eq!(test_call(app, "POST", "/controls/t1/other", json!({})), (409, json!({"ok": false, "error": "그런 동작은 없어요."})));
    for (action, ok, text) in [("start", true, "ready"), ("stop", false, "no")] {
        assert_eq!(test_call(app, "POST", &format!("/controls/t1/{action}"), json!({})).0, 200);
        let last = settled(app)["last"].clone();
        assert_eq!((last["ok"].as_bool(), st(&last["text"]), st(&last["action"])), (Some(ok), text, action));
    }
}

#[test]
fn going_off_is_told_once_and_coming_back_too() {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let app = test_app();
    let _held = with(json!([{"id": "t2", "label": "블로그 서버", "check": {"port": port}}]));
    assert_eq!(test_call(app, "POST", "/controls/none/watch", json!({"on": true})).0, 404);
    assert_eq!(test_call(app, "POST", "/controls/t2/watch", json!({"on": true})).1["watch"], true);
    assert!(!watch::round(app));
    drop(door);
    let told: Vec<bool> = (0..4).map(|_| watch::round(app)).collect();
    assert_eq!(told, [false, true, false, false]);
    assert!(one(app)["down_since"].is_string());
    let _door = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    assert!(watch::round(app) && !watch::round(app));
    let said = app.store.q("SELECT text FROM msgs WHERE agent='servers' AND nid='srv-t2' ORDER BY id", []);
    assert!(said[0].s("text").starts_with("블로그 서버 · 꺼졌어요 (") && said.last().unwrap().s("text").contains("다시 켜졌어요"));
    test_call(app, "POST", "/controls/t2/watch", json!({"on": false}));
    assert!(app.of::<Panel>().watched.lock().is_empty());
}

#[test]
fn one_that_asks_opens_a_card_and_takes_it_down() {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let app = test_app();
    let _held = with(json!([{"id": "t3", "label": "사진 서버", "check": {"port": port}}]));
    test_call(app, "POST", "/controls/t3/watch", json!({"on": true}));
    assert_eq!(one(app)["watch_do"], "notify");
    assert_eq!(test_call(app, "POST", "/controls/t3/watch", json!({"do": "run"})).0, 400);
    test_call(app, "POST", "/controls/t3/watch", json!({"do": "ask"}));
    assert_eq!(one(app)["watch_do"], "ask");
    assert!(!watch::round(app));
    drop(door);
    assert_eq!([watch::round(app), watch::round(app), watch::round(app)], [false, true, false]);
    let state = || app.store.one("SELECT state FROM signals WHERE who='ctl:t3' ORDER BY id DESC", []).map(|r| r.s("state").to_string());
    assert_eq!(state().as_deref(), Some("new"));
    assert!(app.store.q("SELECT id FROM msgs WHERE nid='srv-t3'", []).is_empty());
    let _door = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    assert!(watch::round(app));
    assert_eq!(state().as_deref(), Some("gone"));
    test_call(app, "POST", "/controls/t3/watch", json!({"on": false}));
}

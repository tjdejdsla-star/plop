//! 적어 준 가짜 창으로만 본다. 진짜 창을 살피거나 띄우지 않는다.
use super::*;
use crate::testing::Plop;
use std::sync::Arc;

const DESK: [Place; 2] = [Place { x: 0.0, y: 0.0, width: 2000.0, height: 1000.0 }, Place { x: -2000.0, y: 0.0, width: 2000.0, height: 1000.0 }];

fn window(id: i64, owner: &str, x: f64, y: f64, width: f64, height: f64) -> Window {
    Window { id, owner: owner.into(), pid: 0, place: Place { x, y, width, height } }
}

#[test]
fn only_system_questions_are_found_with_their_place() {
    let all = [
        window(1, "Finder", 0.0, 0.0, 500.0, 300.0),
        window(2, "SecurityAgent", 100.0, 100.0, 400.0, 200.0),
        window(3, "UserNotificationCenter", -1000.0, 500.0, 400.0, 100.0),
        window(4, "UserNotificationCenter", -990.0, 510.0, 380.0, 80.0),
        window(5, "UserNotificationCenter", 0.0, 0.0, 40.0, 40.0),
        window(6, "UserNotificationCenter", 1900.0, 0.0, 400.0, 100.0),
    ];
    let found = find(&all, &DESK);
    assert_eq!(
        found.iter().map(|f| (f.id, f.kind.name)).collect::<Vec<_>>(),
        [(2, "password"), (3, "permission")],
        "틀, 작은 표시, 화면 밖으로 잘린 것은 뺀다"
    );
    assert_eq!(found[1].at, [0.25, 0.5, 0.1, 0.1]);
    assert!(find(&all, &[]).is_empty());
}

#[test]
fn the_phone_rings_once_when_nobody_is_there_and_is_cleared() {
    crate::temp::data("macask");
    let d = Plop::new();
    let heard = Arc::new(Mutex::new(Vec::<String>::new()));
    let ear = heard.clone();
    d.app.store.notify_fns.write().push(Arc::new(move |kind, title, _, _| ear.lock().push(format!("{kind} {title}"))));
    let open = |ids: &[i64]| {
        let all: Vec<_> = ids.iter().map(|id| json!({"id": id, "owner": "UserNotificationCenter", "x": id * 420, "y": 10, "w": 400, "h": 200})).collect();
        conf::patch("macask", json!({"windows": all})).unwrap();
    };
    open(&[1]);
    look(&d.app, true);
    assert!(heard.lock().is_empty(), "막 뜬 창은 조금 두고 본다");
    look(&d.app, false);
    assert!(heard.lock().is_empty(), "Mac 앞에 있으면 울리지 않는다");
    assert_eq!(d.call("GET", "/internal/macask", Value::Null).unwrap()["asks"][0]["kind"], "permission");
    (0..3).for_each(|_| look(&d.app, true));
    assert_eq!(*heard.lock(), ["msg Mac 에 허용 창이 떴어요"], "한 번만");
    open(&[1, 2]);
    (0..3).for_each(|_| look(&d.app, true));
    assert_eq!(heard.lock().len(), 2, "새 창이 더 뜨면 다시");
    open(&[]);
    (0..3).for_each(|_| look(&d.app, true));
    assert_eq!(heard.lock()[2..], ["clear "]);
    open(&[3]);
    d.call("POST", "/internal/macask", json!({"on": false})).unwrap();
    look(&d.app, true);
    assert_eq!(d.call("GET", "/internal/macask", Value::Null).unwrap()["asks"], json!([]), "꺼 두면 보지 않는다");
}

#[test]
fn a_helper_that_reports_a_window_is_answered_and_not_turned_away() {
    crate::temp::data("macask");
    let d = Plop::new();
    for event in ["new", "gone"] {
        let said = d.call("POST", "/internal/macask", json!({"event": event, "n": 1, "direct": false})).unwrap();
        assert_eq!((&said["ok"], &said["sent"]), (&json!(true), &json!(0)), "{event}");
    }
    assert_eq!(d.call("GET", "/internal/macask", Value::Null).unwrap()["on"], true, "켜고 끄기는 그대로");
    assert!(d.call("POST", "/internal/macask", json!({"event": "later"})).is_err());
}

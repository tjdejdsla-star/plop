//! 가짜 화면 공유(말을 걸고 받은 것을 되돌리는 문)에 붙여 본다. 진짜 화면 공유에는 닿지 않는다.
use super::*;
use crate::http::{handle, Reply};
use crate::testing::Plop;
use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderValue};
use std::io::{Read, Write};
use std::net::TcpListener;

const HELLO: &[u8] = b"RFB 003.008\n";

struct Desk {
    plop: Plop,
}

impl Desk {
    fn new() -> Desk {
        crate::temp::data("macview");
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        conf::patch("macview", json!({"port": door.local_addr().unwrap().port(), "relay": false})).unwrap();
        std::thread::spawn(move || {
            for mut line in door.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = line.write_all(HELLO);
                    let mut buf = [0; 1024];
                    while let Ok(n @ 1..) = line.read(&mut buf) {
                        let _ = line.write_all(&buf[..n]);
                    }
                });
            }
        });
        let plop = Plop::new();
        let link = link::of(&plop.app).unwrap();
        link.welcome("phone-a", "거실 폰");
        link.welcome("phone-b", "부엌 폰");
        Desk { plop }
    }

    fn reply(&self, from: &str, way: &'static str, method: &str, path: &str, body: Value) -> Reply {
        let raw = Bytes::from(if body.is_null() { String::new() } else { body.to_string() });
        let headers = HeaderMap::from_iter([(link::WAY.parse().unwrap(), HeaderValue::from_static(way))]);
        handle(&self.plop.app, Rq::new(method, path, headers, raw, Peer::Phone(from.into())))
    }

    fn call(&self, from: &str, way: &'static str, method: &str, path: &str, body: Value) -> (u16, Value) {
        match self.reply(from, way, method, path, body) {
            Reply::Json(v) => (200, v),
            Reply::Code(code, v) => (code, v),
            _ => panic!("JSON 이어야 한다"),
        }
    }

    fn open(&self, from: &str, way: &'static str) -> Value {
        self.call(from, way, "POST", "/macview/open", json!({})).1
    }

    fn stream(&self, from: &str, sid: &str) -> Box<dyn Read + Send> {
        match self.reply(from, "lan", "GET", &format!("/macview/stream?sid={sid}"), Value::Null) {
            Reply::Flow(f) => f.body,
            _ => panic!("흐르는 답이어야 한다"),
        }
    }

    fn send(&self, sid: &str, n: u64, data: &[u8]) -> u16 {
        self.call("phone-a", "lan", "POST", "/macview/send", json!({"sid": sid, "n": n, "d": STANDARD.encode(data)})).0
    }

    fn watching(&self) -> usize {
        self.plop.app.of::<Sights>().watching().len()
    }
}

/// 내용이 든 조각이 want 만큼 모일 때까지.
fn hear(from: &mut Box<dyn Read + Send>, want: usize) -> Vec<u8> {
    let mut all = vec![];
    while all.len() < want {
        let mut buf = vec![0; 4096];
        let n = from.read(&mut buf).unwrap();
        assert!(n >= 4, "끊겼다");
        assert_eq!(u32::from_be_bytes(buf[..4].try_into().unwrap()) as usize, n - 4);
        all.extend(&buf[4..n]);
    }
    all
}

#[test]
fn bytes_go_both_ways_in_order_and_silence_says_it_is_alive() {
    let d = Desk::new();
    let sid = st(&d.open("phone-a", "lan")["sid"]).to_string();
    assert_eq!(d.watching(), 0, "받으러 오기 전에는 보는 것이 아니다");
    let mut from = d.stream("phone-a", &sid);
    assert_eq!((hear(&mut from, HELLO.len()), d.watching()), (HELLO.to_vec(), 1));
    assert_eq!((d.send(&sid, 1, b"world"), d.send(&sid, 0, b"hello ")), (200, 200), "뒤바뀌어 와도 받는다");
    assert_eq!(hear(&mut from, 11), b"hello world");
    assert_eq!((d.send(&sid, 0, b"x"), d.send(&sid, 900, b"x")), (409, 409), "지난 것과 너무 앞선 것");
    let mut buf = [9; 64];
    assert_eq!((from.read(&mut buf).unwrap(), &buf[..4]), (4, &[0; 4][..]), "조용하면 길이 0");
    drop(from);
    assert_eq!((d.watching(), d.send(&sid, 2, b"x")), (0, 404), "놓으면 닫힌다");
}

#[test]
fn only_paired_phones_that_may_watch_get_in() {
    let d = Desk::new();
    assert_eq!(d.call("stranger", "lan", "POST", "/macview/open", json!({})).0, 403, "짝짓지 않은 폰");
    let far = d.open("phone-a", "relay");
    assert_eq!((&far["ok"], &far["code"]), (&json!(false), &json!("need-tailscale")));
    let sid = st(&d.open("phone-a", "tailscale")["sid"]).to_string();
    assert_eq!(d.call("phone-b", "lan", "GET", &format!("/macview/stream?sid={sid}"), Value::Null).0, 404, "남의 화면");
    let mut from = d.stream("phone-a", &sid);
    hear(&mut from, HELLO.len());
    let link = link::of(&d.plop.app).unwrap();
    assert_eq!(d.plop.call("POST", "/internal/macview/allow", json!({"id": "phone-a", "on": false})), Ok(json!({"ok": true})));
    assert_eq!(from.read(&mut [0; 64]).unwrap(), 0, "끄면 보던 것도 바로 닫힌다");
    assert_eq!((&d.open("phone-a", "lan")["error"], d.open("phone-b", "lan")["ok"].clone()), (&json!("not-allowed"), json!(true)));
    link.set_watch("phone-a", true);
    assert_eq!(d.open("phone-a", "lan")["ok"], true);
}

#[test]
fn the_viewer_learns_which_keys_this_computer_hears_as_command_and_option() {
    let d = Desk::new();
    let keys = d.call("phone-a", "lan", "GET", "/macview/status", Value::Null).1["keys"].clone();
    let option = if cfg!(target_os = "macos") { "meta" } else { "alt" };
    assert_eq!(keys, json!({"cmd": "super", "opt": option}));
}

#[test]
fn this_mac_can_cut_everyone_and_opening_again_and_again_is_stopped() {
    let d = Desk::new();
    let sids: Vec<String> = (0..3).map(|_| st(&d.open("phone-a", "lan")["sid"]).to_string()).collect();
    assert_eq!(d.open("phone-b", "lan")["error"], "busy");
    let mut from = d.stream("phone-a", &sids[0]);
    hear(&mut from, HELLO.len());
    let seen = d.plop.call("GET", "/internal/macview", Value::Null).unwrap();
    assert_eq!((&seen["on"], &seen["watching"][0]["name"]), (&json!(true), &json!("거실 폰")));
    d.plop.call("POST", "/internal/macview/stop", json!({})).unwrap();
    assert_eq!((from.read(&mut [0; 64]).unwrap(), d.watching()), (0, 0));
    assert_eq!(d.open("phone-a", "lan")["error"], "stopped", "끊긴 폰이 저절로 다시 잇지 못한다");
    let more: Vec<Value> = (0..12).map(|_| d.open("phone-b", "lan")).inspect(|v| drop(d.call("phone-b", "lan", "POST", "/macview/close", v.clone()))).collect();
    assert_eq!((&more[10]["ok"], &more[11]["error"]), (&json!(true), &json!("too-many")), "앞의 하나까지 열두 번");
}

#[test]
fn the_clipboard_opens_only_after_the_picture_comes() {
    let d = Desk::new();
    let sid = st(&d.open("phone-a", "lan")["sid"]).to_string();
    let mut from = d.stream("phone-a", &sid);
    hear(&mut from, HELLO.len());
    let copy = |text: &str| d.call("phone-a", "lan", "POST", "/macview/copy", json!({"sid": sid, "text": text})).0;
    let copied = |who: &str| d.call(who, "lan", "GET", &format!("/macview/copied?sid={sid}"), Value::Null);
    assert_eq!((copy("장보기"), copied("phone-a").0), (403, 403), "암호를 대기 앞");
    d.send(&sid, 0, &[7; 3000]);
    hear(&mut from, 3000);
    assert_eq!((copy("장보기"), copied("phone-a").1["text"].clone(), copied("phone-b").0), (200, json!("장보기"), 404));
}

#[test]
fn without_a_given_port_tests_never_touch_the_real_screen() {
    crate::temp::data("macview-none");
    let plop = Plop::new();
    link::of(&plop.app).unwrap().welcome("phone-a", "거실 폰");
    assert_eq!(plop.call("GET", "/internal/macview", Value::Null).unwrap()["on"], false);
}

/// 화면 공유가 없는 컴퓨터에서는 plop 이 내준다.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_computer_that_shows_its_own_screen_turns_it_on_and_changes_the_password() {
    crate::temp::data("macview-own");
    let d = Desk { plop: Plop::new() };
    link::of(&d.plop.app).unwrap().welcome("phone-a", "거실 폰");
    let (told, names) = std::sync::mpsc::channel();
    follow(&d.plop.app, move |n| told.send(n).unwrap());
    let now = |what: &str, body: Value| d.plop.call("POST", &format!("/internal/macview/{what}"), body).unwrap();
    assert_eq!((&d.open("phone-a", "lan")["error"], &now("password", json!({}))["password"]), (&json!("sharing-off"), &Value::Null));
    let on = now("turn", json!({"on": true}));
    let password = st(&on["password"]).to_string();
    assert!(on["own"] == true && password.len() == 8 && password.bytes().all(|b| b.is_ascii_digit()), "{on}");
    let sid = st(&d.open("phone-a", "lan")["sid"]).to_string();
    let mut from = d.stream("phone-a", &sid);
    assert_eq!((hear(&mut from, HELLO.len()), names.recv().unwrap()), (HELLO.to_vec(), vec!["거실 폰".to_string()]));
    assert_ne!(now("password", json!({}))["password"], json!(password));
    assert_eq!((from.read(&mut [0; 64]).unwrap(), names.recv().unwrap()), (0, vec![]), "암호를 바꾸면 보던 것이 닫힌다");
    assert_eq!((&now("turn", json!({"on": false}))["password"], &d.open("phone-a", "lan")["error"]), (&Value::Null, &json!("sharing-off")));
}

#[test]
fn what_people_read_has_english() {
    let source = [include_str!("mod.rs"), include_str!("../desk/mod.rs"), include_str!("../desk/camera.rs")].concat();
    let spoken = crate::testing::korean_in(&source).into_iter().filter(|s| s.contains("요") && !s.contains("true"));
    assert_eq!(crate::testing::without_english(spoken), [""; 0]);
}

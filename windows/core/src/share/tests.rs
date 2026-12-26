//! 가짜 중계로 끝까지 본다: 올리기, 링크의 열쇠로 풀기, 목록, 거두기.
use super::*;
use crate::engines::test_app;
use crate::http::test_call;
use std::io::{Read, Write};
use std::sync::Arc;

type Heard = Arc<Mutex<Vec<(String, String, Value)>>>;

/// 받은 (주소, 표, 글)을 적어 두고 answer 로 답하는 중계.
fn fake(answer: fn(&str) -> Value) -> (String, Heard) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, heard) = (format!("http://{}", l.local_addr().unwrap()), Heard::default());
    let to = heard.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let (mut got, mut buf) = (vec![], [0u8; 4096]);
            let whole = |got: &[u8]| {
                let text = String::from_utf8_lossy(got).into_owned();
                let (heads, body) = text.split_once("\r\n\r\n")?;
                let find = |k: &str| heads.lines().find_map(|l| l.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.to_string()));
                (body.len() >= find("content-length")?.parse::<usize>().ok()?)
                    .then(|| (heads.split(' ').nth(1).unwrap_or("").to_string(), find("authorization").unwrap_or_default(), parse(body)))
            };
            let asked = loop {
                let n = s.read(&mut buf).unwrap_or(0);
                got.extend_from_slice(&buf[..n]);
                if let Some(a) = whole(&got) {
                    break a;
                }
                assert!(n > 0, "끝나지 않은 요청");
            };
            let body = answer(&asked.0).to_string();
            to.lock().push(asked);
            let _ = s.write_all(
                format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes(),
            );
        }
    });
    (at, heard)
}

/// 설정은 하나라, 돌려준 것을 쥐고 있는 동안 여기의 다른 시험은 기다린다.
fn with_relay(at: &str) -> parking_lot::MutexGuard<'static, ()> {
    static ONE_BY_ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let held = ONE_BY_ONE.lock();
    test_app(); // 자료 폴더의 차례를 먼저 얻는다
    conf::patch("link", json!({"relay": at})).unwrap();
    held
}

fn finished(title: &str) -> i64 {
    let s = &test_app().store;
    s.ins(
        "INSERT INTO jobs(title,status,summary,result_text,created,finished) VALUES(?,'done','두 곳을 견주었어요.','## 표\n- 가격: 3만 원',?,?)",
        (title, now(), now()),
    )
}

/// 받는 사람의 브라우저가 하듯 # 뒤의 열쇠로 푼다.
fn open(sealed: &str, url: &str) -> Value {
    let key = noise::unb64(url.split_once('#').unwrap().1).unwrap();
    let mut raw = noise::unb64(sealed).unwrap();
    let nonce = Nonce::try_assume_unique_for_key(&raw[..12]).unwrap();
    let lock = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).unwrap());
    let plain = lock.open_in_place(nonce, Aad::from(b"plop-share/1"), &mut raw[12..]).unwrap();
    serde_json::from_slice(plain).unwrap()
}

const ID: &str = "abcdefghijklmnopqrstuv";

#[test]
fn a_link_opens_only_with_its_own_key_and_can_be_closed() {
    let app = test_app();
    let (at, heard) = fake(|path| match path {
        "/v1/share/put" => json!({"ok": true, "id": ID, "until": (now() + 86400.0) * 1000.0}),
        _ => json!({"ok": true}),
    });
    let _held = with_relay(&at);
    let (code, made) = test_call(app, "POST", "/share", json!({"job": finished("노트북 비교"), "days": 99}));
    assert_eq!(code, 200, "{made}");
    let url = st(&made["url"]);
    assert!(url.starts_with(&format!("{at}/s/{ID}#")));
    let (path, token, body) = heard.lock()[0].clone();
    assert_eq!((path.as_str(), int(&body["days"])), ("/v1/share/put", 30));
    assert!(token.starts_with("Bearer ") && !st(&body["room"]).is_empty());
    let key = url.split_once('#').unwrap().1;
    assert!(!body.to_string().contains(key) && !app.store.get(KEY).to_string().contains(key));
    assert_eq!(open(st(&body["c"]), url)["title"], "노트북 비교");
    let item = || test_call(app, "GET", "/shares", Value::Null).1["items"][0].clone();
    assert_eq!((item()["url"].clone(), item()["live"].clone()), (json!(url), json!(true)));
    assert_eq!(test_call(app, "POST", &format!("/share/{ID}/stop"), json!({})).0, 200);
    assert_eq!(heard.lock()[1].0, "/v1/share/stop");
    assert_eq!(item()["live"], false);
    assert!(os::secret_get(&place(ID)).is_none());
}

#[test]
fn nothing_is_sent_when_it_cannot_be() {
    let app = test_app();
    let _held = with_relay("http://127.0.0.1:9");
    assert_eq!(test_call(app, "POST", "/share", json!({"job": 99_999_999})), (400, json!({"ok": false, "error": "그 결과를 찾지 못했어요."})));
    assert_eq!(test_call(app, "POST", "/share", json!({"job": finished("닿지 않음")})).0, 502);
    assert_eq!(test_call(app, "POST", &format!("/share/{}/stop", "x".repeat(22)), json!({})).0, 404);
}

#[test]
fn a_link_of_an_older_plop_can_still_be_copied_and_closed() {
    let app = test_app();
    let (at, heard) = fake(|_| json!({"ok": true}));
    let _held = with_relay(&at);
    let row = |id: &str, until: f64| json!({"id": id, "job": 3, "title": "빵 값", "url": format!("{at}/s/{id}#열쇠"), "until": until as i64, "at": 1});
    let (over, own) = ("z".repeat(22), "o".repeat(22)); // 열쇠를 두는 자리가 옆 시험과 겹치지 않게
    app.store.set(KEY, Value::Null);
    brought(&app.store, &json!([row(&over, 5.0), row(&own, now() + 600.0), {"id": "모르는 꼴"}]));
    assert!(!app.store.get(KEY).to_string().contains("열쇠"));
    let items = test_call(app, "GET", "/shares", Value::Null).1["items"].clone();
    assert_eq!((items.as_array().unwrap().len(), &items[1]["live"]), (2, &json!(false)));
    assert_eq!((&items[0]["live"], st(&items[0]["url"])), (&json!(true), format!("{at}/s/{own}#열쇠").as_str()));
    assert_eq!(test_call(app, "POST", &format!("/share/{own}/stop"), json!({})).0, 200);
    let (path, _, body) = heard.lock()[0].clone();
    assert_eq!((path.as_str(), &body["id"]), ("/v1/share/stop", &json!(own)));
}

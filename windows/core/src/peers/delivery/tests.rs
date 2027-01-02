use super::*;
use crate::{
    feed::Bus,
    http::{handle, Peer},
    link::far::Place,
    store::Finish,
};
use axum::http::HeaderMap;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn open(rt: &tokio::runtime::Runtime, db: &std::path::Path) -> A {
    let s = Store::open(db, Arc::new(Bus::default())).unwrap();
    crate::threads::tables(&s);
    once::start(&s);
    s.set("paused", true);
    App::with(rt.handle().clone(), s)
}

fn post(a: &A, device: &str, path: &str, v: &Value) -> (u16, Value) {
    match handle(a, Rq::new("POST", path, HeaderMap::new(), v.to_string().into(), Peer::Phone(device.into()))) {
        Reply::Json(v) => (200, v),
        Reply::Code(c, v) => (c, v),
        _ => panic!("JSON reply"),
    }
}

fn pair(a: &A, key: u8) {
    let p = Place { key: [key; 32], room: "r".into(), relay: String::new(), lan: vec![] };
    book::add(&a.store, "여기", "서재", &p, &json!("d")).unwrap();
}

#[test]
fn two_stores_reopen_after_acceptance_and_the_lost_reply_is_queried_not_resent() {
    let dir = crate::temp::data("two-deliveries");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let (sender, receiver) = (dir.join("sender.db"), dir.join("receiver.db"));
    let (s, r) = (open(&rt, &sender), open(&rt, &receiver));
    pair(&s, 17);
    let calls = Arc::new(Mutex::new(Vec::<String>::new()));
    let id = "ios-both-restart";
    let input = json!({"rid":id,"mac":"서재","mode":"task","text":"방문자 수를 표로 만들어 줘"});
    let captured = Arc::new(Mutex::new(Value::Null));
    let (remote, seen, ack) = (r.clone(), calls.clone(), captured.clone());
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        seen.lock().push(path.into());
        if path == "/capture" {
            assert!(v["mac"].is_null());
            let (code, value) = post(&remote, "mac-a", path, v);
            assert_eq!(code, 200, "{value}");
            *ack.lock() = value;
        }
        None // 접수 뒤 첫 답과 그 동안의 통신만 끊긴다
    }));
    let (code, why) = post(&s, "phone", "/capture", &input);
    assert_eq!(code, 503, "{why}");
    let job = int(&captured.lock()["parts"][0]["id"]);
    assert!(job > 0);
    assert_eq!(r.store.n("SELECT COUNT(*) FROM jobs", []), 1);
    let row = route(&s.store, id).unwrap();
    assert_eq!(row.s("state"), "checking");
    let check = request(&row);
    assert!(!check.to_string().contains("방문자"));
    assert_eq!(post(&r, "other", "/capture/receipt", &check).1["state"], "missing");
    assert_eq!(post(&r, "mac-a", "/capture/receipt", &json!({"rid":id,"digest":"0".repeat(64)})).0, 409);
    // 원격 응답이 오기 전에 로컬 접수 자체도 도중에 끊긴 경우
    s.store.x("INSERT OR REPLACE INTO capture_receipts(rid,digest,origin) SELECT rid,digest,origin FROM capture_routes", []);
    *s.of::<Fixture>().0.lock() = None;
    drop((s, r));
    let (s, r) = (open(&rt, &sender), open(&rt, &receiver));
    let (seen, remote) = (calls.clone(), r.clone());
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        seen.lock().push(path.into());
        assert_eq!(path, CHECK);
        Some(post(&remote, "mac-a", path, v))
    }));
    let mut wrong = input.clone();
    wrong["text"] = json!("바뀐 말");
    assert_eq!(post(&s, "phone", "/capture", &wrong).0, 409);
    assert_eq!(post(&s, "other", "/capture", &input).0, 409);
    let notifications = Arc::new(AtomicUsize::new(0));
    let out = notifications.clone();
    r.store.notify_fns.write().push(Arc::new(move |kind, _, _, _| {
        if kind == "done" {
            out.fetch_add(1, Ordering::SeqCst);
        }
    }));
    assert!(r.store.finish_job(job, Finish { summary: Some("표를 만들었어요".into()), ..Default::default() }));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let (code, v) = post(&s, "phone", "/capture", &input);
                assert_eq!(code, 200, "{v}");
                assert_eq!(v["parts"][0]["id"], job);
                assert_eq!(v["mac"], "서재");
            });
        }
    });
    assert_eq!(r.store.n("SELECT COUNT(*) FROM jobs", []), 1);
    assert_eq!(s.store.n("SELECT COUNT(*) FROM jobs", []), 0);
    assert_eq!(notifications.load(Ordering::SeqCst), 1);
    assert_eq!(calls.lock().iter().filter(|p| *p == "/capture").count(), 1);
    assert_eq!(route(&s.store, id).unwrap().s("state"), "received");
    println!("DROPPED_REPLY posts={:?} repeated=8 remote_jobs=1 local_jobs=0 notifications=1", calls.lock());
    for n in 0..301 {
        let b = json!({"rid":format!("next-{n:04}")});
        once::run(&s.store, b.as_object().unwrap(), || Ok(json!({"ok":true}))).unwrap();
    }
    assert_eq!(s.store.n("SELECT COUNT(*) FROM capture_receipts WHERE rid=?", [id]), 0);
    assert_eq!(post(&s, "phone", "/capture", &input).0, 409, "300건을 넘겨도 재전송하지 않는다");
    assert_eq!(calls.lock().iter().filter(|p| *p == "/capture").count(), 1);
}

#[test]
fn a_different_computer_with_the_same_name_cannot_inherit_an_automatic_assignment() {
    let dir = crate::temp::data("target-pin");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let a = open(&rt, &dir.join("mac.db"));
    pair(&a, 11);
    let input = json!({"rid":"auto-pick-1","mac":"auto","text":"기기 부하가 바뀐 뒤에 다시 눌렀어요"});
    let body = input.as_object().unwrap();
    let origin = sha256_hex(b"phone");
    let _ = once::scoped(&a.store, body, &origin, || {
        reserve(&a.store, "서재", &fingerprint(&[11; 32]), &input)?;
        Err(pending("서재"))
    });
    *a.of::<Fixture>().0.lock() = Some(Arc::new(|_, _| panic!("새 컴퓨터에는 조회도 하지 않는다")));
    book::drop(&a.store, "서재");
    pair(&a, 99);
    assert_eq!(post(&a, "phone", "/capture", &input).0, 409);
    assert_eq!(a.store.n("SELECT COUNT(*) FROM jobs", []), 0);
    book::drop(&a.store, "서재");
    pair(&a, 11);
    *a.of::<Fixture>().0.lock() = Some(Arc::new(|path, _| {
        assert_eq!(path, CHECK);
        Some((200, json!({"state":"missing"})))
    }));
    a.store.x("UPDATE capture_routes SET next=0", []);
    rt.block_on(check_pending(&a));
    assert!(a.store.wait_for(2.0, || route(&a.store, "auto-pick-1").filter(|r| r.s("state") == "manual")).is_some());
    assert_eq!(post(&a, "phone", "/capture", &input).0, 409);
    assert_eq!(a.store.n("SELECT COUNT(*) FROM jobs", []), 0);
}

#[test]
fn only_an_actual_receipt_can_retire_a_request() {
    for bad in [
        json!({}),
        json!({"parts":[{"id":true}]}),
        json!({"route":{}}),
        json!({"talk":{}}),
        json!({"parts":[{"id":0}],"route":{"me_id":9}}),
        json!({"parts":[{"id":1.2}]}),
        json!({"ok":0,"msg":{"id":1}}),
    ] {
        assert!(!super::valid(&bad), "{bad}");
    }
    for good in [json!({"parts":[{"id":1}]}), json!({"parts":[],"talk":{"reply_id":2}}), json!({"route":{"trace_id":9}}), json!({"msg":{"id":3}})] {
        assert!(super::valid(&good), "{good}");
    }
}

#[test]
fn a_shortcut_without_an_id_recovers_the_pending_delivery_after_restart() {
    let dir = crate::temp::data("legacy-route");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let db = dir.join("sender.db");
    let s = open(&rt, &db);
    pair(&s, 13);
    let req = json!({"mac":"서재","text":"창을 확인해 줘","mode":"task"});
    let sent = Arc::new(Mutex::new(String::new()));
    let first = sent.clone();
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        if path == "/capture" {
            *first.lock() = st(&v["rid"]).into();
        }
        None
    }));
    assert_eq!(post(&s, "phone", "/capture", &req).0, 503);
    assert!(once::valid(&sent.lock()));
    drop(s);
    let s = open(&rt, &db);
    let wanted = sent.lock().clone();
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        assert_eq!(path, CHECK);
        assert_eq!(v["rid"], wanted);
        Some((200, json!({"state":"received","reply":{"parts":[{"id":7}]}})))
    }));
    let (code, r) = post(&s, "phone", "/capture", &req);
    assert_eq!((code, int(&r["parts"][0]["id"])), (200, 7), "{r}");
    assert_eq!(s.store.n("SELECT COUNT(*) FROM kv WHERE k LIKE 'capture_pending:%'", []), 0);
    let original = sent.lock().clone();
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        assert_eq!(path, "/capture");
        assert_ne!(v["rid"], original);
        Some((200, json!({"parts":[{"id":8}]})))
    }));
    assert_eq!(post(&s, "phone", "/capture", &req).1["parts"][0]["id"], 8);
}

#[test]
fn windows_line_queries_a_lost_ack_without_resending_or_creating_a_local_job() {
    let dir = crate::temp::data("windows-line-lost-ack");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let (s, r) = (open(&rt, &dir.join("sender.db")), open(&rt, &dir.join("receiver.db")));
    pair(&s, 17);
    let calls = Arc::new(Mutex::new(Vec::<String>::new()));
    let (seen, remote) = (calls.clone(), r.clone());
    let text = "방문자 수를 표로 만들어 줘";
    *s.of::<Fixture>().0.lock() = Some(Arc::new(move |path, v| {
        let mut calls = seen.lock();
        calls.push(path.into());
        assert!(once::valid(st(&v["rid"])));
        if path == "/capture" {
            assert_eq!(v["text"], text);
            assert_eq!(v["from"], "windows");
            assert!(v["mac"].is_null());
            let (code, reply) = post(&remote, "pc", path, v);
            assert_eq!(code, 200, "{reply}");
            return None;
        }
        assert_eq!(path, CHECK);
        assert!(v.get("text").is_none());
        (calls.len() > 2).then(|| post(&remote, "pc", path, v))
    }));
    let send = || crate::talk::send_remote_line(&s, "서재".into(), text.into());
    assert_eq!(send().unwrap_err().code, 503);
    send().unwrap();
    assert_eq!(*calls.lock(), ["/capture", CHECK, CHECK]);
    // 자동 분류를 기다릴 때도 수신한 부탁과 접수증은 하나다.
    let replies = r.store.q("SELECT rid,reply FROM capture_receipts", []);
    assert_eq!(replies.len(), 1);
    assert!(valid(&replies[0].json("reply")));
    assert_eq!(s.store.one("SELECT rid FROM capture_routes", []).unwrap().s("rid"), replies[0].s("rid"));
    assert_eq!(r.store.n("SELECT COUNT(*) FROM talk WHERE role='me'", []), 1);
    assert_eq!(r.store.one("SELECT text FROM talk WHERE role='me'", []).unwrap().s("text"), text);
    assert_eq!(s.store.n("SELECT COUNT(*) FROM talk WHERE role='me'", []), 0);
    assert_eq!(s.store.n("SELECT COUNT(*) FROM jobs", []), 0);
    assert_eq!(s.store.n("SELECT COUNT(*) FROM kv WHERE k LIKE 'capture_pending:%'", []), 0);
    assert_eq!(s.store.n("SELECT COUNT(*) FROM capture_routes WHERE state='received' AND origin='here'", []), 1);
}

//! 가짜 곳으로 빌려주기를 끝까지 본다: 표, 허락 카드, 바꿔 끼우기, 가리기, 한도, 기록.
use super::door::Veil;
use super::*;
use crate::engines::test_app;
use parking_lot::{Mutex, MutexGuard};
use std::io::{Read, Write};
use std::sync::Arc;

const REAL: &str = "sk-real-1234567890";

/// 요청마다 받은 글을 적어 두고 answer 로 답하는 곳.
fn place(answer: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, heard) = (l.local_addr().unwrap().to_string(), Arc::new(Mutex::new(vec![])));
    let to = heard.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let (mut got, mut buf) = (vec![], [0u8; 4096]);
            while !String::from_utf8_lossy(&got).contains("\r\n\r\n") {
                let n = s.read(&mut buf).unwrap_or(0);
                got.extend_from_slice(&buf[..n]);
            }
            to.lock().push(String::from_utf8_lossy(&got).into_owned());
            let _ = s.write_all(answer.as_bytes());
        }
    });
    (at, heard)
}

/// 이름이 다른 키 하나를 맡긴다. 키 목록은 하나라, 돌려준 것을 쥐고 있는 동안 여기의 다른 시험은 기다린다.
fn with_key(name: &str, host: &str, ask: &str) -> MutexGuard<'static, ()> {
    static ONE_BY_ONE: Mutex<()> = Mutex::new(());
    let held = ONE_BY_ONE.lock();
    let s = &test_app().store;
    s.script(lend::TABLE);
    shelf::put(s, &json!({"name": name, "value": REAL, "hosts": ["api.openai.com"], "ask": ask})).unwrap();
    shelf::edit(s, name, |k| k.hosts = vec![host.into()]).unwrap();
    held
}

fn running() -> i64 {
    test_app().store.ins("INSERT INTO jobs(title,status,created) VALUES('표 만들기','running',?)", [now()])
}

fn ticket(jid: i64) -> String {
    env(test_app(), jid).into_iter().find(|(k, _)| k == "PLOP_VAULT_TICKET").unwrap().1
}

fn ask(uri: &str, heads: &[(&'static str, &str)]) -> Rq {
    let mut h = axum::http::HeaderMap::new();
    for (k, v) in heads {
        h.insert(*k, v.parse().unwrap());
    }
    Rq::new("GET", uri, h, Default::default(), Peer::Local(([127, 0, 0, 1], 9).into()))
}

/// (번호, 글)
fn said(r: Res) -> (u16, String) {
    match r.unwrap() {
        Reply::Code(c, v) => (c, v.to_string()),
        Reply::Flow(mut f) => {
            let mut t = String::new();
            f.body.read_to_string(&mut t).unwrap();
            (f.code, t)
        }
        _ => panic!("다른 꼴의 답"),
    }
}

#[test]
fn a_job_uses_the_key_without_seeing_it() {
    let body = r#"{"echo":"sk-real-1234567890","usage":{"input_tokens":7,"output_tokens":3}}"#;
    let answer: &'static str = Box::leak(format!("HTTP/1.1 200 OK\r\nx-echo: {REAL}\r\ncontent-length: {}\r\n\r\n{body}", body.len()).into_boxed_str());
    let (host, heard) = place(answer);
    let _held = with_key("lent", &host, "always");
    let (app, jid) = (test_app(), running());
    let bearer = format!("Bearer {}", ticket(jid));
    let r = door::serve(app, &ask("/keybox/use/lent/v1/a%20b?x=1", &[("authorization", &bearer), ("accept", "application/json")]));
    let Ok(Reply::Flow(f)) = &r else { panic!("흘려 보내는 답이어야 한다") };
    assert!(f.headers.contains(&("x-echo".into(), "[plop key]".into())));
    let (code, text) = said(r);
    assert_eq!((code, text.contains(REAL)), (200, false));
    let heard = heard.lock()[0].clone();
    assert!(heard.starts_with("GET /v1/a%20b?x=1 ") && heard.contains(&format!("Bearer {REAL}")) && !heard.contains("plop_vt_"));
    let row = app.store.one("SELECT * FROM key_uses WHERE key='lent'", []).unwrap();
    assert_eq!((row.i("job"), row.i("code"), row.i("tin"), row.i("tout")), (jid, 200, 7, 3));
    let v = list(app, &ask("/keybox", &[]));
    let mine = v["keys"].as_array().unwrap().iter().find(|k| k["name"] == "lent").unwrap().clone();
    assert_eq!((&mine["month"]["n"], &mine["uses"], &mine["last"]["title"]), (&json!(1), &json!(1), &json!("표 만들기")));
    assert!(!v.to_string().contains(REAL), "목록에는 값이 없다");
}

#[test]
fn a_ticket_works_only_while_its_job_runs() {
    let (host, _) = place("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
    let _held = with_key("while", &host, "always");
    let (app, jid) = (test_app(), running());
    let t = ticket(jid);
    let go = |t: &str| said(door::serve(app, &ask("/keybox/use/while/", &[("x-api-key", t)]))).0;
    assert_eq!((go(&t), go("plop_vt_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), go("sk-1")), (200, 401, 401));
    app.store.update_job(jid, json!({"status": "done"}));
    assert_eq!(go(&t), 401);
    lend::end(app, jid);
    assert_ne!(ticket(jid), t, "끝난 일의 표는 다시 쓰지 않는다");
}

#[test]
fn the_first_use_waits_for_a_person() {
    let (host, _) = place("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
    let _held = with_key("asked", &host, "job");
    let (app, jid) = (test_app(), running());
    let bearer = format!("Bearer {}", ticket(jid));
    let answer = |allow: bool| {
        let (b, a) = (bearer.clone(), app.clone());
        let sent = std::thread::spawn(move || said(door::serve(&a, &ask("/keybox/use/asked/v1/models", &[("authorization", &b)]))));
        let card = app.store.wait_for(5.0, || app.store.one("SELECT * FROM asks WHERE job_id=? AND status='pending'", [jid])).unwrap();
        assert!(card.s("title").contains("asked 키를 빌려줄까요") && !card.s("more").contains(REAL));
        let line = st(&crate::turn::card::of(&app.store, &card)["line"]).to_string();
        assert!(line.contains("받는 곳: ") && line.contains("\n보내는 내용: 내용 없이 요청만\n키 값은 AI에게 보이지 않아요."), "{line}");
        app.store.decide(card.i("id"), allow, None);
        sent.join().unwrap()
    };
    let no = answer(false);
    assert_eq!((no.0, no.1.contains("허용하지 않았어요")), (403, true));
    assert_eq!(answer(true).0, 200);
    let again = door::serve(app, &ask("/keybox/use/asked/v1/models", &[("authorization", &bearer)]));
    assert_eq!(said(again).0, 200, "이 일이 끝날 때까지는 다시 묻지 않는다");
}

#[test]
fn a_super_job_does_not_wait_for_a_key() {
    let (host, heard) = place("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
    let _held = with_key("later", &host, "job");
    let (app, jid) = (test_app(), running());
    crate::permissions::round::open(&app.store, jid, Some(crate::permissions::levels::Level::Super));
    let got = said(door::serve(app, &ask("/keybox/use/later/v1/models", &[("x-api-key", &ticket(jid))])));
    assert!(got.0 == 403 && got.1.contains("적어 두었고"), "{got:?}");
    assert!(heard.lock().is_empty());
    assert_eq!(app.store.get(&format!("lastask:{jid}"))["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(app.store.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending'", [jid]), 0);
}

#[test]
fn it_goes_only_where_it_may_and_stops_at_the_limit() {
    let (host, heard) = place("HTTP/1.1 402 No\r\ncontent-length: 31\r\n\r\nYour credit balance is too low. ");
    let _held = with_key("walls", &host, "always");
    let (app, jid) = (test_app(), running());
    let t = ticket(jid);
    let go = |more: &[(&'static str, &str)]| said(door::serve(app, &ask("/keybox/use/walls/x", &[&[("x-api-key", t.as_str())], more].concat())));
    assert_eq!(go(&[("x-plop-host", "evil.example.com")]).0, 403);
    assert!(heard.lock().is_empty(), "정해 두지 않은 곳으로는 아무것도 나가지 않는다");
    assert_eq!(go(&[]).0, 402);
    assert!(go(&[]).1.contains("잠시 사용을 멈췄어요"), "잔액이 없다던 키는 쉰다");
    assert_eq!(heard.lock().len(), 1);
    shelf::edit(&app.store, "walls", |k| (k.empty_at, k.limit) = (None, 1));
    assert_eq!(go(&[]).0, 429);
}

#[test]
fn a_secret_split_between_pieces_is_still_hidden() {
    /// 한 번에 조금씩만 주는 곳.
    struct Drip(Vec<u8>, usize);
    impl Read for Drip {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.1.min(self.0.len()).min(buf.len());
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0.drain(..n);
            Ok(n)
        }
    }
    for step in 1..9 {
        let mut out = String::new();
        Veil::new(Drip(b"a sk-1 sk-12 b sk-12sk-1".to_vec(), step), b"sk-12".to_vec()).read_to_string(&mut out).unwrap();
        assert_eq!(out, "a sk-1 [plop key] b [plop key]sk-1", "{step}");
    }
}

#[test]
fn a_key_is_kept_by_its_looks_only() {
    let _held = with_key("Looks", "api.openai.com", "job");
    let s = &test_app().store;
    let k = shelf::put(s, &json!({"name": "looks", "value": "sk-ant-9999", "hosts": ["https://API.anthropic.com/v1", "나쁜 곳"]})).unwrap();
    assert_eq!((&k["name"], &k["last4"], &k["hosts"]), (&json!("Looks"), &json!("9999"), &json!(["api.anthropic.com"])), "크고 작은 글자만 다르면 같은 키다");
    assert_eq!(value("Looks").as_deref(), Some("sk-ant-9999"));
    assert!(!s.get("keybox").to_string().contains("sk-ant"));
    for (d, say) in [
        (json!({"name": "한글", "value": "x"}), "키 이름은 영문·숫자·.-_ 로 40자 이내로 입력해 주세요."),
        (json!({"name": "a", "value": " "}), "키 값이 비어 있어요."),
        (json!({"name": "a", "value": "x\ny"}), "지금은 한 줄짜리 키만 맡길 수 있어요."),
        (json!({"name": "a", "value": "x", "ask": "가끔"}), "묻는 방식은 once(이번만)·job(이 일 동안)·always(늘) 가운데 하나예요."),
    ] {
        assert_eq!(shelf::put(s, &d).unwrap_err().msg, say);
    }
    shelf::remove(s, "Looks").unwrap();
    assert_eq!((value("Looks"), shelf::remove(s, "Looks").unwrap_err().code), (None, 400));
}

#[test]
fn a_test_says_whether_the_key_is_taken() {
    let (host, _) = place("HTTP/1.1 401 No\r\ncontent-length: 0\r\n\r\n");
    let _held = with_key("tried", &host, "job");
    let app = test_app();
    let t = probe::test(app, "tried").unwrap();
    assert_eq!((&t["ok"], &t["code"]), (&json!(false), &json!(401)));
    assert_eq!(shelf::one(&app.store, "tried").unwrap().tested.unwrap()["say"], t["say"]);
    assert_eq!(probe::test(app, "tried").unwrap_err().msg, "방금 테스트했어요. 10초 뒤에 다시 해 주세요.");
}

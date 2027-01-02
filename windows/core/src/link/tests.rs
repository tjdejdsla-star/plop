//! 폰 흉내로 이야기를 끝까지 해 본다. 웹소켓 대신 통로를 이어 중계도 Wi-Fi 도 없이 돈다.
//! 줄까지 진짜로 잇는 시험은 link/tests/e2e_pc.py 에 있다.
use super::devices::Push;
use super::frames::{self, Said, CHUNK};
use super::noise::phone::{open_note, Phone as Knock};
use super::noise::{self, Lock, Raw};
use super::session::{self, Out};
use super::*;
use crate::app::App;
use crate::http::FileReply;
use std::io::{Read, Write};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use x25519_dalek::{PublicKey, StaticSecret};

/// 100바이트마다 자리를 알 수 있는 큰 파일.
const BIG: usize = 200_000;

struct Desk {
    app: A,
    link: Arc<Link>,
}

/// 큰 파일의 자리.
#[derive(Default)]
struct Big(OnceLock<PathBuf>);

/// 주소 몇 개를 더한 plop. 연결은 켜지 않아 바깥에 닿지 않는다.
fn desk() -> Desk {
    let dir = crate::temp::data("link");
    let big = dir.join("big.bin");
    std::fs::write(&big, (0..BIG).map(|i| (i % 251) as u8).collect::<Vec<u8>>()).unwrap();
    let mut app = App::new(tokio::runtime::Handle::current()).unwrap();
    let r = &mut Arc::get_mut(&mut app).unwrap().router;
    r.get("/test/big", |app, _| {
        let path = app.of::<Big>().0.get().cloned().unwrap_or_default();
        Ok(Reply::File(FileReply { path, ctype: "video/mp4".into(), ..Default::default() }))
    });
    r.post("/test/echo", |_, rq| Ok(json!({"n": rq.raw.len(), "sum": sha256_hex(&rq.raw)}).into()));
    app.of::<Big>().0.set(big).unwrap();
    Desk { app, link: Arc::new(Link::new(dir)) }
}

struct Phone {
    tx: Lock,
    rx: Lock,
    to: mpsc::Sender<Vec<u8>>,
    from: mpsc::Receiver<Message>,
    hello: Value,
}

impl Desk {
    /// 표의 글자(QR 안의 t).
    fn ticket(&self) -> String {
        self.link.kept();
        *self.link.ticket.lock() = Some(Ticket::new(false));
        let shown = self.link.pairing();
        st(&shown["qr"]).split("&t=").nth(1).unwrap().split('&').next().unwrap().to_string()
    }

    async fn call(&self, me: Raw, said: Value) -> Phone {
        let home = self.link.home().public;
        let (to, inbox) = mpsc::channel(16);
        let (out, mut from) = mpsc::channel(16);
        tokio::spawn(session::run(self.app.clone(), self.link.clone(), Out { cid: None, tx: out }, "lan", inbox, None));
        let mut knock = Knock::new(me, noise::random(), home);
        to.send(knock.hello(home, said.to_string().as_bytes())).await.unwrap();
        let Some(Message::Binary(answer)) = from.recv().await else { panic!("답이 없다") };
        let (hello, tx, rx) = knock.join(&answer);
        Phone { tx, rx, to, from, hello: serde_json::from_slice(&hello).unwrap() }
    }

    async fn paired(&self, me: Raw) -> Phone {
        let ticket = self.ticket();
        self.call(me, json!({"v": 1, "name": "시험 폰", "pair": ticket})).await
    }
}

impl Phone {
    async fn say(&mut self, plain: Vec<u8>) {
        self.to.send(self.tx.seal(&plain).unwrap()).await.unwrap();
    }

    async fn hear(&mut self) -> Option<Said> {
        match tokio::time::timeout(Duration::from_secs(10), self.from.recv()).await.expect("오래 답이 없다")? {
            Message::Binary(raw) => frames::read(&self.rx.open(&raw).unwrap()),
            _ => None,
        }
    }

    /// 요청 하나의 (번호, 머리글, 몸, 조각 수).
    async fn ask(&mut self, m: &str, p: &str, h: Value, body: &[u8]) -> (i64, Value, Vec<u8>, usize) {
        self.say(frames::json(&json!({"t": "req", "id": 7, "m": m, "p": p, "h": h, "len": body.len()}))).await;
        for part in body.chunks(CHUNK) {
            self.say(frames::piece(7, part)).await;
        }
        let (mut head, mut got, mut pieces) = (Value::Null, vec![], 0);
        loop {
            match self.hear().await.expect("끊겼다") {
                Said::Json(m) if m["t"] == "head" => head = Value::Object(m),
                Said::Json(m) if m["t"] == "end" => return (int(&head["s"]), head["h"].clone(), got, pieces),
                Said::Piece(7, b) => {
                    assert!(b.len() <= CHUNK);
                    got.extend(b);
                    pieces += 1;
                }
                other => panic!("뜻밖의 말: {other:?}"),
            }
        }
    }
}

const ME: Raw = [5; 32];

#[tokio::test(flavor = "multi_thread")]
async fn a_big_file_comes_in_pieces_and_a_part_when_asked() {
    let d = desk();
    let mut phone = d.paired(ME).await;
    assert_eq!((&phone.hello["ok"], &phone.hello["via"]), (&json!(true), &json!("lan")));
    let (code, h, all, pieces) = phone.ask("GET", "/test/big", json!({}), b"").await;
    assert_eq!((code, all.len(), st(&h["content-type"]), st(&h["accept-ranges"])), (200, BIG, "video/mp4", "bytes"));
    assert!(pieces >= BIG / CHUNK && all.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
    let (code, h, part, _) = phone.ask("GET", "/test/big", json!({"Range": "bytes=100000-100099"}), b"").await;
    assert_eq!((code, st(&h["content-range"])), (206, "bytes 100000-100099/200000"));
    assert_eq!(part, all[100_000..100_100]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_sent_in_pieces_arrives_whole() {
    let d = desk();
    let mut phone = d.paired(ME).await;
    let body: Vec<u8> = (0..300_000u32).map(|i| (i % 7) as u8).collect();
    let (code, _, got, _) = phone.ask("POST", "/test/echo", json!({"content-type": "application/octet-stream"}), &body).await;
    let v: Value = serde_json::from_slice(&got).unwrap();
    assert_eq!((code, int(&v["n"]), st(&v["sum"])), (200, 300_000, sha256_hex(&body).as_str()));
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_used_tickets_and_old_devices_are_refused() {
    let d = desk();
    let ticket = d.ticket();
    let with = |t: &str| json!({"v": 1, "name": "폰", "pair": t});
    assert_eq!(d.call(ME, json!({"v": 1})).await.hello["why"], "unknown-device");
    assert_eq!(d.call(ME, with("wrong")).await.hello["why"], "pair-expired");
    assert_eq!(d.call(ME, with(&ticket)).await.hello["ok"], true);
    assert_eq!(d.call([6; 32], with(&ticket)).await.hello["why"], "pair-expired");
    assert_eq!(d.call(ME, json!({"v": 1})).await.hello["ok"], true); // 아는 기기는 표가 없어도 된다
    let id = noise::device(&PublicKey::from(&StaticSecret::from(ME)).to_bytes());
    d.link.kept().devices.lock().get(&id).unwrap().seen = now() as i64 - 200 * 86400;
    assert_eq!(d.call(ME, json!({"v": 1})).await.hello["why"], "unknown-device"); // 반년을 안 쓴 기기
    assert!(d.link.kept().devices.lock().list.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_so_many_phones_fit() {
    let d = desk();
    let ticket = d.ticket();
    let full = |i| Device { id: format!("d{i}"), key: noise::b64(&[1; 32]), seen: now() as i64, ..Device::default() };
    d.link.kept().devices.lock().list.extend((0..devices::MAX).map(full));
    assert_eq!(d.call(ME, json!({"pair": ticket})).await.hello["why"], "too-many-devices");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forgotten_phone_hears_why_before_the_line_closes() {
    let d = desk();
    let mut phone = d.paired(ME).await;
    let id = st(&phone.hello["device"]).to_string();
    assert!(d.link.forget(&d.app, &id));
    assert_eq!(phone.hear().await, Some(Said::Json(json!({"t": "bye", "why": "forgotten"}).as_object().unwrap().clone())));
    assert_eq!(phone.hear().await, None);
    assert!(!d.link.forget(&d.app, &id));
}

/// 주소에서 말만.
fn word(code: &Value) -> String {
    st(code).split("&t=").nth(1).unwrap().split('&').next().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn phones_of_one_person_join_by_the_word_the_app_hands_over() {
    let d = desk();
    let with = |t: &str| json!({"v": 1, "name": "내 폰", "pair": t});
    d.link.kept();
    assert!(!d.link.needed() && d.link.status()["family"].is_null());
    let given = d.link.family(&d.app, None).unwrap();
    let mine = word(&given["code"]);
    assert!(d.link.needed() && d.link.status()["family"] == true, "올 폰을 기다린다");
    assert_eq!(d.link.family(&d.app, None).unwrap(), given, "물을 때마다 같은 것을 준다");
    assert_eq!(d.call(ME, with("wrong")).await.hello["why"], "pair-expired");
    let phone = d.call(ME, with(&mine)).await;
    assert_eq!((&phone.hello["ok"], &d.call([6; 32], with(&mine)).await.hello["ok"]), (&json!(true), &json!(true)), "폰도 태블릿도");

    // 사람이 하나를 끊으면 말도 거둔다. 그 폰이 같은 말로 되살아나지 않게
    let ask = |p: &str, body: Value| crate::http::test_call(&d.app, "POST", p, body);
    let link = of(&d.app).unwrap();
    let theirs = word(&link.family(&d.app, None).unwrap()["code"]);
    link.welcome("gone", "잃어버린 폰");
    assert_eq!(ask("/internal/link/forget", json!({"id": "gone"})).0, 200);
    let off = ask("/internal/link/family", json!({})).1;
    assert!(off["on"] == false && off["code"].is_null() && off["room"] == link.home().room.as_str());
    let on = ask("/internal/link/family", json!({"on": true})).1;
    assert!(on["on"] == true && word(&on["code"]) != theirs, "다시 켜면 새 말이다");
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_for_a_phone_that_never_comes_ends() {
    let d = desk();
    let mine = word(&d.link.family(&d.app, None).unwrap()["code"]);
    d.link.family_rest(&d.app);
    let again = Link::new(d.link.dir.parent().unwrap().into());
    again.kept();
    assert!(again.needed(), "다시 켜도 기다린다");
    let phone = d.call(ME, json!({"v": 1, "pair": mine})).await;
    d.link.family_since(0.0);
    d.link.family_rest(&d.app);
    assert!(d.link.status()["family"] == true, "이어 둔 폰이 있으면 그대로 둔다");
    assert!(d.link.forget(&d.app, st(&phone.hello["device"])));
    d.link.family_rest(&d.app);
    assert!(d.link.status()["family"] == true, "막 떠난 폰은 다시 올 수 있다");
    d.link.family_since(0.0);
    d.link.family_rest(&d.app);
    assert!(d.link.status()["family"] == false && !d.link.needed());
}

#[tokio::test(flavor = "multi_thread")]
async fn phones_must_pair_again_when_the_key_did_not_move_along() {
    let d = desk();
    d.paired(ME).await;
    let again = || Link::new(d.link.dir.parent().unwrap().into());
    assert_eq!(again().device_list().len(), 1);
    crate::os::secret_del(&d.link.home().secret);
    let moved = again();
    assert!(moved.device_list().is_empty() && !moved.needed());
    assert_eq!(st(&moved.log.last(1)[0]["text"]), pc!("이 PC 의 연결 키가 바뀌어 폰을 다시 연결해야 해요"));
    assert!(again().home().public == moved.home().public);
}

/// 알림을 한 번 받아 정해 둔 답을 주는 중계 흉내.
fn post_box(answer: &'static str) -> (String, std::sync::mpsc::Receiver<Value>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (attempt, s) in l.incoming().enumerate() {
            let (mut s, mut raw, mut buf) = (s.unwrap(), vec![], [0; 4096]);
            let body = loop {
                let n = s.read(&mut buf).unwrap();
                raw.extend(&buf[..n]);
                let text = String::from_utf8_lossy(&raw).to_string();
                if let Some(v) = text.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()) {
                    break v;
                }
            };
            let answer = match (answer, attempt) {
                ("first-expired", 0) => r#"{"ok":false,"gone":true,"why":"Unregistered"}"#,
                ("first-expired", _) => r#"{"ok":true}"#,
                _ => answer,
            };
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            tx.send(body).unwrap();
        }
    });
    (url, rx)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_note_is_sealed_for_the_phone_and_a_dead_number_is_dropped() {
    let d = desk();
    let phone = d.paired(ME).await;
    let id = st(&phone.hello["device"]).to_string();
    for (answer, sent, left) in [(r#"{"ok":true}"#, 1, 1), (r#"{"ok":false,"gone":true}"#, 0, 0)] {
        let (url, got) = post_box(answer);
        let push = Push { id: "A".repeat(22), key: noise::b64(&[9; 32]), url: None, direct: None };
        d.link.kept().devices.lock().set_push(&id, Some(push));
        let (link, note) = (d.link.clone(), mail::Note { title: "끝났어요".into(), body: "보고서".into(), ..Default::default() });
        let n = tokio::task::spawn_blocking(move || mail::send_to(&link, &note, &url)).await.unwrap();
        let letter = got.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!letter.to_string().contains("보고서"));
        let opened: Value = serde_json::from_slice(&open_note(&[9; 32], st(&letter["c"]))).unwrap();
        assert_eq!(opened, json!({"title": "끝났어요", "body": "보고서"}));
        assert_eq!((n, d.link.listening().len()), (sent, left));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_registration_delivers_the_original_alert_once_under_seal() {
    let d = desk();
    let mut phone = d.paired(ME).await;
    let id = st(&phone.hello["device"]).to_string();
    let push = |wake| Push {
        id: "A".repeat(22),
        key: noise::b64(&[9; 32]),
        url: None,
        direct: Some(serde_json::from_value(json!({"token":"ab".repeat(32), "topic":"app.test", "sandbox":true, "wake":wake})).unwrap()),
    };
    d.link.kept().devices.lock().set_push(&id, Some(push(false)));
    // 중계가 첫 보냄만 거절하는 경우를 흉내 낸다.
    let (url, got) = post_box("first-expired");
    let link = d.link.clone();
    let task = tokio::task::spawn_blocking(move || {
        let note = mail::Note { title: "시험".into(), body: "보호할 내용".into(), ..Default::default() };
        mail::send_to(&link, &note, &url)
    });
    let reply = tokio::time::timeout(Duration::from_secs(8), phone.hear()).await.unwrap();
    let Some(Said::Json(ask)) = reply else { panic!("다시 등록을 요청하지 않았다") };
    assert_eq!(ask["failed_alert"], "A".repeat(22));
    d.link.kept().devices.lock().set_push(&id, Some(push(true)));
    assert_eq!(task.await.unwrap(), 1);
    assert_eq!(got.recv().unwrap()["kind"], "alert");
    let fresh = got.recv().unwrap();
    assert_eq!(fresh["kind"], "silent");
    assert!(!fresh.to_string().contains("보호할 내용"));
    let opened: Value = serde_json::from_slice(&open_note(&[9; 32], st(&fresh["c"]))).unwrap();
    assert_eq!(opened["body"], "보호할 내용");
    assert!(opened["data"]["_phoneAlert"]["id"].is_string());
    assert!(got.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn push_requires_a_saved_ticket_and_a_late_error_cannot_remove_its_replacement() {
    let d = desk();
    let mut phone = d.paired(ME).await;
    let id = st(&phone.hello["device"]).to_string();
    let mut saved = vec![];
    for (seq, letter, ok) in [(1, "A", true), (2, "", false), (3, "B", true)] {
        let msg = json!({"t": "push", "seq": seq, "push_id": letter.repeat(22), "key": noise::b64(&[9; 32])});
        phone.say(frames::json(&msg)).await;
        let Some(Said::Json(reply)) = phone.hear().await else { panic!("등록 답이 없다") };
        assert_eq!(Value::Object(reply), json!({"t": "push_ok", "ok": ok, "seq": seq}));
        saved.push(d.link.listening()[0].1.clone());
    }
    assert_eq!(saved[0], saved[1]);
    assert!(!d.link.lost_push(&id, &saved[0], true));
    assert_eq!(d.link.listening()[0].1, saved[2]);
    assert!(d.link.lost_push(&id, &saved[2], true));
    let Some(Said::Json(ask)) = phone.hear().await else { panic!("재등록 요청이 없다") };
    assert_eq!(ask["t"], "push_needed");
    assert_eq!(ask["failed_alert"], saved[2].id);
    assert!(d.link.listening().is_empty());
}

fn far_desk() -> Desk {
    let mut far = desk();
    far.link = Arc::new(Link::new(crate::temp::folder("link-far"))); // 자료 폴더가 하나뿐인 시험에서도 열쇠는 서로 다르게
    far
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn the_first_mac_can_join_directly_even_when_the_host_uses_a_relay() {
    let far = far_desk();
    conf::patch("link", json!({"relay": "http://127.0.0.1:9", "lan_bind": "127.0.0.1", "lan_port": 8968, "bonjour": false})).unwrap();
    assert!(relay::may_dial() && !far.link.paired());
    let issue = |computer| far.link.start_pairing(&far.app, computer);
    let direct = |p: &Value| st(&p["qr"]).contains("&l=127.0.0.1:");
    let phone = issue(false);
    assert!(!direct(&phone) && !st(&phone["qr"]).contains("&until="), "폰 QR 은 전과 같다");
    let first = issue(true);
    assert!(direct(&first));
    far.link.cancel_pairing(&far.app);
    assert!(far.link.door.lock().port.is_none());
    conf::patch("link", json!({"lan": false})).unwrap();
    assert!(!direct(&issue(true)), "직접 연결을 끈 설정을 지킨다");
    conf::patch("link", json!({"lan": true})).unwrap();
    let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store());
    let join = |ticket: Value| {
        let a = app.clone();
        tokio::task::spawn_blocking(move || crate::http::test_call(&a, "POST", "/peers", json!({"qr": ticket["qr"]})))
    };
    let hours_ago = |hours: f64| {
        clock::stand_at(now() - hours * 3600.0);
        let p = issue(true);
        clock::back();
        p
    };
    let expired = hours_ago(25.0);
    assert!(far.link.pairing().is_null());
    assert_eq!(join(expired).await.unwrap().0, 410);
    let next = hours_ago(4.0);
    let shown = far.link.pairing();
    assert!((int(&shown["expires_in"]) - 72000).abs() < 3);
    assert!(shown["qr"] == next["qr"], "다시 봐도 같은 기한이다");
    assert!(matches!(join(first).await.unwrap().0, 403 | 502), "거둔 주소는 다시 쓸 수 없다");
    assert!(!far.link.paired());
    let (code, reply) = join(next.clone()).await.unwrap();
    assert_eq!(code, 200);
    assert_eq!(reply["peer"]["via"], "lan");
    assert!(far.link.pairing().is_null());

    let fresh = issue(true);
    assert_eq!(join(next).await.unwrap().0, 200, "이미 허용한 컴퓨터는 다시 연결된다");
    assert!(far.link.pairing()["qr"] == fresh["qr"], "예전 주소로 다시 연결해도 새 대기는 그대로다");
    let used = word(&fresh["qr"]);
    assert_eq!(join(fresh).await.unwrap().0, 200);
    assert!(far.link.pairing().is_null(), "이미 허용한 컴퓨터도 새 주소를 쓰면 대기가 끝난다");
    assert_eq!(far.call([6; 32], json!({"v": 1, "pair": used})).await.hello["why"], "pair-expired");
}

/// 같은 Wi-Fi 의 문까지 연 다른 plop 하나와 그 연결 글.
async fn other_computer() -> (Desk, String) {
    let far = far_desk();
    let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = door.local_addr().unwrap();
    far.link.kept();
    tokio::spawn(lan::stand(far.app.clone(), far.link.clone(), door));
    crate::threads::open(&far.app.store, None, "그쪽의 일");
    let word = far.ticket();
    let home = far.link.home();
    let qr = format!("plop://pair#v=1&k={}&r={}&t={word}&u=http://127.0.0.1:9&n=x&l={at}", noise::b64(&home.public), home.room);
    (far, qr)
}

/// 진짜 웹소켓으로 이 컴퓨터 안의 다른 plop 에 붙는다: 붙이기, 함께 보기, 그쪽에 맡기기, 그쪽에서 끊기.
#[tokio::test(flavor = "multi_thread")]
async fn another_computer_is_joined_seen_and_given_work() {
    let (far, qr) = other_computer().await;
    let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store()); // 두 컴퓨터가 한 자료를 쓰지 않게

    // 이 시험은 두 서버의 시작 절차를 생략한다. 평소처럼 양쪽에 접수 기록을 준비한다.
    for store in [&app.store, &far.app.store] {
        crate::talk::once::start(store);
    }
    let ask = |m: &'static str, p: String, body: Value| {
        let app = app.clone();
        async move { tokio::task::spawn_blocking(move || crate::http::test_call(&app, m, &p, body)).await.unwrap() }
    };
    let (code, v) = ask("POST", "/peers".into(), json!({"qr": qr})).await;
    let peer = v["peer"].clone();
    assert_eq!((code, &peer["online"], &peer["via"], &peer["computer"]["os"]), (200, &json!(true), &json!("lan"), &json!(crate::peers::os())), "{v}");
    let name = st(&peer["name"]).to_string();
    assert_eq!(ask("GET", "/state".into(), json!({})).await.1["macs"][0]["name"], name.as_str());
    let (code, _) = ask("POST", "/peers".into(), json!({"qr": qr})).await;
    assert_eq!(code, 200, "이미 아는 기기는 표 없이도 받는다");
    assert_eq!(ask("GET", "/peers".into(), json!({})).await.1["peers"].as_array().unwrap().len(), 1);

    let count = |a: &A| a.store.q("SELECT id FROM entries", []).len() + a.store.q("SELECT id FROM mine", []).len() + a.store.q("SELECT id FROM talk", []).len();
    let before = count(&far.app);
    let (code, v) = ask("POST", "/capture".into(), json!({"text": "할 일: 화분에 물 주기", "mode": "task", "mac": name})).await;
    assert_eq!((code, &v["mac"]), (200, &json!(name)), "{v}");
    assert_eq!((count(&far.app) > before, count(&app)), (true, 0), "그쪽에만 적힌다");
    // 같은 실제 통로에서, 접수한 뒤 첫 답이 보내는 쪽에 기록되지 않은 상황도 확인한다.
    let sent = json!({"text":"할 일: 화분에 물 주기","mode":"task","mac":name,"rid":"real-lan-1"});
    let (code, got) = ask("POST", "/capture".into(), sent.clone()).await;
    assert_eq!(code, 200, "{got}");
    let after = count(&far.app);
    assert_eq!(app.store.x("DELETE FROM capture_receipts WHERE rid='real-lan-1'", []), 1);
    assert_eq!(app.store.x("UPDATE capture_routes SET state='checking' WHERE rid='real-lan-1'", []), 1);
    assert_eq!(ask("POST", "/capture".into(), sent).await, (200, got));
    assert_eq!(count(&far.app), after, "접수만 조회하고 한 번 더 맡기지 않는다");
    assert_eq!(ask("POST", "/capture".into(), json!({"text": "아무 말", "mac": "없는 컴퓨터"})).await.0, 404);
    let (code, _) = ask("POST", "/capture".into(), json!({"text": "이어서", "mac": name, "thread": 1})).await;
    assert_eq!(code, 409, "스레드 번호는 컴퓨터마다 다르다");

    // 그쪽의 기기 목록에서 끊으면 더 받지 않는다
    let id = far.link.kept().devices.lock().list[0].id.clone();
    far.link.kept().devices.lock().remove(&id);
    let (code, v) = ask("POST", "/capture".into(), json!({"text": "아무 말", "mac": name})).await;
    assert!(code == 502 && st(&v["error"]).contains("지워졌어요"), "{v}");
    let path = format!("/peers/{}/forget", url_part(&name));
    assert_eq!(ask("POST", path.clone(), json!({})).await.1["peers"], json!([]));
    assert_eq!(ask("POST", path, json!({})).await.0, 404);
}

/// 다른 컴퓨터의 화면을 여는 문에 브라우저처럼 묻는다 → (번호, 머리글, 몸의 앞 most 바이트).
async fn knock(url: &str, cookie: &str, most: usize) -> (u16, axum::http::HeaderMap, Vec<u8>) {
    let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let (host, port, path) = (host.to_string(), host.rsplit_once(':').unwrap().1.to_string(), path.to_string());
    let cookie = cookie.to_string();
    let asked = move || {
        let agent =
            ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).timeout_global(Some(Duration::from_secs(20))).build().new_agent();
        let r = agent.get(format!("http://127.0.0.1:{port}/{path}")).header("host", &host).header("cookie", &cookie).call().unwrap();
        let (head, body) = r.into_parts();
        let mut got = vec![];
        body.into_reader().take(most as u64).read_to_end(&mut got).unwrap();
        (head.status.as_u16(), head.headers, got)
    };
    tokio::task::spawn_blocking(asked).await.unwrap()
}

/// 한 번짜리 주소로 들어가면 그 컴퓨터의 화면, 소식, 큰 파일이 이 컴퓨터에서 열리고, 열쇠가 없으면 아무것도 보이지 않는다.
#[tokio::test(flavor = "multi_thread")]
async fn the_screen_of_another_computer_opens_here() {
    let (_far, qr) = other_computer().await;
    let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store());
    let (a, body) = (app.clone(), json!({"qr": qr}));
    let v = tokio::task::spawn_blocking(move || crate::http::test_call(&a, "POST", "/peers", body)).await.unwrap().1;
    let name = st(&v["peer"]["name"]).to_string();
    let url = crate::peers::screen::open(&app, &name).ok().unwrap();
    let home = crate::peers::screen::home(&app, &name).ok().unwrap();
    let at = |p: &str| format!("{home}{p}");
    assert_eq!(crate::peers::screen::at(&app, &at("/#open=thread:1")), Some(name.clone()));
    assert_eq!(crate::peers::screen::at(&app, "http://plop-0123456789.localhost:1/"), None);
    assert_eq!(knock(&at("/health"), "", 999).await.0, 401);

    let (code, h, _) = knock(&url, "", 0).await;
    assert_eq!((code, h["location"].to_str().unwrap()), (302, "/"));
    let cookie = h["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
    assert_eq!(knock(&url, "", 999).await.0, 401, "한 번만 쓴다");
    let lent = crate::peers::screen::lend(&app, &at("/done/3?x=1#open=a")).unwrap();
    assert_eq!(knock(&lent, "", 0).await.1["location"].to_str().unwrap(), "/done/3?x=1#open=a");
    let astray = format!("{}&to=%2F%2Fevil.example", crate::peers::screen::open(&app, &name).ok().unwrap());
    assert_eq!(knock(&astray, "", 0).await.1["location"].to_str().unwrap(), "/");

    let (code, h, page) = knock(&at("/"), &cookie, 200_000).await;
    assert!(code == 200 && h["content-type"].to_str().unwrap().starts_with("text/html") && !page.is_empty());
    // 끝나지 않는 소식을 듣는 동안에도 큰 파일이 온다
    let (events, big) = (at("/events"), at("/test/big"));
    let (news, file) = tokio::join!(knock(&events, &cookie, 12), knock(&big, &cookie, BIG * 2));
    assert_eq!((news.0, &news.2[..]), (200, &b"event: state"[..]));
    assert!(file.2.len() == BIG && file.2.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
    assert_eq!(knock(&at("/internal/link"), &cookie, 999).await.0, 403, "그 컴퓨터 안에서만 쓰는 주소는 여기서도 닫혀 있다");
    let elsewhere = at("/health").replacen("plop-", "plop-0", 1);
    assert_eq!(knock(&elsewhere, &cookie, 999).await.0, 403);
}

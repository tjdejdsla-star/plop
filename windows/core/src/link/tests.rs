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
    _one: parking_lot::MutexGuard<'static, ()>,
}

/// 큰 파일의 자리.
#[derive(Default)]
struct Big(OnceLock<PathBuf>);

/// 주소 몇 개를 더한 plop. 연결은 켜지 않아 바깥에 닿지 않는다.
fn desk() -> Desk {
    let one = conf::ONE_BY_ONE.lock();
    let dir = std::env::temp_dir().join(format!("plop-link-{}", token(8)));
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.bin");
    std::fs::write(&big, (0..BIG).map(|i| (i % 251) as u8).collect::<Vec<u8>>()).unwrap();
    conf::use_data(&dir);
    let mut app = App::new(tokio::runtime::Handle::current()).unwrap();
    let r = &mut Arc::get_mut(&mut app).unwrap().router;
    r.get("/test/big", |app, _| {
        let path = app.of::<Big>().0.get().cloned().unwrap_or_default();
        Ok(Reply::File(FileReply { path, ctype: "video/mp4".into(), ..Default::default() }))
    });
    r.post("/test/echo", |_, rq| Ok(json!({"n": rq.raw.len(), "sum": sha256_hex(&rq.raw)}).into()));
    app.of::<Big>().0.set(big).unwrap();
    Desk { app, link: Arc::new(Link::new(dir)), _one: one }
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
        *self.link.ticket.lock() = Some(Ticket::new());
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

#[tokio::test(flavor = "multi_thread")]
async fn phones_must_pair_again_when_the_key_did_not_move_along() {
    let d = desk();
    d.paired(ME).await;
    let again = || Link::new(d.link.dir.parent().unwrap().into());
    assert_eq!(again().device_list().len(), 1);
    crate::os::secret_del(&d.link.home().secret);
    let moved = again();
    assert!(moved.device_list().is_empty() && !moved.needed());
    assert_eq!(st(&moved.log.last(1)[0]["text"]), "이 PC 의 열쇠가 바뀌어 폰을 다시 연결해야 해요");
    assert!(again().home().public == moved.home().public);
}

/// 알림을 한 번 받아 정해 둔 답을 주는 중계 흉내.
fn post_box(answer: &'static str) -> (String, std::sync::mpsc::Receiver<Value>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, mut raw, mut buf) = (s.unwrap(), vec![], [0; 4096]);
            let body = loop {
                let n = s.read(&mut buf).unwrap();
                raw.extend(&buf[..n]);
                let text = String::from_utf8_lossy(&raw).to_string();
                if let Some(v) = text.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()) {
                    break v;
                }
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
        let push = Push { id: "A".repeat(22), key: noise::b64(&[9; 32]), url: None };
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

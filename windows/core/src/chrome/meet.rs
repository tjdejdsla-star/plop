//! 웹 스토어에서 깐 확장을 처음 만나는 자리(/chrome/meet).
//!
//! 스토어의 확장에는 plop 의 공개 열쇠를 미리 넣어 둘 수 없다. 여기서 서로의 열쇠를 주고받고, 거기서 나온 여섯 자리 숫자를
//! plop 과 확장이 함께 보인다. 사람이 두 숫자가 같은지 보고 양쪽에서 누르면, 확장이 그 열쇠를 적고 여느 때처럼 이어 온다(line).
//! 한쪽에서만 누르게 하면 다른 쪽은 사람이 무엇을 보았는지 알 수 없다. plop 은 여기서 누르기 전에는 전에 이은 확장을 그대로 둔다.
//!
//! 확장 {card: 제 열쇠와 소금의 지문} → plop {home, salt} → 확장 {key, salt} → (plop 에서 누르면) plop {sure}
//! 확장이 지문을 먼저 대므로, 사이에 낀 프로그램은 숫자를 보고 나서 열쇠를 고를 수 없다. 한 번에 백만 가운데 하나를 맞혀야 하고,
//! 받는 창이 열린 동안 몇 번만 받는다.
use super::line::next;
use super::Link;
use crate::http::Socket;
use crate::link::noise::{b64, random, raw32, same, Raw};
use crate::prelude::*;
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use x25519_dalek::{PublicKey, StaticSecret};

const SWAP: Duration = Duration::from_secs(10);
/// 사용자가 눌렀는지 이만큼마다 본다
const LOOK: Duration = Duration::from_millis(500);
const TRIES: u8 = 8;

/// '연결하기'를 누른 동안 여는 문.
#[derive(Default)]
pub struct Gate {
    /// 새 확장을 받는 것이 끝나는 때. 하나를 받으면 닫는다
    pub until: f64,
    /// 웹 스토어에서 깐 확장을 받을 때 쓸 plop 의 새 열쇠. 폴더의 확장을 받을 때는 없다
    pub home: Option<Raw>,
    met: Option<Met>,
    tries: u8,
}

/// 만난 확장.
struct Met {
    key: Raw,
    /// 두 화면에 함께 보일 숫자
    code: String,
    /// 사용자가 plop 에서 같다고 눌렀다
    sure: bool,
}

impl Gate {
    pub fn open(seconds: f64, store: bool) -> Gate {
        Gate { until: now() + seconds, home: store.then(random), ..Gate::default() }
    }

    pub fn waiting(&self) -> bool {
        self.until > now()
    }

    /// 새로 만나도 되면 쓸 열쇠. 숫자를 보이는 동안에는 다른 것을 받지 않는다: 보던 숫자가 바뀌지 않게.
    fn take(&mut self) -> Option<Raw> {
        if !self.waiting() || self.met.is_some() || self.home.is_none() {
            return None;
        }
        self.tries += 1;
        if self.tries > TRIES {
            *self = Gate::default();
        }
        self.home
    }

    /// 두 화면에 보일 숫자와, plop 에서 눌렀는지.
    pub fn code(&self) -> Option<(String, bool)> {
        self.met.as_ref().filter(|_| self.waiting()).map(|m| (m.code.clone(), m.sure))
    }

    /// 사용자가 보던 숫자가 같다고 했다. 그 사이 바뀐 숫자면 아니다.
    pub fn same(&mut self, code: &str) -> bool {
        let met = self.met.as_mut().filter(|m| m.code == code);
        met.map(|m| m.sure = true).is_some()
    }

    /// 사람이 숫자를 보고 받기로 한 그 확장인가.
    pub fn chose(&self, key: &Raw) -> bool {
        self.waiting() && self.met.as_ref().is_some_and(|m| m.sure && m.key == *key)
    }
}

fn mix(name: &str, parts: &[&Raw]) -> Raw {
    let start = Sha256::new().chain_update(name);
    parts.iter().fold(start, |sum, p| sum.chain_update(p)).finalize().into()
}

/// 두 화면에 함께 보일 숫자. 확장의 connect.js 와 셈이 같다.
fn digits(home: &Raw, key: &Raw, theirs: &Raw, ours: &Raw) -> String {
    let sum = mix("plop-chrome-code/1", &[home, key, theirs, ours]);
    let n = sum[..6].iter().fold(0u64, |n, b| n << 8 | u64::from(*b)) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

async fn hear(ws: &mut Socket) -> Option<Value> {
    next(ws).await.map(|b| parse(&String::from_utf8_lossy(&b)))
}

/// 열쇠를 주고받는다. 되면 만난 확장의 열쇠.
async fn swap(link: &Link, ws: &mut Socket) -> Option<Raw> {
    let card = raw32(st(&hear(ws).await?["card"]))?;
    let secret = link.gate.lock().take()?;
    let (home, ours) = (PublicKey::from(&StaticSecret::from(secret)).to_bytes(), random());
    ws.send(Message::binary(json!({"home": b64(&home), "salt": b64(&ours)}).to_string())).await.ok()?;
    let v = hear(ws).await?;
    let (key, theirs) = (raw32(st(&v["key"]))?, raw32(st(&v["salt"]))?);
    if !same(&mix("plop-chrome-card/1", &[&key, &theirs]), &card) {
        return None;
    }
    let mut gate = link.gate.lock();
    if gate.home != Some(secret) || gate.met.is_some() || !gate.waiting() {
        return None; // 그 사이 다시 열었거나 다른 것이 먼저 왔다
    }
    gate.met = Some(Met { key, code: digits(&home, &key, &theirs, &ours), sure: false });
    Some(key)
}

/// 확장의 화면이 열려 있는 동안 숫자를 보인다. 닫으면 숫자도 거둔다.
pub async fn talk(app: A, mut ws: Socket) {
    let link = app.of::<Link>();
    if let Some(key) = timeout(SWAP, swap(&link, &mut ws)).await.ok().flatten() {
        let mine = |g: &Gate| g.met.as_ref().is_some_and(|m| m.key == key);
        let mut told = false;
        let state = || {
            let gate = link.gate.lock();
            (mine(&gate) && gate.waiting(), gate.chose(&key))
        };
        while let (true, sure) = state() {
            if sure && !told {
                told = ws.send(Message::binary(r#"{"sure":true}"#)).await.is_ok();
            }
            if !matches!(timeout(LOOK, ws.next()).await, Err(_) | Ok(Some(Ok(Message::Ping(_) | Message::Pong(_))))) {
                break;
            }
        }
        let mut gate = link.gate.lock();
        if mine(&gate) {
            gate.met = None;
        }
    }
    let _ = ws.close(None).await;
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dial_as, heard, knock_on, Ws};
    use super::super::{folder, linked, paired, ready, Way, DOOR, KEY, MEET, ORIGIN, STORE};
    use super::*;
    use crate::os;

    #[test]
    fn the_number_is_the_same_as_in_the_extension() {
        let k = |n: u8| [n; 32];
        assert_eq!(b64(&mix("plop-chrome-card/1", &[&k(2), &k(3)])), "AMIVAyIUUq0epXCbUZCxhKDFt7ywiseBFF5XEm2AU2g");
        assert_eq!(digits(&k(1), &k(2), &k(3), &k(4)), "001 715");
    }

    #[test]
    fn a_program_in_the_middle_gets_only_a_few_guesses() {
        let mut g = Gate::open(600.0, true);
        assert_eq!((0..100).filter(|_| g.take().is_some()).count(), usize::from(TRIES));
        assert!(!g.waiting(), "다 쓰면 닫는다");
        assert!(Gate::open(600.0, false).take().is_none(), "폴더의 확장을 기다릴 때는 만나지 않는다");
        assert!(Gate::open(-1.0, true).take().is_none());
        let mut met = Gate::open(600.0, true);
        met.met = Some(Met { key: [1; 32], code: "123 456".into(), sure: false });
        assert!(met.take().is_none() && met.code().is_some(), "숫자를 보이는 동안 다른 것이 바꾸지 못한다");
        assert!(!met.same("123 457") && !met.chose(&[1; 32]));
        assert!(met.same("123 456") && met.chose(&[1; 32]) && !met.chose(&[2; 32]));
    }

    /// 스토어의 확장처럼 열쇠를 주고받는다. (plop 의 열쇠, 확장이 셈한 숫자, 줄)
    async fn greet(port: u16, me: &Raw) -> Option<(Raw, String, Ws)> {
        let mut ws = dial_as(port, MEET, &origin()).await?;
        let (key, salt) = (PublicKey::from(&StaticSecret::from(*me)).to_bytes(), random());
        let say = |v: Value| Message::binary(v.to_string());
        ws.send(say(json!({"card": b64(&mix("plop-chrome-card/1", &[&key, &salt]))}))).await.ok()?;
        let v = parse(&String::from_utf8(heard(&mut ws).await?).unwrap());
        let (home, theirs) = (raw32(st(&v["home"])).unwrap(), raw32(st(&v["salt"])).unwrap());
        ws.send(say(json!({"key": b64(&key), "salt": b64(&salt)}))).await.ok()?;
        Some((home, digits(&home, &key, &salt, &theirs), ws))
    }

    fn origin() -> String {
        format!("chrome-extension://{STORE}")
    }

    /// plop 이 숫자를 보일 때까지.
    async fn shown(app: &A) -> String {
        for _ in 0..100 {
            if let Some((code, _)) = app.of::<Link>().gate.lock().code() {
                return code;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("숫자가 나오지 않음");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_extension_from_the_store_is_linked_only_after_a_person_compared_the_numbers() {
        let _d = crate::temp::data("chrome-meet");
        let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store());
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = door.local_addr().unwrap().port();
        app.opened_at(port);
        tokio::spawn(crate::http::serve(app.clone(), door));
        let link = app.of::<Link>();
        let (me, other): (Raw, Raw) = (random(), random());
        let come =
            |me: Raw, home: Raw, talk: i64| async move { knock_on(dial_as(port, DOOR, &origin()).await.unwrap(), me, home, json!({"talk": talk})).await };
        os::secret_set(KEY, &[7; 32]).unwrap(); // 전에 이은 것

        assert!(greet(port, &me).await.is_none(), "연결하기를 누르지 않았다");
        *link.gate.lock() = Gate::open(600.0, true);
        assert!(dial_as(port, MEET, ORIGIN).await.is_none(), "폴더의 확장은 이 문으로 오지 않는다");
        let (home, code, _ws) = greet(port, &me).await.unwrap();
        assert_eq!(shown(&app).await, code, "두 화면의 숫자가 같다");
        assert!(come(me, home, 1).await.is_none(), "plop 에서 누르기 전");
        assert_eq!(os::secret_get(KEY).unwrap(), [7; 32], "누르기 전에는 전에 이은 것을 그대로 둔다");
        assert!(!link.gate.lock().same("000 000x") && link.gate.lock().same(&code));
        assert!(come(other, home, 1).await.is_none(), "숫자를 보인 확장이 아니다");
        assert!(come(me, home, 1).await.is_some());
        assert!(linked(&app) && ready(&app) && paired() == Some((PublicKey::from(&StaticSecret::from(me)).to_bytes(), Way::Store)));
        assert!(!link.gate.lock().waiting(), "하나를 받으면 닫는다");

        assert!(come(me, home, 1).await.is_some(), "아는 확장은 언제든");
        assert!(come(me, home, 0).await.is_none(), "말의 판이 옛것");
        let posing = knock_on(dial_as(port, DOOR, ORIGIN).await.unwrap(), me, home, json!({"mark": folder::mark()})).await;
        assert!(posing.is_none(), "다른 데서 깐 확장이 그 열쇠를 대도 받지 않는다");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_number_is_gone_when_the_page_of_the_extension_closes() {
        let _d = crate::temp::data("chrome-meet-gone");
        let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store());
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = door.local_addr().unwrap().port();
        app.opened_at(port);
        tokio::spawn(crate::http::serve(app.clone(), door));
        let link = app.of::<Link>();
        *link.gate.lock() = Gate::open(600.0, true);
        let (_, first, ws) = greet(port, &random()).await.unwrap();
        assert_eq!(shown(&app).await, first);
        drop(ws);
        for _ in 0..100 {
            if link.gate.lock().code().is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(link.gate.lock().code().is_none() && !link.gate.lock().same(&first));
        let (_, _, _ws) = greet(port, &random()).await.unwrap();
        assert_ne!(shown(&app).await, first);
    }
}

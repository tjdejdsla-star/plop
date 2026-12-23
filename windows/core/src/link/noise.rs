//! 폰과 이 PC 만 아는 열쇠로 잠그는 부분(server/linkcrypto.py). Noise_IK_25519_ChaChaPoly_SHA256 을 그대로 따른다.
//!
//! 폰은 QR 로 이 PC 의 공개 열쇠를 미리 안다. 첫 말에 제 열쇠를 잠가 보내고, 이 PC 는 그것이 짝지은 목록에 있는지 본다.
//! 연결마다 새 열쇠라 지난 대화가 새지 않는다. 앱과 바이트까지 같은지는 link/tests/vectors.json 으로 확인한다.
use base64::engine::general_purpose::{URL_SAFE_NO_PAD, URL_SAFE_NO_PAD_INDIFFERENT};
use base64::Engine;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

/// 꼭 32바이트라 그대로 첫 h 가 된다.
const PROTOCOL: &[u8; 32] = b"Noise_IK_25519_ChaChaPoly_SHA256";
const PROLOGUE: &[u8] = b"plop-link/1";
const NOTE_AD: &[u8] = b"plop-push/1";
const TAG: usize = 16;
const MAX: usize = 65535;

pub type Raw = [u8; 32];

/// 잠금이 맞지 않는 까닭. 이 연결은 끊어야 한다.
#[derive(Debug, PartialEq)]
pub struct Broken(pub &'static str);

// ---------------------------------------------------------------- 작은 도구
pub fn b64(raw: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(raw)
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD_INDIFFERENT.decode(s.trim()).ok()
}

pub fn raw32(s: &str) -> Option<Raw> {
    unb64(s)?.try_into().ok()
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("컴퓨터가 난수를 주지 않아요");
    b
}

/// 걸린 시간으로 글자를 맞혀 보지 못하게 끝까지 견준다.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn mac(key: &[u8], parts: &[&[u8]]) -> Raw {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC 열쇠 길이는 자유롭다");
    parts.iter().for_each(|p| m.update(p));
    m.finalize().into_bytes().into()
}

fn hkdf(ck: &Raw, secret: &[u8]) -> (Raw, Raw) {
    let temp = mac(ck, &[secret]);
    let one = mac(&temp, &[&[1]]);
    let two = mac(&temp, &[&one, &[2]]);
    (one, two)
}

/// 중계에서 만나는 방 이름. 방 열쇠를 모르면 짐작할 수 없다.
pub fn room(token: &[u8]) -> String {
    const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let sum = Sha256::new().chain_update(b"plop-room/1").chain_update(token).finalize();
    let bit = |i: usize| (sum[i / 8] >> (7 - i % 8)) & 1;
    (0..26).map(|c| LETTERS[(0..5).fold(0, |n, b| n << 1 | bit(c * 5 + b)) as usize] as char).collect()
}

/// 기기 번호. 폰의 공개 열쇠에서 나와 늘 같다.
pub fn device(public: &Raw) -> String {
    let sum = Sha256::new().chain_update(b"plop-device/1").chain_update(public).finalize();
    b64(&sum)[..12].to_string()
}

// ---------------------------------------------------------------- 한 방향의 잠금
/// 몇 번째 글인지가 번호에 들어가서, 보낸 차례대로만 풀린다. 되풀이하거나 고친 글은 풀리지 않는다.
pub struct Lock {
    aead: ChaCha20Poly1305,
    n: u64,
}

impl Lock {
    fn new(key: Raw) -> Lock {
        Lock { aead: ChaCha20Poly1305::new(&key.into()), n: 0 }
    }

    fn nonce(&self) -> [u8; 12] {
        let mut b = [0; 12];
        b[4..].copy_from_slice(&self.n.to_le_bytes());
        b
    }

    fn seal_with(&mut self, aad: &[u8], msg: &[u8]) -> Result<Vec<u8>, Broken> {
        let out = self.aead.encrypt(&self.nonce().into(), Payload { msg, aad }).map_err(|_| Broken("seal failed"))?;
        self.n += 1;
        Ok(out)
    }

    fn open_with(&mut self, aad: &[u8], msg: &[u8]) -> Result<Vec<u8>, Broken> {
        let out = self.aead.decrypt(&self.nonce().into(), Payload { msg, aad }).map_err(|_| Broken("decrypt failed"))?;
        self.n += 1;
        Ok(out)
    }

    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, Broken> {
        self.seal_with(b"", plain)
    }

    pub fn open(&mut self, sealed: &[u8]) -> Result<Vec<u8>, Broken> {
        self.open_with(b"", sealed)
    }
}

// ---------------------------------------------------------------- 악수
/// 악수하는 동안 양쪽이 똑같이 섞어 가는 값.
struct Mix {
    h: Raw,
    ck: Raw,
    lock: Lock,
}

impl Mix {
    fn new(home: &PublicKey) -> Mix {
        let mut m = Mix { h: *PROTOCOL, ck: *PROTOCOL, lock: Lock::new([0; 32]) };
        m.hash(PROLOGUE);
        m.hash(home.as_bytes());
        m
    }

    fn hash(&mut self, data: &[u8]) {
        self.h = Sha256::new().chain_update(self.h).chain_update(data).finalize().into();
    }

    fn key(&mut self, mine: &StaticSecret, theirs: &PublicKey) -> Result<(), Broken> {
        let shared = mine.diffie_hellman(theirs);
        if !shared.was_contributory() {
            return Err(Broken("weak key"));
        }
        let (ck, key) = hkdf(&self.ck, shared.as_bytes());
        self.ck = ck;
        self.lock = Lock::new(key);
        Ok(())
    }

    fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, Broken> {
        let out = self.lock.seal_with(&self.h, plain)?;
        self.hash(&out);
        Ok(out)
    }

    fn open(&mut self, sealed: &[u8]) -> Result<Vec<u8>, Broken> {
        let out = self.lock.open_with(&self.h, sealed)?;
        self.hash(sealed);
        Ok(out)
    }

    /// (폰이 보내는 쪽, 이 PC 가 보내는 쪽)
    fn split(&self) -> (Lock, Lock) {
        let (a, b) = hkdf(&self.ck, b"");
        (Lock::new(a), Lock::new(b))
    }
}

fn public(raw: &[u8]) -> Result<PublicKey, Broken> {
    <Raw>::try_from(raw).map(PublicKey::from).map_err(|_| Broken("bad public key"))
}

/// 폰이 보낸 첫 말을 푼 것.
pub struct Hello {
    /// 폰의 공개 열쇠
    pub phone: Raw,
    pub said: Vec<u8>,
    once: PublicKey,
    mix: Mix,
}

/// 악수가 끝난 뒤.
pub struct Joined {
    /// 폰에 보낼 두 번째 말
    pub msg: Vec<u8>,
    pub tx: Lock,
    pub rx: Lock,
}

pub fn read(home: &StaticSecret, msg: &[u8]) -> Result<Hello, Broken> {
    if !(32 + 32 + TAG + TAG..=MAX).contains(&msg.len()) {
        return Err(Broken("bad handshake length"));
    }
    let mut mix = Mix::new(&PublicKey::from(home));
    let once = public(&msg[..32])?;
    mix.hash(once.as_bytes());
    mix.key(home, &once)?; // es
    let phone = public(&mix.open(&msg[32..80])?)?; // s
    mix.key(home, &phone)?; // ss
    let said = mix.open(&msg[80..])?;
    Ok(Hello { phone: phone.to_bytes(), said, once, mix })
}

impl Hello {
    pub fn answer(self, say: &[u8]) -> Result<Joined, Broken> {
        self.answer_with(StaticSecret::from(random::<32>()), say)
    }

    fn answer_with(mut self, once: StaticSecret, say: &[u8]) -> Result<Joined, Broken> {
        let mine = PublicKey::from(&once);
        self.mix.hash(mine.as_bytes()); // e
        self.mix.key(&once, &self.once)?; // ee
        self.mix.key(&once, &PublicKey::from(self.phone))?; // se
        let mut msg = mine.as_bytes().to_vec();
        msg.extend(self.mix.seal(say)?);
        let (rx, tx) = self.mix.split();
        Ok(Joined { msg, tx, rx })
    }
}

/// 거는 쪽의 악수. 다른 컴퓨터의 plop 에 붙을 때는 이 컴퓨터가 폰의 자리에 선다.
pub struct Caller {
    me: StaticSecret,
    once: StaticSecret,
    home: PublicKey,
    mix: Mix,
}

impl Caller {
    pub fn new(me: Raw, home: Raw) -> Caller {
        Caller::with(me, random(), home)
    }

    fn with(me: Raw, once: Raw, home: Raw) -> Caller {
        let home = PublicKey::from(home);
        Caller { me: StaticSecret::from(me), once: StaticSecret::from(once), home, mix: Mix::new(&home) }
    }

    pub fn hello(&mut self, say: &[u8]) -> Result<Vec<u8>, Broken> {
        let mut out = PublicKey::from(&self.once).as_bytes().to_vec();
        self.mix.hash(&out); // e
        self.mix.key(&self.once, &self.home)?; // es
        out.extend(self.mix.seal(PublicKey::from(&self.me).as_bytes())?); // s
        self.mix.key(&self.me, &self.home)?; // ss
        out.extend(self.mix.seal(say)?);
        Ok(out)
    }

    /// (받는 쪽이 한 말, 보내는 잠금, 받는 잠금)
    pub fn join(mut self, msg: &[u8]) -> Result<(Vec<u8>, Lock, Lock), Broken> {
        if !(32 + TAG..=MAX).contains(&msg.len()) {
            return Err(Broken("bad handshake length"));
        }
        let theirs = public(&msg[..32])?;
        self.mix.hash(&msg[..32]); // e
        self.mix.key(&self.once, &theirs)?; // ee
        self.mix.key(&self.me, &theirs)?; // se
        let said = self.mix.open(&msg[32..])?;
        let (tx, rx) = self.mix.split();
        Ok((said, tx, rx))
    }
}

// ---------------------------------------------------------------- 알림 봉투
/// 알림 하나를 그 폰만 열 수 있게 잠근다. 중계와 Apple 은 안을 못 본다.
pub fn seal_note(key: &Raw, plain: &[u8]) -> Result<String, Broken> {
    let nonce: [u8; 12] = random();
    let sealed = ChaCha20Poly1305::new(&(*key).into()).encrypt(&nonce.into(), Payload { msg: plain, aad: NOTE_AD }).map_err(|_| Broken("seal failed"))?;
    Ok(b64(&[&nonce[..], &sealed].concat()))
}

#[cfg(test)]
pub mod phone {
    //! 시험용 폰 쪽 악수.
    use super::*;

    pub struct Phone(Caller);

    impl Phone {
        pub fn new(me: Raw, once: Raw, home: Raw) -> Phone {
            Phone(Caller::with(me, once, home))
        }

        pub fn hello(&mut self, _: Raw, say: &[u8]) -> Vec<u8> {
            self.0.hello(say).unwrap()
        }

        /// (PC 가 한 말, 보내는 잠금, 받는 잠금)
        pub fn join(self, msg: &[u8]) -> (Vec<u8>, Lock, Lock) {
            self.0.join(msg).unwrap()
        }
    }

    pub fn open_note(key: &Raw, sealed: &str) -> Vec<u8> {
        let raw = unb64(sealed).unwrap();
        let nonce: [u8; 12] = raw[..12].try_into().unwrap();
        ChaCha20Poly1305::new(&(*key).into()).decrypt(&nonce.into(), Payload { msg: &raw[12..], aad: NOTE_AD }).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::phone::*;
    use super::*;
    use serde_json::Value;

    fn vectors() -> Value {
        serde_json::from_str(include_str!("../../../../link/tests/vectors.json")).unwrap()
    }

    fn hex(v: &Value) -> Vec<u8> {
        let s = v.as_str().unwrap();
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    fn key(v: &Value) -> Raw {
        hex(v).try_into().unwrap()
    }

    #[test]
    fn handshake_and_messages_match_the_shared_vectors() {
        let v = vectors();
        let mut phone = Phone::new(key(&v["phone_static_priv"]), key(&v["phone_ephemeral_priv"]), key(&v["mac_static_pub"]));
        let msg1 = phone.hello(key(&v["mac_static_pub"]), &hex(&v["payload1_hex"]));
        assert_eq!(msg1, hex(&v["msg1_hex"]));
        let home = StaticSecret::from(key(&v["mac_static_priv"]));
        let hello = read(&home, &msg1).unwrap();
        assert_eq!(hello.phone, key(&v["phone_static_pub"]));
        assert_eq!(hello.said, hex(&v["payload1_hex"]));
        let mut pc = hello.answer_with(StaticSecret::from(key(&v["mac_ephemeral_priv"])), &hex(&v["payload2_hex"])).unwrap();
        assert_eq!(pc.msg, hex(&v["msg2_hex"]));
        let (said, mut tx, mut rx) = phone.join(&pc.msg);
        assert_eq!(said, hex(&v["payload2_hex"]));
        for t in v["transport"].as_array().unwrap() {
            let (plain, sealed) = (hex(&t["plain_hex"]), hex(&t["cipher_hex"]));
            let to_phone = t["dir"].as_str().unwrap().starts_with("mac");
            let (from, to) = if to_phone { (&mut pc.tx, &mut rx) } else { (&mut tx, &mut pc.rx) };
            assert_eq!(from.seal(&plain).unwrap(), sealed);
            assert_eq!(to.open(&sealed).unwrap(), plain);
        }
    }

    #[test]
    fn room_and_note_match_the_shared_vectors() {
        let v = vectors();
        assert_eq!(room(&hex(&v["room"]["host_token_hex"])), v["room"]["room"].as_str().unwrap());
        let k = key(&v["note"]["key_hex"]);
        let note: Value = serde_json::from_slice(&open_note(&k, v["note"]["sealed"].as_str().unwrap())).unwrap();
        assert_eq!(note["title"], v["note"]["title"]);
        let mine = seal_note(&k, "새 글".as_bytes()).unwrap();
        assert_eq!(open_note(&k, &mine), "새 글".as_bytes());
    }

    #[test]
    fn a_changed_or_repeated_message_does_not_open() {
        let (mut a, mut b) = (Lock::new([7; 32]), Lock::new([7; 32]));
        let one = a.seal(b"one").unwrap();
        let mut bad = one.clone();
        bad[0] ^= 1;
        assert!(b.open(&bad).is_err());
        assert_eq!(b.open(&one).unwrap(), b"one");
        assert!(b.open(&one).is_err());
    }

    #[test]
    fn a_weak_or_short_first_message_is_refused() {
        let home = StaticSecret::from([9; 32]);
        assert_eq!(read(&home, &[0; 95]).err(), Some(Broken("bad handshake length")));
        assert_eq!(read(&home, &[0; 120]).err(), Some(Broken("weak key")));
    }
}

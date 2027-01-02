//! 웹 스토어에서 깐 확장을 처음 만나는 자리.
//!
//! 스토어의 확장에는 plop 의 공개 열쇠를 미리 넣어 둘 수 없어 Chrome 이 소개한다(native messaging). plop 이 Chrome 의 폴더에
//! 제 실행 파일을 적어 두면, Chrome 은 적힌 번호의 확장이 부를 때만 그것을 띄워 말을 건넨다. 그렇게 뜬 심부름꾼(main)이
//! 확장의 열쇠를 plop 에 전하고 plop 의 열쇠를 알려 준다. 그 뒤로는 여느 때처럼 확장이 이어 온다(line).
//!
//! plop 의 열쇠는 plop 만 꺼낼 수 있는 열쇠고리에서 읽는다. 포트로 오는 말은 믿지 않는다: plop 이 꺼진 사이 다른 프로그램이
//! 거기 앉아 있을 수 있다.
//!
//! plop 은 심부름꾼이 제 실행 파일이고, 그것을 띄운 것이 구글이 서명한 진짜 Chrome 인지 본다. 맡긴 일이 보낸 것은 문(guard)이
//! 막는다. 거기에 사용자가 plop 에서 연결을 누른 동안에만 받으므로, 다른 프로그램이 확장인 척할 수 없다.
use super::{Link, STORE};
use crate::command::line::Plop;
use crate::http::Peer;
use crate::link::noise::{b64, random, raw32, Raw};
use crate::prelude::*;
use crate::{conf, os};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use x25519_dalek::{PublicKey, StaticSecret};

/// 확장이 부르는 이름(worker.js)
const NAME: &str = "app.plop.chrome";
/// 연결을 누른 동안 쓰는 plop 의 새 열쇠와 끝나는 때(열쇠고리의 이름)
const ASKED: &str = "chrome:asked";
/// 열쇠 하나가 든 말보다 넉넉하게
const MOST: u32 = 4096;

/// '연결'을 누른 동안 여는 문.
#[derive(Default)]
pub struct Gate {
    /// 새 확장을 받는 것이 끝나는 때. 하나를 받으면 닫는다
    pub until: f64,
    /// 웹 스토어에서 깐 확장을 받을 때 쓸 plop 의 새 열쇠. 폴더의 확장을 받을 때는 없다
    pub home: Option<Raw>,
    /// Chrome 이 소개한 확장의 열쇠
    pub guest: Option<Raw>,
}

impl Gate {
    /// 폴더의 확장에게.
    pub fn open(seconds: f64) -> Gate {
        Gate { until: now() + seconds, ..Gate::default() }
    }

    /// 스토어의 확장에게. 새 열쇠를 심부름꾼이 읽을 곳에도 둔다.
    pub fn store(seconds: f64) -> Result<Gate, String> {
        let gate = Gate { home: Some(random()), ..Gate::open(seconds) };
        os::secret_fresh(ASKED, &[&gate.home.unwrap_or_default()[..], &gate.until.to_le_bytes()].concat()).map(|()| gate)
    }

    /// 닫는다. 새 열쇠도 버린다.
    pub fn close(&mut self) {
        os::secret_del(ASKED);
        *self = Gate::default();
    }

    pub fn waiting(&self) -> bool {
        self.until > now()
    }
}

// ---------------------------------------------------------------- Chrome 에 적어 두기
/// Chrome 이 소개할 프로그램을 찾는 파일.
pub fn card() -> PathBuf {
    chrome_home().join("NativeMessagingHosts").join(format!("{NAME}.json"))
}

fn chrome_home() -> PathBuf {
    conf::home().join("Library/Application Support/Google/Chrome")
}

/// Chrome 에 plop 의 자리를 적어 둔다. 실행 파일이 옮겨졌으면 고쳐 적는다. 따로 켠 사본은 진짜 plop 의 것을 건드리지 않는다.
pub fn introduce() {
    let real = cfg!(test) || !cfg!(feature = "practice") && conf::data() == conf::usual_data();
    let Some(me) = std::env::current_exe().ok().filter(|_| real && chrome_home().is_dir()) else { return };
    let text = json!({
        "name": NAME, "description": "plop", "path": me, "type": "stdio", "allowed_origins": [format!("chrome-extension://{STORE}/")],
    })
    .to_string();
    if std::fs::read_to_string(card()).ok().as_ref() != Some(&text) {
        if let Err(e) = crate::util::write_file(&card(), text.as_bytes()) {
            eprintln!("Chrome 에 plop 위치를 저장하지 못했어요: {e}");
        }
    }
}

// ---------------------------------------------------------------- 심부름꾼
/// Chrome 이 띄웠다. 말 하나를 plop 에 전하고 답을 돌려준다. 표준 출력에는 답만 적는다.
/// 띄운 쪽이 다른 자료나 다른 집을 가리키면 하지 않는다. 시험용으로 지은 것만 시험하는 plop 을 가리킬 수 있다.
pub fn main(origin: &str) -> i32 {
    let practice = cfg!(feature = "practice");
    if origin != format!("chrome-extension://{STORE}/") || !practice && (conf::is_copy() || !os::at_home()) {
        return 2;
    }
    let Some(said) = heard(&mut std::io::stdin().lock()) else { return 1 };
    let plop = if practice { Plop::find() } else { Plop::own() };
    let answer = match plop.post("/chrome/meet", &json!({"key": said["key"]})) {
        Ok(_) => asked().map_or(json!({"no": 409}), |home| json!({"home": home, "port": plop.port()})),
        Err(e) => json!({"no": e.status}),
    };
    i32::from(say(&mut std::io::stdout().lock(), &answer).is_err())
}

/// 연결을 누른 동안이면 plop 의 공개 열쇠.
fn asked() -> Option<String> {
    let kept = os::secret_get(ASKED).filter(|k| k.len() == 40)?;
    let (home, until): (Raw, [u8; 8]) = (kept[..32].try_into().ok()?, kept[32..].try_into().ok()?);
    (f64::from_le_bytes(until) > now()).then(|| b64(PublicKey::from(&StaticSecret::from(home)).as_bytes()))
}

/// Chrome 의 말은 길이(4바이트)와 JSON 이다.
fn heard(from: &mut impl Read) -> Option<Value> {
    let mut size = [0; 4];
    from.read_exact(&mut size).ok()?;
    let size = u32::from_ne_bytes(size);
    let mut text = vec![0; (size <= MOST).then_some(size)? as usize];
    from.read_exact(&mut text).ok()?;
    Some(parse(&String::from_utf8_lossy(&text)))
}

fn say(to: &mut impl Write, what: &Value) -> std::io::Result<()> {
    let text = what.to_string();
    to.write_all(&(text.len() as u32).to_ne_bytes())?;
    to.write_all(text.as_bytes())?;
    to.flush()
}

// ---------------------------------------------------------------- plop
/// 심부름꾼이 왔다. 사용자가 연결을 누른 동안이면 확장의 열쇠를 받아 둔다. plop 의 열쇠는 심부름꾼이 스스로 읽는다.
pub fn meet(app: &A, rq: &Rq) -> Res {
    let Some(host) = messenger(app, rq) else { return bad(403, "plop 의 Chrome 확장 프로그램만 사용할 수 있는 주소예요.") };
    let link = app.of::<Link>();
    *link.knocked.lock() = now();
    let Some(key) = raw32(st(&rq.json()?["key"])) else { return bad(400, "모르는 부탁이에요.") };
    if !link.gate.lock().waiting() {
        return bad(409, "plop 에서 연결을 눌러 주세요.");
    }
    if !os::parent(host).is_some_and(os::real_chrome) {
        return bad(403, "plop 의 Chrome 확장 프로그램만 사용할 수 있는 주소예요.");
    }
    let mut gate = link.gate.lock();
    if gate.home.is_none() || !gate.waiting() {
        return bad(409, "plop 에서 연결을 눌러 주세요.");
    }
    gate.guest = Some(key);
    Ok(json!({"ok": true}).into())
}

/// 이 요청을 보낸 plop 의 심부름꾼. 다른 프로그램이면 없다.
fn messenger(app: &A, rq: &Rq) -> Option<u32> {
    let Peer::Local(peer) = &rq.from else { return None };
    let os::Holder::Program(pid) = os::peer(peer.port(), app.port()) else { return None };
    os::program(pid).filter(|p| ours(p)).map(|_| pid)
}

fn ours(program: &Path) -> bool {
    if cfg!(test) {
        return program.file_name().is_some_and(|n| n == "plop-core"); // 시험하는 것은 plop-core 가 아니다
    }
    let real = |p: &Path| p.canonicalize().ok();
    std::env::current_exe().ok().is_some_and(|me| real(&me).is_some() && real(&me) == real(program))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dial_as, knock_on};
    use super::super::{folder, linked, paired, ready, Way, DOOR, KEY, ORIGIN};
    use super::*;

    #[test]
    fn words_go_to_and_from_chrome_with_their_length() {
        let mut sent = vec![];
        say(&mut sent, &json!({"key": "가"})).unwrap();
        assert_eq!(sent[..4], (sent.len() as u32 - 4).to_ne_bytes());
        assert_eq!(heard(&mut &sent[..]), Some(json!({"key": "가"})));
        assert_eq!(heard(&mut &sent[..6]), None, "끊긴 말");
        assert_eq!(heard(&mut &[255u8; 64][..]), None, "너무 긴 말");
        assert_eq!(main("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"), 2);
    }

    #[test]
    fn chrome_is_told_where_plop_is_and_which_extension_may_call_it() {
        let _d = crate::temp::data("chrome-card");
        introduce();
        assert!(!card().exists(), "Chrome 이 없는 컴퓨터");
        std::fs::create_dir_all(chrome_home()).unwrap();
        introduce();
        let v = parse(&std::fs::read_to_string(card()).unwrap());
        assert_eq!((st(&v["name"]), st(&v["type"])), (NAME, "stdio"));
        assert_eq!(v["allowed_origins"], json!([format!("chrome-extension://{STORE}/")]));
        assert!(Path::new(st(&v["path"])).is_absolute());
        assert!(include_str!("extension/worker.js").contains(NAME));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_the_extension_chrome_introduced_is_linked() {
        let _d = crate::temp::data("chrome-meet");
        let app = App::with(tokio::runtime::Handle::current(), crate::store::memory_store());
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = door.local_addr().unwrap().port();
        app.opened_at(port);
        tokio::spawn(crate::http::serve(app.clone(), door));
        let link = app.of::<Link>();
        let (me, other): (Raw, Raw) = (random(), random());
        let public = |k: &Raw| PublicKey::from(&StaticSecret::from(*k)).to_bytes();
        let origin = format!("chrome-extension://{STORE}");
        let come = |me: Raw, home: Raw, talk: i64| {
            let origin = origin.clone();
            async move { knock_on(dial_as(port, DOOR, &origin).await.unwrap(), me, home, json!({"talk": talk})).await }
        };
        os::secret_set(KEY, &[7; 32]).unwrap(); // 전에 이은 것

        assert_eq!(asked(), None, "연결을 누르기 전");
        *link.gate.lock() = Gate::store(-1.0).unwrap();
        assert_eq!(asked(), None, "때가 지난 것");
        *link.gate.lock() = Gate::store(600.0).unwrap();
        let posing = tokio::task::spawn_blocking(move || {
            let url = format!("http://127.0.0.1:{port}/chrome/meet");
            ureq::post(&url).header("Content-Type", "application/json").send(json!({"key": b64(&[1; 32])}).to_string().as_bytes()).map(|_| ())
        });
        assert!(matches!(posing.await.unwrap(), Err(ureq::Error::StatusCode(403))), "Chrome 이 띄운 심부름꾼이 아니다");
        let home = public(&link.gate.lock().home.unwrap());
        assert_eq!(asked(), Some(b64(&home)), "심부름꾼은 열쇠고리에서 읽는다");
        assert!(link.gate.lock().guest.is_none() && come(me, home, 1).await.is_none(), "소개받지 않았다");

        link.gate.lock().guest = Some(public(&me));
        assert!(come(other, home, 1).await.is_none(), "소개받은 확장이 아니다");
        assert_eq!(os::secret_get(KEY).unwrap(), [7; 32], "이어지기 전에는 전에 이은 것을 그대로 둔다");
        let _held = come(me, home, 1).await.expect("소개받은 확장"); // 놓으면 줄이 끊긴다
        assert!(linked(&app) && ready(&app) && paired() == Some((public(&me), Way::Store)));
        assert!(!link.gate.lock().waiting() && asked().is_none(), "하나를 받으면 닫는다");

        assert!(come(me, home, 1).await.is_some(), "아는 확장은 언제든");
        assert!(come(me, home, 0).await.is_none(), "말의 판이 옛것");
        let posing = knock_on(dial_as(port, DOOR, ORIGIN).await.unwrap(), me, home, json!({"mark": folder::mark()})).await;
        assert!(posing.is_none(), "다른 데서 깐 확장이 그 열쇠를 대도 받지 않는다");
    }
}

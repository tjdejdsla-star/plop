//! plop 하나. 저장소, 주소표, 화면으로 가는 줄을 들고 있고, 조각마다 제 것(App::of)을 둘 자리를 준다.
use crate::feed::{Bus, State};
use crate::http::Router;
use crate::store::Store;
use crate::util::*;
use crate::{conf, pieces};
use parking_lot::{Mutex, RwLock};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// 판 번호. 앱 안에 담길 때는 그 앱의 번호를 받는다.
pub const VERSION: &str = match option_env!("PLOP_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
pub type A = Arc<App>;

pub struct App {
    pub store: Store,
    pub router: Router,
    pub bus: Arc<Bus>,
    pub rt: tokio::runtime::Handle,
    pub born: f64,
    /// 도는 파일의 표("고친 때.크기"). 앱이 새 판이 되면 제 안에 든 것과 견주어 앞 판이 아직 도는지 안다
    pub build: String,
    port: AtomicU16,
    closing: AtomicBool,
    /// 조각마다 하나씩 두는 것
    bag: RwLock<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
    /// 마지막에 보낸 상태의 차례
    turn: Mutex<u64>,
}

/// 켜지 못한 까닭.
#[derive(Debug)]
pub enum Trouble {
    /// 이미 켜져 있다(그 포트)
    AlreadyOn(u16),
    Other(String),
}

/// 켜질 때 한 번 적어 둔다. 나중에 재면 그 자리에 놓인 새 판을 재게 된다.
fn build() -> String {
    let seen = std::env::current_exe().and_then(std::fs::metadata);
    let at = seen.as_ref().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    at.zip(seen.ok()).map(|(at, m)| format!("{}.{}", at.as_secs(), m.len())).unwrap_or_default()
}

impl App {
    /// 저장소를 열고 조각을 붙인다. 주소는 아직 열지 않는다.
    pub fn new(rt: tokio::runtime::Handle) -> Result<A, String> {
        Self::open(rt, "plop.db")
    }

    fn open(rt: tokio::runtime::Handle, file: &str) -> Result<A, String> {
        let restored = crate::backup::swap(&conf::data());
        let opened = Store::open_or_mend(&conf::data().join(file), Arc::new(Bus::default()));
        let (store, mended) = opened.map_err(|e| format!("자료 파일을 열지 못했어요: {e}"))?;
        crate::threads::tables(&store);
        let app = App::with(rt, store);
        if let Some(say) = restored {
            app.store.add_talk("hub", &say, true, serde_json::json!({}));
        }
        if let Some(say) = mended {
            crate::diag::raise(&app, crate::diag::data("data:mended", "기록", say));
        }
        Ok(app)
    }

    /// 이미 연 저장소에 조각을 붙인다(시험은 저마다의 저장소로 부른다).
    pub fn with(rt: tokio::runtime::Handle, store: Store) -> A {
        Arc::new(App {
            router: pieces::router(),
            bus: store.bus.clone(),
            store,
            rt,
            born: now(),
            build: build(),
            port: AtomicU16::new(0),
            closing: AtomicBool::new(false),
            bag: RwLock::default(),
            turn: Mutex::new(0),
        })
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    /// 문을 연 자리. 누가 보냈는지 찾을 때 이 번호로 가리므로, 문을 여는 쪽이 받기 앞서 적는다.
    pub(crate) fn opened_at(&self, port: u16) {
        self.port.store(port, Ordering::Relaxed);
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port())
    }

    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::Relaxed)
    }

    /// 조각이 켜져 있는 동안 들고 있을 것. 처음 부를 때 만든다: `app.of::<Terminals>()`
    pub fn of<T: Default + Any + Send + Sync>(&self) -> Arc<T> {
        let id = TypeId::of::<T>();
        if let Some(x) = self.bag.read().get(&id) {
            return x.clone().downcast().expect("같은 위치에 다른 항목이 있어요");
        }
        self.bag.write().entry(id).or_insert_with(|| Arc::new(T::default())).clone().downcast().expect("같은 위치에 다른 항목이 있어요")
    }

    /// 이름 붙은 스레드. 스택을 작게 잡아 메모리를 아낀다.
    pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
        let made = std::thread::Builder::new().name(format!("plop {name}")).stack_size(1 << 20).spawn(f);
        if let Err(e) = made {
            crate::note!("스레드를 시작하지 못했어요({name}): {e}");
        }
    }

    pub fn stop(self: &Arc<Self>) {
        self.closing.store(true, Ordering::Relaxed);
        for p in pieces::PIECES {
            pieces::safely(p.name, "끄기", || (p.stop)(self));
        }
    }

    /// 상태가 바뀌면 열린 화면 모두에 보낸다. 보는 화면이 없으면 만들지 않고, 몰려오는 바뀜은 묶는다.
    async fn broadcast(self: Arc<Self>) {
        loop {
            self.bus.dirt.notified().await;
            tokio::time::sleep(Duration::from_millis(30)).await;
            if self.bus.watching() == 0 {
                continue;
            }
            let t = std::time::Instant::now();
            let app = self.clone();
            if let Ok(s) = tokio::task::spawn_blocking(move || app.snapshot()).await {
                self.bus.state(s);
            }
            // 일이 몰릴 때 상태 만들기가 다른 일의 자리를 다 쓰지 않게
            tokio::time::sleep(t.elapsed().mul_f32(1.5).clamp(Duration::from_millis(50), Duration::from_millis(300))).await;
        }
    }

    /// 화면에 보낼 전체 상태.
    pub fn snapshot(self: &Arc<Self>) -> Arc<State> {
        let turn = {
            let mut t = self.turn.lock();
            *t += 1;
            *t
        };
        State::new(turn, crate::state::full(self))
    }
}

/// 켠다: 자료 자물쇠, 포트, 조각. 돌려준 뒤에는 계속 돈다.
pub async fn start(want: u16) -> Result<A, Trouble> {
    serve(want, App::new).await
}

/// 연습 서버는 실제 기록과 처음부터 다른 파일을 쓴다. 예전 연습 폴더를 이어 쓸 때만 원래 이름을 유지한다.
#[cfg(feature = "practice")]
pub async fn start_demo(want: u16, keep: bool) -> Result<A, Trouble> {
    let data = conf::data();
    if keep && !data.join("practice.sqlite3").exists() && data.join("plop.db").is_file() {
        return start(want).await;
    }
    serve(want, |rt| App::open(rt, "practice.sqlite3")).await
}

async fn serve(want: u16, open: fn(tokio::runtime::Handle) -> Result<A, String>) -> Result<A, Trouble> {
    let data = conf::data();
    std::fs::create_dir_all(&data).map_err(|e| Trouble::Other(format!("자료 폴더를 만들지 못했어요: {e}")))?;
    crate::os::only_mine(&data);
    crate::logs::open(conf::log());
    if let Some(port) = already_on(&data) {
        return Err(Trouble::AlreadyOn(port));
    }
    crate::os::settle(&data);
    let app = open(tokio::runtime::Handle::current()).map_err(Trouble::Other)?;
    let listener = listen(want).await.map_err(|e| Trouble::Other(format!("주소를 열지 못했어요: {e}")))?;
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(want);
    app.opened_at(port);
    let _ = write_file(&data.join("port"), port.to_string().as_bytes());
    crate::note!("plop {VERSION} 켜짐: {port}");
    app.store.recover();
    let ready = app.clone();
    let _ = tokio::task::spawn_blocking(move || pieces::start(&ready)).await;
    tokio::spawn(app.clone().broadcast());
    let served = app.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::http::serve(served, listener).await {
            crate::note!("주소가 닫혔어요: {e}");
        }
    });
    Ok(app)
}

/// 쓰던 포트가 막혀 있으면 다음 빈 자리로.
async fn listen(want: u16) -> std::io::Result<tokio::net::TcpListener> {
    let mut last = None;
    for p in want..want.saturating_add(20) {
        if used(p).await {
            continue;
        }
        match tokio::net::TcpListener::bind(("127.0.0.1", p)).await {
            Ok(l) => return Ok(l),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("빈 포트가 없어요")))
}

/// macOS 와 윈도우는 남이 모든 주소(*)로 연 포트에도 127.0.0.1 을 또 열어 주고, 그러면 그 앱으로 가던 것을 plop 이 가로챈다.
#[cfg(target_os = "macos")]
async fn used(port: u16) -> bool {
    let knock = tokio::net::TcpStream::connect(("127.0.0.1", port));
    tokio::time::timeout(Duration::from_millis(500), knock).await.is_ok_and(|r| r.is_ok())
}

/// 윈도우는 빈 포트를 두드리면 거절도 늦게 와서 켜기가 느려진다. 같은 넓은 자리를 잡아 보기만 한다(받지는 않아 방화벽이 묻지 않는다).
#[cfg(windows)]
async fn used(port: u16) -> bool {
    tokio::net::TcpSocket::new_v4().and_then(|s| s.bind(([0, 0, 0, 0], port).into())).is_err()
}

#[cfg(not(any(target_os = "macos", windows)))]
async fn used(_: u16) -> bool {
    false
}

/// 같은 자료 폴더로 켜진 plop 이 있으면 그 포트. 자료 폴더의 lock 파일을 잡아 둘이 함께 켜지지 않게 한다.
pub(crate) fn already_on(data: &std::path::Path) -> Option<u16> {
    static HELD: Mutex<Option<std::fs::File>> = Mutex::new(None);
    let mut held = HELD.lock();
    if held.is_some() {
        return None;
    }
    let path: PathBuf = data.join("lock");
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).ok()?;
    match f.try_lock() {
        Ok(()) => {
            *held = Some(f);
            None
        }
        Err(_) => Some(std::fs::read_to_string(data.join("port")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_another_app_uses_is_passed_over() {
        let other = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = other.local_addr().unwrap().port();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ours = rt.block_on(listen(port)).unwrap();
        assert_ne!(ours.local_addr().unwrap().port(), port);
    }
}

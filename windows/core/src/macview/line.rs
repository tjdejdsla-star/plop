//! 화면이 오는 줄. macOS 에서는 화면 공유(127.0.0.1:5900)이고, 윈도우에서는 plop 안의 화면(desk)이다.
//! 시험에서는 적어 준 자리에만 붙는다. 진짜 화면 공유를 건드리지 않게.
use crate::prelude::*;
use std::io::Result;
#[cfg(any(target_os = "macos", test))]
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

/// 화면 공유가 받지 않으면 이만큼 기다린다
#[cfg(any(target_os = "macos", test))]
const STUCK: Duration = Duration::from_secs(10);

pub trait Line: Send + Sync {
    fn put(&self, data: &[u8]) -> Result<()>;
    /// 온 만큼. 끝났으면 0, 조용하면 TimedOut 이나 WouldBlock.
    fn take(&self, buf: &mut [u8], wait: Duration) -> Result<usize>;
    fn shut(&self);
}

#[cfg(any(target_os = "macos", test))]
impl Line for TcpStream {
    fn put(&self, data: &[u8]) -> Result<()> {
        std::io::Write::write_all(&mut &*self, data)
    }

    fn take(&self, buf: &mut [u8], wait: Duration) -> Result<usize> {
        self.set_read_timeout(Some(wait))?;
        std::io::Read::read(&mut &*self, buf)
    }

    fn shut(&self) {
        let _ = self.shutdown(Shutdown::Both); // 이미 끊겼으면 할 일이 없다
    }
}

#[cfg(not(target_os = "macos"))]
impl Line for crate::desk::End {
    fn put(&self, data: &[u8]) -> Result<()> {
        self.put(data)
    }

    fn take(&self, buf: &mut [u8], wait: Duration) -> Result<usize> {
        self.take(buf, wait)
    }

    fn shut(&self) {
        self.shut()
    }
}

/// 화면 공유가 듣는 자리.
#[cfg(any(target_os = "macos", test))]
fn port() -> Option<std::net::SocketAddr> {
    /// macOS 가 정해 둔 자리
    const PORT: u16 = 5900;
    let given = conf::get()["macview"]["port"].as_u64().and_then(|n| u16::try_from(n).ok()).filter(|n| *n > 0);
    given.or((!cfg!(any(test, feature = "practice"))).then_some(PORT)).map(|p| ([127, 0, 0, 1], p).into())
}

/// 지금 화면을 볼 수 있게 켜져 있나.
pub fn is_on() -> bool {
    #[cfg(any(target_os = "macos", test))]
    if let Some(at) = port() {
        return TcpStream::connect_timeout(&at, Duration::from_millis(400)).is_ok();
    }
    #[cfg(not(target_os = "macos"))]
    return crate::desk::is_on();
    #[cfg(target_os = "macos")]
    false
}

/// 꺼져 있으면 None.
pub fn open(app: &A) -> Option<Box<dyn Line>> {
    #[cfg(any(target_os = "macos", test))]
    if let Some(at) = port() {
        let line = TcpStream::connect_timeout(&at, Duration::from_secs(3)).ok()?;
        line.set_nodelay(true).and_then(|_| line.set_write_timeout(Some(STUCK))).ok()?;
        return Some(Box::new(line));
    }
    #[cfg(not(target_os = "macos"))]
    if crate::desk::is_on() {
        return Some(Box::new(app.of::<crate::desk::Desk>().open(crate::link::pc_name())));
    }
    let _ = app;
    None
}

/// 폰이 로그인할 때 미리 채워 둘 이름.
pub fn user() -> String {
    std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default()
}

/// 모니터가 여럿이면 그 자리들. 폰이 하나씩 골라 크게 본다.
pub fn displays() -> Vec<Value> {
    #[cfg(target_os = "macos")]
    let all = crate::os::mac_displays::all();
    #[cfg(not(target_os = "macos"))]
    let all = crate::os::screen::displays();
    all.iter().filter(|_| all.len() > 1).map(|p| json!({"x": p.x, "y": p.y, "w": p.width, "h": p.height})).collect()
}

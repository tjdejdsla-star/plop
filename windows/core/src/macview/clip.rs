//! 폰과 이 컴퓨터의 클립보드 주고받기. 화면을 보고 있는 폰만, 그 화면이 열려 있는 동안만 쓴다. 내용은 어디에도 남기지 않는다.
#[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
mod real {
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub fn read() -> Option<String> {
        let out = Command::new("/usr/bin/pbpaste").env("LANG", "ko_KR.UTF-8").stdin(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn write(text: &str) -> bool {
        let made = Command::new("/usr/bin/pbcopy").env("LANG", "ko_KR.UTF-8").stdin(Stdio::piped()).spawn();
        let Ok(mut hand) = made else { return false };
        let sent = hand.stdin.take().is_some_and(|mut to| to.write_all(text.as_bytes()).is_ok());
        hand.wait().is_ok_and(|s| s.success()) && sent
    }
}

#[cfg(all(windows, not(any(test, feature = "practice"))))]
use crate::os::clipboard as real;

/// 시험과 연습에서는 진짜 클립보드를 건드리지 않는다. 리눅스에는 정해진 것이 없다.
#[cfg(any(test, feature = "practice", not(any(windows, target_os = "macos"))))]
mod real {
    use parking_lot::Mutex;

    static KEPT: Mutex<String> = Mutex::new(String::new());

    pub fn read() -> Option<String> {
        Some(KEPT.lock().clone())
    }

    pub fn write(text: &str) -> bool {
        *KEPT.lock() = text.into();
        true
    }
}

pub use real::{read, write};

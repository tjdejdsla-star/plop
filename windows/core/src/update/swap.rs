//! 깔린 plop.exe 를 새 판이나 앞 판으로 바꾸는 따로 뜬 프로그램.
//!
//! 도는 실행 파일은 제 몸을 바꿀 수 없다. 그래서 지금 판의 사본(updates\plop-<판>.exe)이 `swap` 으로 불려 이 일을 한다.
//! 새 판이 켜지지 않으면 사본이 제 몸을 제자리에 되돌려 놓는다. 되돌리기도 같은 길이라 앞 판의 사본이 스스로를 제자리에 놓는다.
use crate::app::VERSION;
use crate::os::{self, proc};
use crate::prelude::*;
use crate::{logs, outside};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// 설치 파일이 화면 부품(WebView2)을 받느라 오래 걸리기도 한다
const SETUP: Duration = Duration::from_secs(15 * 60);
const WAKE: Duration = Duration::from_secs(60);
/// 끝낸 plop 이 제 파일을 놓을 때까지
const LET_GO: Duration = Duration::from_secs(20);

/// 바꿀 일 하나. 명령줄로 넘긴다.
#[derive(Debug, PartialEq, Clone)]
pub struct Order {
    /// 깔려 있는 plop.exe
    pub exe: PathBuf,
    /// 바꾼 뒤 켜져야 하는 판
    pub want: String,
    /// 바꾼 뒤 창까지 열지. 아니면 트레이만
    pub open: bool,
    /// 돌릴 설치 파일. 없으면 부른 실행 파일(앞 판의 사본)을 제자리에 놓는다
    pub setup: Option<PathBuf>,
}

impl Order {
    fn words(&self) -> Vec<std::ffi::OsString> {
        let mut w = vec!["swap".into(), self.exe.clone().into(), self.want.clone().into(), if self.open { "open" } else { "tray" }.into()];
        w.extend(self.setup.clone().map(Into::into));
        w
    }

    fn read(args: &[String]) -> Option<Order> {
        let [exe, want, open, setup @ ..] = args else { return None };
        Some(Order { exe: exe.into(), want: want.clone(), open: open == "open", setup: setup.first().map(Into::into) })
    }

    /// copy(앞 판의 사본)를 띄워 맡긴다. plop 이 꺼져도 그것은 남는다.
    pub fn start(&self, copy: &Path) -> std::io::Result<std::process::Child> {
        proc::leave(Command::new(copy).args(self.words()))
    }
}

/// `swap` 으로 불렸을 때. 끝 번호를 준다.
pub fn main(args: &[String]) -> i32 {
    logs::open(conf::data().join("updates").join("swap.log"));
    let (Some(o), Ok(me)) = (Order::read(args), std::env::current_exe()) else { return 2 };
    note!("{VERSION} → {}", o.want);
    std::thread::sleep(Duration::from_secs(1)); // 누른 화면에 답이 먼저 가게
    let done = match &o.setup {
        Some(setup) => install(&o, setup),
        None => put(&me, &o.exe).and_then(|()| wake(&o, &o.want)),
    };
    let Err(why) = done else { return 0 };
    note!("바꾸지 못했어요: {why}");
    let _ = write_file(&failed(), format!("{} {why}", o.want).as_bytes());
    if o.setup.is_some() && answering().as_deref() != Some(VERSION) {
        if let Err(why) = put(&me, &o.exe).and_then(|()| wake(&o, VERSION)) {
            note!("이전 버전도 실행되지 않았어요: {why}");
        }
    }
    1
}

/// 멈춘 까닭을 남기는 파일. "<판> <까닭>"
pub fn failed() -> PathBuf {
    conf::data().join("updates").join("failed")
}

fn install(o: &Order, setup: &Path) -> Result<(), &'static str> {
    let ran = proc::output(Command::new(setup).arg("/S"), None, SETUP);
    match ran.map(|r| r.code) {
        Ok(0) => {
            let _ = std::fs::remove_file(setup);
            wake(o, &o.want)
        }
        Ok(3) => Err("busy"),
        _ => Err("setup"),
    }
}

/// 켜져 있는 것을 끝내고 from 을 제자리에 놓는다. 이름을 바꿔 넣으므로 반만 적힌 실행 파일은 남지 않는다.
fn put(from: &Path, exe: &Path) -> Result<(), &'static str> {
    if exe.is_file() {
        let _ = proc::output(Command::new(exe).arg("--quit"), None, LET_GO);
    }
    let new = exe.with_extension("new");
    let end = Instant::now() + LET_GO;
    while std::fs::copy(from, &new).and_then(|_| std::fs::rename(&new, exe)).is_err() {
        if Instant::now() > end {
            let _ = std::fs::remove_file(&new);
            return Err("busy");
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    os::note_version(VERSION);
    Ok(())
}

/// 켜고, 그 판이 정말 대답할 때까지 본다.
fn wake(o: &Order, want: &str) -> Result<(), &'static str> {
    let mut cmd = Command::new(&o.exe);
    if !o.open {
        cmd.arg("--tray");
    }
    proc::leave(&mut cmd).map_err(|_| "start")?;
    let end = Instant::now() + WAKE;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(400));
        if answering().as_deref() == Some(want) {
            return Ok(());
        }
    }
    Err("start")
}

/// 지금 켜져 있는 plop 의 판.
fn answering() -> Option<String> {
    let port = std::fs::read_to_string(conf::data().join("port")).ok()?;
    let mut r = outside::agent(0, Duration::from_secs(3)).get(format!("http://127.0.0.1:{}/health", port.trim())).call().ok()?;
    r.body_mut().read_json::<Value>().ok()?["version"].as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_survives_the_command_line() {
        for setup in [None, Some(PathBuf::from("C:/자료/plop-1.2.3-setup.exe"))] {
            let o = Order { exe: "C:/내 폴더/plop.exe".into(), want: "1.2.3".into(), open: setup.is_some(), setup };
            let words: Vec<String> = o.words().iter().map(|w| w.to_string_lossy().into_owned()).collect();
            assert_eq!(words[0], "swap");
            assert_eq!(Order::read(&words[1..]), Some(o));
        }
        assert_eq!(Order::read(&["하나".into()]), None);
    }
}

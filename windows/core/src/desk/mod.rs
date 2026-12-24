//! 이 PC 의 화면을 폰에 내주는 자리. macOS 에는 화면 공유가 있어 그것에 잇고, 윈도우에는 없어 같은 말(RFB)을 하는 것을 여기 둔다.
//!
//! 포트를 열지 않는다. 짝지은 폰이 잠긴 길로 들어와(macview) 이 프로그램 안의 줄(pipe)로만 닿는다.
//! 사람이 이 PC 에서 켜 두었을 때만 열리고, 그때 만든 "화면 보기 암호"를 폰이 대야 그림이 나간다.
//! 윈도우 계정의 암호는 묻지 않는다: PIN 만 쓰는 계정이 많고, 거듭 틀리면 계정이 잠긴다.
mod camera;
mod canvas;
mod door;
mod hand;
mod paint;
mod pipe;
mod prime;
#[cfg(all(test, windows))]
mod real;
mod session;
#[cfg(test)]
mod tests;

pub use pipe::End;

use crate::prelude::*;
use canvas::Canvas;
use parking_lot::{Condvar, Mutex, MutexGuard};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 화면 보기 암호를 두는 자리(자격 증명 관리자)
const PLACE: &str = "screen/password";
/// 암호의 자릿수. 폰의 숫자판으로 적기 쉽게 숫자로만 만든다
const DIGITS: usize = 8;
/// 거듭 틀리면 잠그는 수와 그동안. 폰의 앱도 "5분 뒤에" 라고 말한다
const WRONGS: usize = 10;
const SHUT: Duration = Duration::from_secs(300);
/// 새 그림을 기다리며 줄이 끊겼는지 돌아보는 틈
const GLANCE: Duration = Duration::from_millis(300);

#[derive(Default)]
struct Stage {
    canvas: Canvas,
    watchers: usize,
    /// 새 그림을 기다리는 수. 0 이면 잡지 않는다
    waiting: usize,
    running: bool,
}

#[derive(Default)]
pub struct Desk {
    stage: Mutex<Stage>,
    /// 그림이 바뀌었다
    moved: Condvar,
    /// 누가 그림을 기다린다(또는 떠났다)
    asked: Condvar,
    /// 틀린 암호를 댄 때들
    wrongs: Mutex<Vec<Instant>>,
}

/// 보고 있다는 표. 놓으면 떠난 것이다.
struct Watcher<'a>(&'a Desk);

impl Drop for Watcher<'_> {
    fn drop(&mut self) {
        self.0.stage.lock().watchers -= 1;
        self.0.asked.notify_all();
    }
}

impl Desk {
    fn watch(self: &Arc<Self>) -> Watcher<'_> {
        let mut stage = self.stage.lock();
        stage.watchers += 1;
        if !std::mem::replace(&mut stage.running, true) {
            let desk = self.clone();
            App::thread("화면 잡기", move || camera::run(&desk));
        }
        Watcher(self)
    }

    /// 그때 뒤로 바뀐 것이 생길 때까지 기다린다.
    fn fresh(&self, seen: u64, line: &End) -> std::io::Result<MutexGuard<'_, Stage>> {
        let mut stage = self.stage.lock();
        stage.waiting += 1;
        self.asked.notify_all();
        while stage.canvas.turn() <= seen && !line.is_shut() {
            self.moved.wait_for(&mut stage, GLANCE);
        }
        stage.waiting -= 1;
        if line.is_shut() {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        Ok(stage)
    }

    /// 화면의 크기. 처음이면 첫 그림이 잡힐 때까지 기다린다.
    fn size(&self, wait: Duration) -> Option<(usize, usize)> {
        let mut stage = self.stage.lock();
        stage.waiting += 1;
        self.asked.notify_all();
        self.moved.wait_while_for(&mut stage, |s| s.canvas.size() == (0, 0), wait);
        stage.waiting -= 1;
        Some(stage.canvas.size()).filter(|s| *s != (0, 0))
    }

    /// 폰에 이을 줄 하나. 말은 새 스레드에서 한다.
    pub fn open(self: &Arc<Self>, name: String) -> End {
        let (phone, here) = pipe::pair();
        let desk = self.clone();
        App::thread("화면 보기", move || {
            let _ = session::run(&desk, here, &name, &*desk); // 폰이 떠났거나 암호가 틀렸다. 폰은 이미 안다
        });
        phone
    }
}

impl door::Keeper for Desk {
    fn shut(&self) -> bool {
        let mut wrongs = self.wrongs.lock();
        wrongs.retain(|t| t.elapsed() < SHUT);
        wrongs.len() >= WRONGS
    }

    fn right(&self, said: &str) -> bool {
        // 폰에 적을 때 띄어 적어도, 이어 적어도 같은 것이다
        let bare: String = said.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        // 지문끼리 견준다: 앞 글자가 얼마나 맞았는지가 걸린 때로 새지 않는다
        let right = password().is_some_and(|p| sha256_hex(p.as_bytes()) == sha256_hex(bare.as_bytes()));
        let mut wrongs = self.wrongs.lock();
        match right {
            true => wrongs.clear(),
            false => wrongs.push(Instant::now()),
        }
        right
    }
}

/// 사람이 이 PC 에서 켜 두었나.
pub fn is_on() -> bool {
    conf::get()["macview"]["on"] == true && password().is_some()
}

/// 켜고 끈다. 처음 켤 때 암호를 만든다.
pub fn turn(on: bool) -> Result<(), String> {
    if on && password().is_none() {
        renew()?;
    }
    conf::patch("macview", json!({"on": on}))
}

pub fn password() -> Option<String> {
    crate::os::secret_get(PLACE).and_then(|p| String::from_utf8(p).ok()).filter(|p| p.len() == DIGITS)
}

/// 새 암호를 만든다. 폰에 남겨 둔 것은 그때부터 맞지 않는다.
pub fn renew() -> Result<(), String> {
    let mut dice = [0; 8];
    getrandom::fill(&mut dice).map_err(|e| e.to_string())?;
    let number = u64::from_le_bytes(dice) % 10u64.pow(DIGITS as u32);
    crate::os::secret_set(PLACE, format!("{number:0DIGITS$}").as_bytes())
}

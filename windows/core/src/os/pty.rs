//! 터미널 화면(pty) 하나와 그 안에서 도는 프로그램. 윈도우에서는 ConPTY 다.
use super::proc::{self, Killer};
use super::Process;
use parking_lot::Mutex;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::time::Duration;

/// ConPTY 는 켜지면서 바깥 화면에 두 가지를 묻고, 답이 올 때까지 안의 프로그램을 세워 둔다(윈도우의 판에 따라 몇 초, 또는 끝없이).
/// 보는 화면이 없을 때도 돌아야 해서 여기서 답한다: (묻는 말, 답)
const ASKS: [(&[u8], &[u8]); 2] = [(b"\x1b[6n", b"\x1b[1;1R"), (b"\x1b[c", b"\x1b[?61c")];

pub struct Pty {
    pub pid: u32,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    to: Mutex<Option<Box<dyn Write + Send>>>,
    tree: Killer,
    /// 아직 답하지 않은 ASKS
    asks: Mutex<Vec<(&'static [u8], &'static [u8])>>,
}

/// 막 연 것: 나오는 글(from)은 한 스레드가 끝까지 읽어야 하고, 다른 하나가 child 를 기다렸다가 close 한다.
pub struct Opened {
    pub pty: Pty,
    pub from: Box<dyn Read + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

pub fn open(cmd: CommandBuilder, cols: u16, rows: u16) -> io::Result<Opened> {
    super::hear_ctrl_c();
    let pair = native_pty_system().openpty(size(cols, rows)).map_err(io::Error::other)?;
    let child = pair.slave.spawn_command(cmd).map_err(io::Error::other)?;
    let from = pair.master.try_clone_reader().map_err(io::Error::other)?;
    let to = pair.master.take_writer().map_err(io::Error::other)?;
    let pid = child.process_id().ok_or_else(|| io::Error::other("바로 끝났어요"))?;
    let asks = if cfg!(windows) { ASKS.to_vec() } else { vec![] };
    let pty = Pty { pid, tree: proc::follow(pid), master: Mutex::new(Some(pair.master)), to: Mutex::new(Some(to)), asks: Mutex::new(asks) };
    Ok(Opened { pty, from, child })
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }
}

impl Pty {
    pub fn write(&self, b: &[u8]) -> io::Result<()> {
        match self.to.lock().as_mut() {
            Some(to) => to.write_all(b).and_then(|_| to.flush()),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        if let Some(m) = self.master.lock().as_ref() {
            let _ = m.resize(size(cols, rows));
        }
    }

    /// 켜지면서 묻는 말에 답한다. said 는 지금까지 나온 글의 처음. last 면 묻지 않은 것은 더 기다리지 않는다.
    pub fn greet(&self, said: &str, last: bool) {
        self.asks.lock().retain(|(ask, answer)| {
            let asked = said.as_bytes().windows(ask.len()).any(|w| w == *ask);
            !(last || asked && self.write(answer).is_ok())
        });
    }

    /// 아직 답하지 않은 물음이 있나.
    pub fn greeting(&self) -> bool {
        !self.asks.lock().is_empty()
    }

    /// 여기서 띄운 프로그램인가.
    pub fn holds(&self, pid: u32) -> bool {
        self.tree.holds(pid)
    }

    /// 화면을 닫는다. 여기 붙은 프로그램은 윈도우가 끝내고, 읽는 쪽은 남은 글을 마저 받고 끝을 본다.
    pub fn close(&self) {
        let to = self.to.lock().take();
        let master = self.master.lock().take();
        drop((to, master)); // 닫는 데 몇 초 걸리기도 해서 자물쇠를 놓은 뒤에
    }

    /// 안에서 도는 것을 끝낸다. 터미널에서 연 창(메모장, VS Code)은 사람이 쓰던 것이라 남기고, 보이지 않는 것(서버 등)까지 끝낸다.
    pub fn kill(&self) {
        if self.tree.hang_up() {
            std::thread::sleep(Duration::from_millis(200)); // 껍데기가 제 자식들에게 전할 틈
            return self.tree.kill();
        }
        let left = unseen(&super::processes(), &self.tree.pids(), &super::windowed());
        self.close();
        for pid in left {
            let _ = super::end(pid);
        }
    }
}

/// 창을 띄운 것과 그 아래 것을 뺀 나머지.
fn unseen(all: &[Process], mine: &[u32], windowed: &HashSet<u32>) -> Vec<u32> {
    let up = |pid: u32| all.iter().find(|p| p.pid == pid).map(|p| p.parent).filter(|p| mine.contains(p) && *p != pid);
    let seen = |pid: &u32| std::iter::successors(Some(*pid), |p| up(*p)).take(40).any(|p| windowed.contains(&p));
    mine.iter().copied().filter(|p| !seen(p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_opened_from_the_terminal_is_left_alone() {
        let one = |pid, parent| Process { pid, parent, name: String::new() };
        // 10 껍데기 ← 20 npm ← 21 node(서버), 10 ← 30 Code(창) ← 31 Code(창 없는 자식)
        let all = [one(10, 1), one(20, 10), one(21, 20), one(30, 10), one(31, 30)];
        assert_eq!(unseen(&all, &[10, 20, 21, 30, 31], &HashSet::from([30])), [10, 20, 21]);
    }

    /// 점검 도구나 다른 프로그램이 plop 을 떼어 켠 때처럼 Ctrl+C 를 흘려듣게 되어 있어도.
    #[cfg(windows)]
    #[test]
    fn ctrl_c_stops_what_runs_even_when_we_were_told_to_ignore_it() {
        use std::time::Instant;
        // SAFETY: 이 시험 프로그램의 표시 하나만 바꾼다. pty::open 이 되돌린다
        unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 1) };
        let mut ping = CommandBuilder::new("ping");
        ping.args(["-t", "127.0.0.1"]);
        let Opened { pty, mut from, mut child } = open(ping, 80, 25).unwrap();
        let (said, news) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = from.read(&mut buf) {
                let _ = said.send(String::from_utf8_lossy(&buf[..n]).into_owned());
            }
        });
        let (mut all, end) = (String::new(), Instant::now() + Duration::from_secs(30));
        while !all.contains("TTL=") {
            assert!(Instant::now() < end, "ping 이 돌지 않는다: {all}");
            all.extend(news.recv_timeout(Duration::from_millis(200)));
            pty.greet(&all, false);
        }
        pty.write(b"\x03").unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < end, "Ctrl+C 를 듣지 않는다");
            std::thread::sleep(Duration::from_millis(100));
        }
        pty.close();
    }
}

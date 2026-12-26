//! 명령줄 AI 하나를 띄워 나오는 줄을 읽는다(server/engines/cli.py).
//! 시간 제한, 멈추기, 뒤에 남은 자식 정리를 여기서 맡고, 줄의 뜻은 AI 마다 제 파일이 읽는다.
use super::Stop;
use crate::os::proc;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// 끝 줄을 낸 뒤에도 AI 가 띄워 둔 뒷일(개발 서버 등)을 기다리며 끝나지 않을 때 봐주는 시간. 그 사이 새 줄이 오면 다시 센다.
const AFTER_END: Duration = Duration::from_secs(90);
/// 본체는 끝났는데 그 자식이 출력 통로를 쥐고 있을 때 봐주는 시간.
const ORPHAN: Duration = Duration::from_secs(15);

/// 줄 하나를 읽고 나서 어떻게 할지.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    More,
    /// 끝 줄이다. 프로그램이 스스로 끝나기를 기다린다
    Last,
    /// 더 들어도 소용없다. 바로 끝낸다
    Quit,
}

/// 어떻게 끝났나.
#[derive(Debug, Default)]
pub struct Ended {
    pub code: i32,
    /// 오류 통로에 남긴 글의 끝부분
    pub err: String,
    pub late: bool,
}

/// 띄우고 끝날 때까지 줄마다 on_line 을 부른다. over 는 그때 시작한 것이 시간을 다 썼는지 답한다.
pub fn run(cmd: &mut Command, input: &str, over: &dyn Fn(Instant) -> bool, stop: &Stop, on_line: &mut dyn FnMut(&str) -> Next) -> io::Result<Ended> {
    let mut p = proc::spawn(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let killer = p.killer();
    stop.watch(killer.clone());
    let err = tail(p.child.stderr.take());
    feed(p.child.stdin.take(), input.as_bytes().to_vec());
    let lines = pump(p.child.stdout.take());
    let start = Instant::now();
    let (mut ended, mut done, mut gone) = (Ended::default(), None::<Instant>, None::<Instant>);
    let mut enough = false;
    loop {
        match lines.recv_timeout(Duration::from_millis(500)) {
            Ok(l) => {
                let next = on_line(&l);
                enough = next == Next::Quit;
                if next == Next::Last || done.is_some() {
                    done = Some(Instant::now());
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                if gone.is_none() && matches!(p.child.try_wait(), Ok(Some(_))) {
                    gone = Some(Instant::now());
                }
            }
        }
        ended.late = over(start);
        let stuck = done.is_some_and(|t| t.elapsed() > AFTER_END) || gone.is_some_and(|t| t.elapsed() > ORPHAN);
        if enough || ended.late || stuck {
            killer.kill();
            break;
        }
    }
    ended.code = p.wait(Duration::from_secs(5)).unwrap_or(-1);
    stop.unwatch();
    ended.err = err.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
    Ok(ended)
}

/// 글을 준다. 상대가 읽지 않아도 여기서 멈추지 않게 따로 돈다.
fn feed(to: Option<impl Write + Send + 'static>, data: Vec<u8>) {
    if let Some(mut to) = to {
        std::thread::spawn(move || to.write_all(&data));
    }
}

/// 나오는 줄을 차례로 받는다. 통로가 닫히면 끝난다.
pub fn pump(from: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (tx, rx) = channel();
    if let Some(from) = from {
        std::thread::spawn(move || {
            let mut r = BufReader::new(from);
            let mut raw = vec![];
            while matches!(r.read_until(b'\n', &mut raw), Ok(n) if n > 0) {
                if tx.send(proc::decode(&raw).trim_end().to_string()).is_err() {
                    break;
                }
                raw.clear();
            }
        });
    }
    rx
}

/// 끝부분만 남긴다. 다 읽은 뒤에 한 번 온다.
pub fn tail(from: Option<impl Read + Send + 'static>) -> Receiver<String> {
    const KEEP: usize = 4000;
    let (tx, rx) = channel();
    if let Some(mut from) = from {
        std::thread::spawn(move || {
            let (mut all, mut buf) = (vec![], [0u8; 2048]);
            while let Ok(n @ 1..) = from.read(&mut buf) {
                all.extend_from_slice(&buf[..n]);
                if all.len() > KEEP * 4 {
                    all.drain(..all.len() - KEEP);
                }
            }
            let _ = tx.send(proc::decode(&all).trim().to_string());
        });
    }
    rx
}

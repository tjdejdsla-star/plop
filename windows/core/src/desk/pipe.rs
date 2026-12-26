//! plop 안에서만 이어지는 줄. 화면을 내주는 쪽과 폰에 옮기는 쪽이 이것으로 말한다.
//! 포트를 열지 않으므로 같은 PC 의 다른 프로그램도, 같은 Wi-Fi 의 다른 기기도 이 화면에 말을 걸 수 없다.
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Result};
use std::sync::Arc;
use std::time::Duration;

/// 받는 쪽이 이만큼 밀리면 보내는 쪽이 기다린다. 느린 길에서 지난 그림이 쌓이지 않게
const ROOM: usize = 256 << 10;

#[derive(Default)]
struct Lane {
    flow: Mutex<Flow>,
    moved: Condvar,
}

#[derive(Default)]
struct Flow {
    bytes: VecDeque<u8>,
    shut: bool,
}

impl Lane {
    fn put(&self, mut data: &[u8]) -> Result<()> {
        let mut flow = self.flow.lock();
        while !data.is_empty() {
            self.moved.wait_while(&mut flow, |f| f.bytes.len() >= ROOM && !f.shut);
            if flow.shut {
                return Err(ErrorKind::BrokenPipe.into());
            }
            let (now, rest) = data.split_at(data.len().min(ROOM - flow.bytes.len()));
            flow.bytes.extend(now);
            data = rest;
            self.moved.notify_all();
        }
        Ok(())
    }

    /// 온 만큼. 끝났으면 0, 기다려도 오지 않으면 TimedOut.
    fn take(&self, buf: &mut [u8], wait: Duration) -> Result<usize> {
        let mut flow = self.flow.lock();
        let late = self.moved.wait_while_for(&mut flow, |f| f.bytes.is_empty() && !f.shut, wait).timed_out();
        if flow.bytes.is_empty() {
            return if late && !flow.shut { Err(Error::from(ErrorKind::TimedOut)) } else { Ok(0) };
        }
        let (front, _) = flow.bytes.as_slices();
        let n = front.len().min(buf.len());
        buf[..n].copy_from_slice(&front[..n]);
        flow.bytes.drain(..n);
        self.moved.notify_all();
        Ok(n)
    }

    fn shut(&self) {
        self.flow.lock().shut = true;
        self.moved.notify_all();
    }
}

/// 줄의 한쪽 끝. 놓으면 저쪽도 끝난다.
pub struct End {
    from: Arc<Lane>,
    to: Arc<Lane>,
}

pub fn pair() -> (End, End) {
    let (a, b) = (Arc::<Lane>::default(), Arc::<Lane>::default());
    (End { from: a.clone(), to: b.clone() }, End { from: b, to: a })
}

impl End {
    pub fn put(&self, data: &[u8]) -> Result<()> {
        self.to.put(data)
    }

    pub fn take(&self, buf: &mut [u8], wait: Duration) -> Result<usize> {
        self.from.take(buf, wait)
    }

    /// 딱 그만큼 올 때까지. 그 앞에 끝나면 UnexpectedEof.
    pub fn fill(&self, buf: &mut [u8], wait: Duration) -> Result<()> {
        let mut done = 0;
        while done < buf.len() {
            match self.take(&mut buf[done..], wait)? {
                0 => return Err(ErrorKind::UnexpectedEof.into()),
                n => done += n,
            }
        }
        Ok(())
    }

    pub fn is_shut(&self) -> bool {
        self.to.flow.lock().shut
    }

    pub fn shut(&self) {
        self.from.shut();
        self.to.shut();
    }
}

impl Drop for End {
    fn drop(&mut self) {
        self.shut();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    #[test]
    fn a_slow_reader_holds_the_writer_and_nothing_is_lost() {
        let (a, b) = pair();
        let sent: Vec<u8> = (0..ROOM * 3).map(|n| n as u8).collect();
        let whole = sent.clone();
        let writer = std::thread::spawn(move || a.put(&whole).map(|()| a));
        let mut got = vec![0; sent.len()];
        b.fill(&mut got, Duration::from_secs(5)).unwrap();
        assert!(got == sent);
        let a = writer.join().unwrap().unwrap();
        assert_eq!(b.take(&mut [0; 4], SOON).unwrap_err().kind(), ErrorKind::TimedOut);
        a.put(b"last").unwrap();
        drop(a);
        let mut end = [0; 4];
        b.fill(&mut end, SOON).unwrap();
        assert_eq!((&end, b.take(&mut [0; 4], SOON).unwrap()), (b"last", 0), "끝나기 앞에 온 것까지 받는다");
        assert!(b.put(b"x").is_err());
    }
}

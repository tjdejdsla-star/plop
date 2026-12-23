//! 한꺼번에 몇 개까지만 도는 줄. 할 것이 있을 때만 스레드를 띄우고, 비면 끝내 메모리를 돌려준다.
use crate::app::App;
use crate::pieces;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub(super) struct Lane(Arc<Mutex<In>>);

#[derive(Default)]
struct In {
    wait: VecDeque<Job>,
    on: usize,
}

impl Lane {
    /// 줄에 세운다. 도는 것이 most 보다 적으면 바로 시작한다.
    pub fn push(&self, name: &'static str, most: usize, f: impl FnOnce() + Send + 'static) {
        {
            let mut g = self.0.lock();
            g.wait.push_back(Box::new(f));
            if g.on >= most.max(1) {
                return;
            }
            g.on += 1;
        }
        let lane = self.0.clone();
        App::thread(name, move || loop {
            let next = {
                let mut g = lane.lock();
                let next = g.wait.pop_front();
                if next.is_none() {
                    g.on -= 1;
                }
                next
            };
            match next {
                Some(f) => pieces::safely("talk", name, f),
                None => return,
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn the_lane_goes_on_after_a_broken_one() {
        let lane = Lane::default();
        let (tx, rx) = channel();
        lane.push("시험", 1, || panic!("일부러"));
        for n in 0..3 {
            let tx = tx.clone();
            lane.push("시험", 1, move || tx.send(n).unwrap());
        }
        let got: Vec<i32> = (0..3).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got, [0, 1, 2]);
    }
}

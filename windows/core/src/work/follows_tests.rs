//! 앞 일이 끝나야 하는 일과, 미션을 거느린 일이 도는 스레드에 온 일의 차례.
use super::fake::done;
use super::missions;
use super::tests::{open, Desk};
use crate::threads;
use serde_json::json;
use std::time::Duration;

/// 일마다 잠깐씩 걸린다.
fn slow() -> Desk {
    let d = open(json!({"parallel": 4}));
    d.fakes.add("claude", |_, _, _| {
        std::thread::sleep(Duration::from_millis(150));
        done("요약: 했어요")
    });
    d
}

fn times(d: &Desk, id: i64) -> (f64, f64) {
    let j = d.until(id, "done");
    (j.f("started"), j.f("finished"))
}

#[test]
fn a_big_job_keeps_its_thread_until_its_missions_end() {
    let d = slow();
    let s = &d.app.store;
    let (big, next, other) = (d.add("큰 일"), d.add("같은 스레드의 다음 일"), d.add("다른 스레드의 일"));
    let list = missions::read(&json!([{"title": "자료 모으기"}, {"title": "모아 쓰기", "after": [1]}]));
    missions::split(&d.app, big, &list, false);
    s.update_job_quiet(big, json!({"status": "running"}));
    let (a, b) = (threads::open(s, None, "가"), threads::open(s, None, "나"));
    for (job, t) in [(big, a), (next, a), (other, b)] {
        threads::attach(s, "job", job, t);
    }
    d.start();
    let (one, two, three) = (times(&d, big), times(&d, next), times(&d, other));
    assert!(two.0 >= one.1, "같은 스레드에서는 미션이 다 끝난 뒤에 시작한다: {one:?} {two:?}");
    assert!(three.0 < one.1, "다른 스레드의 일은 기다리지 않는다");
}

#[test]
fn missions_wait_until_their_big_job_stands_in_line() {
    let d = slow();
    let s = &d.app.store;
    let (first, big) = (d.add("앞 일"), d.add("큰 일"));
    s.update_job_quiet(big, json!({"status": "planning", "after": first.to_string()}));
    missions::split(&d.app, big, &missions::read(&json!([{"title": "자료 모으기"}, {"title": "모아 쓰기", "after": [1]}])), false);
    let kids = || s.q("SELECT * FROM jobs WHERE parent=? ORDER BY id", [big]);
    assert!(kids().len() == 2 && kids().iter().all(|k| k.s("status") == "queued" && !missions::after_done(&d.app, k)));
    d.start();
    let one = times(&d, first);
    assert!(kids().iter().all(|k| k.s("status") == "queued"), "앞 일이 끝나도 큰 일이 줄에 서기 전에는 나서지 않는다");
    s.update_job(big, json!({"status": "queued"}));
    crate::work::kick(&d.app);
    times(&d, big);
    assert!(kids().iter().all(|k| k.f("started") >= one.1));
}

#[test]
fn a_big_job_waits_with_its_missions_for_the_work_before_it() {
    let d = slow();
    let s = &d.app.store;
    let (first, big) = (d.add("앞 일"), d.add("큰 일"));
    let list = missions::read(&json!([{"title": "자료 모으기"}, {"title": "모아 쓰기", "after": [1]}]));
    missions::split(&d.app, big, &list, false);
    s.update_job_quiet(big, json!({"status": "queued", "after": first.to_string()}));
    d.start();
    let (one, _) = (times(&d, first), times(&d, big));
    let kids = s.q("SELECT started FROM jobs WHERE parent=?", [big]);
    assert!(kids.len() == 2 && kids.iter().all(|k| k.f("started") >= one.1));
}

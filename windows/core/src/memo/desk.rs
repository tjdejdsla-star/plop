//! 메모를 보는 자리(server/memo.py once·loop): 담은 링크를 열어 보고, AI 에게 따져 보게 하고, 때가 된 것을 꺼내 묻는다.
//! 스레드를 붙잡아 두지 않는다: 담거나 고쳤을 때(poke)와 때마다(tick) 짧게 띄우고, 볼 것이 없으면 끝난다. 한 번에 하나만 본다.
use super::{ask, open, think};
use crate::pieces::safely;
use crate::prelude::*;
use crate::reading::net::Web;
use parking_lot::Mutex;

/// 켜고 끄기와 횟수. 설정의 memo 에 적은 것만 바뀐다.
pub struct Conf {
    pub on: bool,
    /// 링크만 보낸 말을 조용히 담는다
    pub quiet: bool,
    pub per_hour: i64,
    pub per_day: i64,
    /// 하루에 꺼내 묻는 수
    pub out_per_day: i64,
    /// 내 차례가 이보다 많이 쌓였으면 묻지 않는다
    pub max_turns: i64,
    /// 이만큼은 알맞아야 꺼낸다(0~100)
    pub fit: i64,
    /// 이 날 안에 움직인 프로젝트에만 쓸 곳이 있다고 본다
    pub live_days: f64,
    /// 요즘 움직였다고 보는 시간
    pub move_hours: f64,
    /// 담고 나서 이만큼은 묻지 않는다
    pub rest_hours: f64,
    /// AI 를 기다리는 시간(초)
    pub timeout: u64,
}

pub fn conf() -> Conf {
    let all = conf::get();
    let c = &all["memo"];
    let n = |k: &str, d: f64| c[k].as_f64().filter(|v| *v >= 0.0).unwrap_or(d);
    Conf {
        on: c["on"] != false,
        quiet: c["quiet"] != false,
        per_hour: n("per_hour", 6.0) as i64,
        per_day: n("per_day", 30.0) as i64,
        out_per_day: n("out_per_day", 1.0) as i64,
        max_turns: n("max_turns", 3.0) as i64,
        fit: n("fit", 70.0) as i64,
        live_days: n("live_days", 14.0),
        move_hours: n("move_hours", 48.0),
        rest_hours: n("rest_hours", 3.0),
        timeout: n("timeout", 420.0) as u64,
    }
}

#[derive(Default)]
struct Run {
    on: bool,
    /// 보는 사이 새로 담은 것이 있다
    again: bool,
}

#[derive(Default)]
struct Desk {
    run: Mutex<Run>,
    busy: Mutex<Option<i64>>,
}

/// 지금 보고 있는 메모.
pub fn busy(app: &A) -> Option<i64> {
    *app.of::<Desk>().busy.lock()
}

/// 볼 것이 있으면 본다. 이미 보는 중이면 끝나고 한 번 더 본다.
pub fn poke(app: &A) {
    if cfg!(test) {
        return; // 시험은 바깥에 나가거나 진짜 AI 를 부르지 않는다. 걸음마다 바로 부른다
    }
    let desk = app.of::<Desk>();
    {
        let mut run = desk.run.lock();
        if run.on {
            run.again = true;
            return;
        }
        run.on = true;
    }
    let app = app.clone();
    App::thread("메모 보기", move || loop {
        let mut more = true;
        while more && !app.closing() {
            more = false;
            safely("memo", "메모 보기", || more = step(&app));
            *desk.busy.lock() = None;
        }
        let mut run = desk.run.lock();
        if !std::mem::take(&mut run.again) || app.closing() {
            run.on = false;
            break;
        }
    });
}

/// 한 걸음. 한 일이 있으면 true.
fn step(app: &A) -> bool {
    if !conf().on {
        return false;
    }
    let desk = app.of::<Desk>();
    if let Some(m) = open::next(&app.store) {
        *desk.busy.lock() = Some(m.i("id"));
        open::look(&app.store, &Web::default(), &m);
        return true;
    }
    if let Some(id) = think::next(app) {
        *desk.busy.lock() = Some(id);
        think::ponder(app, id);
        return true;
    }
    ask::try_out(app);
    false
}

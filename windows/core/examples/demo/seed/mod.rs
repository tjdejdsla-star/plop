//! 보기 자료. 지어낸 사람 하나(동네 빵집을 하고 독서 모임을 여는 사람)의 며칠을 채운다.
//! 파일마다 프로젝트나 화면 하나를 맡는다. 스레드의 모든 상태가 어디에 있는지는 README.md 의 표를 본다.
mod auto;
mod budget;
mod club;
mod code;
mod home;
pub mod links;
mod loose;
mod many;
mod memos;
mod own;
mod shop;
mod trip;

use crate::place::{Options, Place};
use crate::world::World;
use plop_core::prelude::*;
use plop_core::{pieces, threads, work};
use std::sync::Arc;

pub fn fill(app: &A, _place: &Place, opt: &Options) {
    if opt.empty {
        return;
    }
    let w = World { app: app.clone(), ko: opt.ko, now: now(), work: conf::work_dir() };
    // 채우는 동안에는 줄에 선 일이 시작되지 않게
    app.store.set("paused", true);
    // 알림도 멈춘다. 두면 지난 일이 모두 지금 막 생긴 것처럼 대화에 쌓인다
    let hold = app.store.notify_hold.write().replace(Arc::new(|_, _, _, _| true));
    // 지어낸 자료라 디스크에 다 적힐 때까지 줄마다 기다리지 않는다
    app.store.script("PRAGMA synchronous=OFF");
    code::fill(&w);
    shop::fill(&w);
    trip::fill(&w);
    club::fill(&w);
    budget::fill(&w);
    loose::fill(&w);
    home::fill(&w);
    memos::fill(&w);
    auto::fill(&w);
    links::fill(&w, opt.links);
    own::fill(&w);
    if opt.many {
        many::fill(&w);
    }
    news(&w);
    clock::back();
    app.store.script("PRAGMA synchronous=NORMAL");
    *app.store.notify_hold.write() = hold;
    app.store.set("paused", false);
    app.store.changed();
    work::kick(app);
    // 켜고 몇 초 뒤에야 달라지는 것(놓친 예약의 물음, 깨어 있기)을 미리 끝내, 주소를 적은 때부터 화면이 그대로다
    for p in pieces::PIECES.iter().filter(|p| (1..=20).contains(&p.every)) {
        pieces::safely(p.name, "채운 뒤", || (p.tick)(app));
    }
}

/// 스레드가 내 차례나 새 결과가 된 순간의 한 줄을 그때의 시각으로 대화에 남긴다.
fn news(w: &World) {
    let moved = w.s().q("SELECT id,updated FROM threads WHERE state!='hidden' AND archived_at IS NULL AND deleted_at IS NULL ORDER BY updated,id", []);
    for t in moved {
        clock::stand_at(t.f("updated"));
        threads::inbox::add_news(w.s(), t.i("id"));
    }
}

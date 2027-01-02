//! 보기 자료. 지어낸 사람 하나(동네 빵집을 하고 독서 모임을 여는 사람)의 며칠을 채운다.
//! 파일마다 프로젝트나 화면 하나를 맡는다. 스레드의 모든 상태가 어디에 있는지는 README.md 의 표를 본다.
mod auto;
mod budget;
mod cards;
mod club;
mod code;
mod home;
pub mod last;
pub mod links;
mod loose;
mod many;
mod memos;
pub mod outside;
mod own;
mod phone;
mod relay;
mod shop;
mod trip;

use crate::place::{Options, Place};
use crate::world::World;
use plop_core::prelude::*;
use plop_core::work;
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
    cards::fill(&w);
    relay::fill(&w);
    phone::fill(&w);
    home::fill(&w);
    memos::fill(&w);
    auto::fill(&w);
    links::fill(&w, opt.links);
    own::fill(&w);
    if opt.many {
        many::fill(&w);
    }
    last::in_time(&w);
    last::news(&w);
    last::files(&w.work, w.now);
    clock::back();
    app.store.script("PRAGMA synchronous=NORMAL");
    *app.store.notify_hold.write() = hold;
    app.store.set("paused", false);
    app.store.changed();
    work::kick(app);
    last::ticks(app);
}

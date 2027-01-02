//! plop 의 몸통. 한 줄을 받아 이 PC 의 AI 들에게 맡기고 결과를 모은다.
//! 윈도우 창(windows/app)과 화면 없이 도는 것(plop-core)이 함께 쓴다.
#[macro_use]
mod spoken;

pub mod addons;
pub mod agents;
pub mod app;
pub mod awake;
pub mod backup;
pub mod basic;
pub mod brain;
pub mod bring;
pub mod channels;
pub mod choice;
pub mod chrome;
pub mod cli;
pub mod command;
pub mod conf;
pub mod connectors;
pub mod controls;
pub mod daily;
#[cfg(not(target_os = "macos"))]
pub mod desk;
pub mod diag;
pub mod dig;
pub mod direct;
pub mod drafts;
pub mod draw;
pub mod engines;
pub mod evolve;
pub mod expert;
pub mod extend;
pub mod feed;
pub mod firstrun;
mod front;
pub mod gate;
pub mod gitpr;
pub mod google;
pub mod guard;
pub mod hands;
pub mod hitch;
pub mod http;
pub mod i18n;
pub mod keybox;
pub mod kin;
pub mod lastask;
pub mod limitwatch;
pub mod link;
pub mod listen;
pub mod logs;
#[cfg(target_os = "macos")]
pub mod macask;
pub mod macview;
pub mod memo;
pub mod memory;
pub mod messages;
pub mod mine;
pub mod models;
pub mod moving;
pub mod notice;
pub mod os;
pub mod outside;
pub mod own;
pub mod paths;
pub mod peers;
pub mod permissions;
pub mod phone;
pub mod pieces;
pub mod ports;
pub mod project;
pub mod prompts;
pub mod proxy;
pub mod push;
pub mod reading;
pub mod result;
pub mod rich;
pub mod route;
pub mod rules;
pub mod schedule;
pub mod seek;
pub mod sessions;
pub mod settings;
pub mod share;
pub mod ship;
pub mod signals;
pub mod site;
pub mod state;
pub mod status;
pub mod storage;
pub mod store;
pub mod suggest;
pub mod taken;
pub mod talk;
#[cfg(test)]
pub mod temp;
pub mod term;
pub mod terminal_ai;
#[cfg(test)]
mod testing;
pub mod threads;
pub mod toolkit;
pub mod turn;
pub mod update;
pub mod usage;
#[macro_use]
pub mod util;
pub mod voice;
pub mod web;
pub mod work;
pub mod workbench;
pub mod workfolders;

/// 조각을 쓸 때 늘 함께 쓰는 것.
pub mod prelude {
    pub use crate::app::{App, A};
    pub use crate::http::{bad, ok, Bad, Reply, Res, Router, Rq};
    pub use crate::pieces::Piece;
    pub use crate::store::{Row, Store};
    pub use crate::util::*;
    pub use crate::{conf, note};
    pub use serde_json::{json, Map, Value};
}

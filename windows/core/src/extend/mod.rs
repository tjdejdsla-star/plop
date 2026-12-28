//! 붙인 것 모두를 한 목록으로(server/extend.py, kit.py): 내 기능, 받은 꾸러미, 스킬, MCP 서버, 언어, AI.
//!
//!   items    한 목록, 켜고 끄기, 지우기
//!   servers  AI 도구에 달아 둔 MCP 서버: 읽기, 지금 상태, 일마다 고르기
//!   connect  이름으로 알아듣는 서비스(Notion, Linear …)를 잇기
//!   card     사람이 정할 것을 '내 차례' 카드로
//!   source   주소·폴더·글을 받아 임시 자리에 펼치기
//!   review   펼친 것이 무엇인지와 위험한 곳
//!   staged   받아 둔 것 하나: 살펴보기 → 붙이기나 버리기
//!   pack     붙인 꾸러미와 내 스킬
//!   gear     일하는 AI 하나에 붙일 것 고르기
//!   look     딸린 스킬 "기본 디자인": 화면을 만드는 일의 바탕
//!   newer    git 에서 받은 것의 새 판
//!   shelf    받아 쓰기 좋은 꾸러미의 목록
//!   share    파일로 보내기, 저장 없이 한 번 해 보기
//!   heard    작성칸에서 알아듣기
//!   pages    화면이 부르는 주소
//!
//! 받은 것은 붙이기를 누르기 전에는 임시 자리에만 있고, 받는 동안 아무것도 실행하지 않는다.
pub mod card;
mod connect;
mod gear;
mod heard;
mod items;
mod look;
mod newer;
mod pack;
mod pages;
mod review;
mod servers;
mod share;
mod shelf;
mod source;
mod staged;
#[cfg(test)]
mod tests;
use crate::prelude::*;
use parking_lot::Mutex;

pub use card::{needs, tables, THREADS};
pub use connect::speaks as names_service;
pub use gear::{for_acp, for_codex, for_job, Gear};
pub use heard::heard;
pub use pack::{keep_keys, root as bundle, seal, take_keys, MINE, NOTE};
pub use servers::{at as servers_at, names as server_names, project_renamed, refresh as look_at_servers, wait as wait_for_servers};

/// 켜져 있는 동안만 기억하는 것.
#[derive(Default)]
struct Live {
    servers: Mutex<servers::Status>,
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let s = &app.store;
    let says = crate::addons::commands(s);
    out.insert("extend".into(), json!({"cards": card::open_cards(s).len(), "updates": newer::waiting(s).len(), "commands": says}));
}

fn start(app: &A) {
    staged::recover(app);
}

/// 연결을 기다리는 카드가 있으면 이어졌는지 보고, 하루에 한 번 새 판을 찾는다.
fn tick(app: &A) {
    if card::open_cards(&app.store).iter().any(|c| c.s("kind") == "connect") {
        servers::refresh(app, false);
    }
    if conf::get()["extend"]["updates"] != false {
        newer::daily(app);
    }
}

pub const PIECE: Piece = Piece { name: "extend", also: &[("kit", 1)], routes: pages::routes, state, start, every: 300, tick, ..Piece::NONE };

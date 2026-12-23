//! 여러 PC 를 한 목록으로(server/peers.py). 잇기는 윈도우용에 아직 없어 이 PC 만 있다고 답하고, 붙이려 하면 그 까닭을 말한다.
use crate::link::pc_name;
use crate::prelude::*;

const NOT_YET: &str = pc!("다른 PC 를 붙이는 기능은 윈도우용 plop 에 아직 없어요.");

pub const PIECE: Piece = Piece {
    name: "peers",
    routes: |r| {
        r.get("/peers", |_, _| Ok(json!({"me": pc_name(), "peers": [], "why": NOT_YET}).into()));
        r.get("/peers/all", |_, _| Ok(json!({"items": [], "macs": [pc_name()]}).into()));
        r.post("/peers", |_, _| bad(501, NOT_YET));
    },
    ..Piece::NONE
};

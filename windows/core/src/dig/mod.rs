//! 메모 화면(찾아온 것, 저장한 것, 적용한 것, 휴지통)을 한 벌로 내주는 자리. 자료는 suggest 와 memo 가 그대로 갖고, 여기서는 모아서 보이고 손짓을 나눠 준다.
//!
//!   list   네 칸과 지난 것(item: 자료 하나의 모양). 일주일 지나면 지난 것으로 넘긴다
//!   acts   담기, 버리기, 복구, 맡기기, 더 알아보기, 덧붙이기
//!   art    자료마다 그림 한 장. AI 는 모양만 적고 그리기는 draw(입체)와 line(선)이 한다
//!
//! 예전 앱이 쓰는 /memos 와 /suggest 는 그대로 있다.
mod acts;
mod art;
mod item;
mod line;
mod list;
#[cfg(test)]
mod tests;
use crate::prelude::*;
use crate::suggest;

fn settings(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    if !d["on"].is_null() && !d["on"].is_boolean() {
        return bad(400, "먼저 찾아오기 설정을 확인해 주세요.");
    }
    if !d["art"].is_null() {
        art::choose(s, st(&d["art"]))?;
        art::poke(app);
    }
    if let Some(on) = d["on"].as_bool() {
        suggest::turn(s, on);
    }
    s.changed();
    Ok(list::page(app).into())
}

fn act(app: &A, rq: &Rq) -> Res {
    let d = rq.json().unwrap_or(Value::Null);
    Ok(acts::act(app, rq.s(0), rq.s(1), &d)?.into())
}

fn routes(r: &mut Router) {
    r.get("/dig", |app, _| Ok(list::page(app).into()));
    r.get("/dig/pic/{s}", art::send);
    r.post("/dig/settings", settings);
    r.post("/dig/{s}/{open|keep|unkeep|drop|back|do|more|note|fold|front}", act);
}

pub const PIECE: Piece = Piece { name: "dig", routes, every: 30, tick: art::poke, ..Piece::NONE };

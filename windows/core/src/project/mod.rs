//! 프로젝트마다 묶어 두는 것: 폴더, 규칙, 환경 값, 도구. 그 프로젝트의 일에 저절로 건넨다
//! (server/projhome.py, siteopts.py, ports.py 의 scripts, workmore.py 의 folders).
//!   rules    정해 둔 것 읽고 적기        fit      칸마다 맞는 값인지
//!   folders  폴더 묶기, 받기, 찾기       look     그림과 색
//!   env      .env 에서 값 옮기기         tools    늘 붙이는 도구와 연결, 한눈에 보기
//!   guess    준비 명령의 초안            note     일에 건네는 말과 커밋 첫 줄
//!   scripts  폴더에 적힌 명령 돌리기
mod env;
mod fit;
mod folders;
mod guess;
mod look;
pub mod note;
pub mod rules;
mod scripts;
#[cfg(test)]
mod tests;
mod tools;

pub use env::of_job as env;
pub use tools::servers;

use crate::pieces::Piece;

pub const PIECE: Piece = Piece {
    name: "projhome",
    also: &[("siteopts", 1)],
    routes: |r| {
        r.get("/projects/look", look::all);
        r.get("/projects/{s}/folders", folders::show);
        r.post("/projects/{s}/folders", folders::link);
        r.get("/project/{s}/folders", folders::show);
        r.post("/project/{s}/folders", folders::set);
        r.get("/project/{s}/rules", rules::show);
        r.post("/project/{s}/rules", rules::set);
        r.get("/project/{s}/rules/guess", guess::show);
        r.get("/project/{s}/scripts", scripts::show);
        r.post("/project/{s}/scripts/run", scripts::run);
        r.get("/project/{s}/tools", tools::show);
        r.post("/project/{s}/tools", tools::set);
        r.get("/project/{s}/bot", tools::bot);
        r.get("/project/{s}/icon", look::picture);
        r.post("/project/{s}/env/import", env::import);
    },
    ..Piece::NONE
};

//! 이 PC 의 다른 프로그램이 plop 을 쓰는 문(server/server.py 의 /agent, server/bridges.py 의 좁은 키, server/plopcall.py).
//!
//!   mail     에이전트의 우편함: 알리고, 묻고, 시킨 말을 받는다
//!   keys     바깥 프로그램에 주는 좁은 키
//!   tools    맡긴 일이 plop 에게 다시 부탁하는 도구
//!   left     결과 끝에 적어 청하는 줄(로그인, 예약, 맡기기, 묻기)
//!   outside  바깥 AI 가 일을 맡기고 결과를 받는 도구
//!   signin   저장된 계정으로 로그인(Mac)
//!   shape    맡긴 쪽이 바라는 답의 꼴
//!   mcp      위의 도구를 AI 프로그램에 내는 작은 프로그램(표준 입출력)
//!
//! 여기로 들어온 부탁은 맡긴 쪽보다 넓은 권한을 얻지 못하고, 저를 막은 카드에 스스로 답하지 못한다.
pub mod keys;
pub mod left;
mod mail;
pub mod mcp;
mod outside;
pub mod shape;
#[cfg(any(test, all(target_os = "macos", not(feature = "practice"))))]
pub(crate) mod signin;
#[cfg(test)]
mod tests;
mod tools;
use crate::prelude::*;
use crate::store::Finish;

pub(crate) use tools::assigned_by;
pub use tools::{server, signs_in, why};

/// 설정 파일의 "extend": {"plop_tools": false} 로 끈다.
fn off() -> bool {
    conf::get()["extend"]["plop_tools"] == json!(false)
}

/// 글에 붙일 프로젝트 표시. 표시를 깨는 글자는 뺀다.
fn project_tag(v: &Value) -> String {
    let name = one_line(&st(v).replace(['(', ')'], " "));
    if name.is_empty() {
        String::new()
    } else {
        format!(" (프로젝트: {})", head(&name, 40))
    }
}

/// /capture 의 답에서 생긴 일의 번호.
fn made(out: &Value) -> Vec<i64> {
    out["parts"].as_array().into_iter().flatten().filter_map(|p| p["id"].as_i64()).collect()
}

/// 끝난 일인가.
fn over(j: &Row) -> bool {
    ["done", "failed", "canceled"].contains(&j.s("status"))
}

fn routes(r: &mut Router) {
    mail::routes(r);
    keys::routes(r);
    tools::routes(r);
    outside::routes(r);
}

fn finished(app: &A, j: &Row, f: &Finish) {
    tools::end(app, j.i("id"));
    left::finished(app, j, f);
}

pub const PIECE: Piece = Piece { name: "plopcall", also: &[("bridges", 1)], routes, finished, every: 5, tick: left::tick, ..Piece::NONE };

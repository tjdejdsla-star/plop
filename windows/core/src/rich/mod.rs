//! 대화 답을 내용에 맞는 모양으로(server/richtalk.py): 곳·작품 카드, 일정, 견주기, 큰 숫자, 차트, 영상, 링크.
//!   read  답에 적은 블록을 읽어 글 덩이로      seek  사진과 영상을 인터넷에서 찾기
//!   look  카드의 모양을 내용으로 고르기        fill  찾아 둔 것을 덩이에 끼우고, 영상과 링크를 알아보기
//!   spot  곳의 주소와 지도 그림(Mac)               graph 차트를 내용에 맞는 도표로
//!   glance 한눈에 도식
//!
//! 답하는 AI 는 블록 이름만 적는다(prompts/talk.md). 덩이의 칸은 server/API.md 의 "답의 모양"에 있다.
//! 화면은 모르는 칸을 지나치고 글과 표로 그린다. 끄기: 설정 richtalk false.
mod fill;
mod glance;
mod graph;
mod look;
mod read;
mod seek;
mod spot;

pub use fill::{carried, fill, links};
pub use glance::flow;
pub use read::{block, flatten, names};
pub use seek::{enrich, Found};

/// 찾아 둔 것이 화면에 갈 말에 잠깐 머무는 칸. 대화 줄에는 extra.rich 로 적고, result::dress 가 덩이에 끼우며 뗀다.
pub const FOUND: &str = "_rich";

/// 곳의 주소와 지도 그림까지 찾을 수 있나.
pub fn knows_places() -> bool {
    on() && spot::tool().is_some()
}

fn on() -> bool {
    crate::conf::get()["richtalk"] != false
}

#[cfg(test)]
mod tests;

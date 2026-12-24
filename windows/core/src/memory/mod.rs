//! 기억(server/aboutme.py, memsheet.py): 한 번 말해 준 기준과 사정을 적어 두고, 답하고 일할 때 AI 에게 함께 건넨다.
//!
//!   sheet  사람이 읽고 고치는 마크다운(자료 폴더의 memory/나.md, memory/프로젝트/<이름>.md). 이것이 원본이다
//!   book   나에 대한 기억의 목록: 번호와 때, 지운 것(7일 동안 되돌린다), 적을지 물어 둔 것
//!   say    "기억해 줘: …", "방금 거 잊어 줘" 처럼 말로 하는 것. AI 를 거치지 않는다
//!   give   대화와 일에 건넬 줄을 고르고, 대화 AI 가 답 끝에 적은 `[기억] …` 을 받는다
//!   me     기억을 하나씩 읽고 고치는 주소(설정의 '나를 기억하기')
//!   pages  한 장씩 읽고 고치는 주소, 겹친 기억 정리
//!
//! 비밀번호, 열쇠, 개인정보처럼 보이는 것은 어느 길로 와도 적지도 건네지도 않는다(words::secret).
mod book;
mod give;
mod me;
mod pages;
mod say;
mod sheet;
#[cfg(test)]
mod tests;
mod words;
use crate::prelude::*;
use parking_lot::Mutex;

pub use give::{for_talk, for_work, interests, learn, still, Given};
pub use say::{at_once, keep_line};
pub use sheet::{renamed as project_renamed, text as project_text};
pub use words::secret;

/// 기억 한 줄로 적을 수 있는 글인가.
pub fn fits(text: &str) -> bool {
    words::refuse(text).is_none()
}

/// 다른 곳에 적어 두었던 한 줄을 옮겨 적는다. 프로젝트 이름이 있으면 그 프로젝트의 한 장에. 못 적으면 거짓.
pub fn bring(app: &A, text: &str, project: Option<&str>) -> bool {
    match project {
        Some(name) => sheet::add(app, name, text),
        None => !matches!(book::change(app, |b| (b.put(text, "import", None, book::rules().most), true)), book::Put::No(_)),
    }
}

/// 켜져 있는 동안 들고 있는 것.
#[derive(Default)]
struct Memory {
    /// 읽고 고쳐 적는 동안 하나씩
    one: Mutex<()>,
    /// 정리를 권할지 마지막으로 세어 본 때와 그 답
    hint: Mutex<Option<(f64, Value)>>,
}

fn routes(r: &mut Router) {
    me::routes(r);
    pages::routes(r);
}

pub const PIECE: Piece = Piece { name: "memory", also: &[("memsheet", 1), ("aboutme", 1)], routes, state: pages::state, ..Piece::NONE };

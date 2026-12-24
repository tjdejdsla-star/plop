//! 내 기능(server/addons.py, addonplan.py): 사람마다 자기 일에 맞춰 붙였다 떼는 작은 에이전트.
//!
//!   book    기능 하나 = 자료 폴더의 addons/<이름>/ (addon.json, prompt.md)
//!   when    언제 도는지
//!   run     한 차례: 가져오기 → AI → 반영 → 알리기
//!   desk    만들고 고치고 지우고 되살리기
//!   ask     "주간회의 정리해 줘"처럼 부르면 지금 한 번
//!   tool    켜 둔 도구를 일하는 AI 에게 알리기
//!   keys    찾기 창에 더하는 명령과 단축키
//!   hook    일이 시작하고 끝날 때, 물을 때, 도구를 쓰기 전에 끼어들기
//!   plan    "…하는 에이전트 만들어 줘" → 제안 한 장 → 붙이기
//!   edit    말 한 줄로 고치기
//!   trial   저장하거나 알리지 않고 한 번 해 보기
//!   pages   화면이 부르는 주소
//!
//! 명령을 돌리는 기능은 이 PC 의 자료 폴더에서만 붙는다. 주소로는 명령을 적을 수 없다(남이 명령을 심지 못하게).
//! Mac 판에 딸려 있던 기능(새 아이폰·Mac 앱 만들기, 이어진 커넥터 읽기)은 윈도우에서 되지 않아 담지 않았다.
mod ask;
mod book;
mod card;
mod desk;
mod edit;
mod hook;
mod keys;
mod pages;
mod plan;
mod run;
#[cfg(test)]
mod tests;
mod tool;
mod trial;
mod when;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashSet;

pub use ask::at_once;
pub use book::{commands, fits_id, get, last_key, load, root, Addon};
pub use card::{clean as clean_card, is_day, today as clean_today};
pub use desk::{delete, purge, trash, update};
pub use hook::{rule, start_note};
pub use keys::palette;
pub use plan::{heard, needs, tables, THREADS};
pub use tool::{list as tools, note as tools_note};
pub use trial::trial;

/// 켜져 있는 동안만 기억하는 것.
#[derive(Default)]
struct Live {
    /// 지금 도는 기능
    busy: Mutex<HashSet<String>>,
    /// 끼어들 자리를 어디까지 보았나
    seen: Mutex<Option<hook::Seen>>,
}

/// 시험할 때는 스스로 돌지 않는다.
fn resting() -> bool {
    std::env::var("PLOP_ADDONS").is_ok_and(|v| v == "0")
}

fn tick(app: &A) {
    if !resting() {
        run::due(app, now());
    }
}

fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("addons".into(), book::shown(app));
}

pub const PIECE: Piece = Piece {
    name: "addons",
    also: &[("addonplan", 1)],
    routes: pages::routes,
    state,
    start: plan::recover,
    every: 60,
    tick,
    finished: hook::finished,
    ..Piece::NONE
};
/// 새로 생긴 카드와 말, 작업 자리를 보고 그때 도는 기능을 돌린다.
pub const HOOKS: Piece = Piece { name: "addon-hooks", every: 10, tick: hook::watch, ..Piece::NONE };

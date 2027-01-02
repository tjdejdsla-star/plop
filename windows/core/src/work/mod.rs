//! 맡은 일을 돌린다: 줄 세우기, AI 부르기, 이어 하기, 멈추기, 끝맺기(server/worker.py 의 일 부분).
//!
//!   queue     줄 돌리기. 무엇을 언제 시작하는지(waits: 못 시작한 일이 기다리는 까닭, ram·disk: 모자라면 늦추기)
//!   run       일 하나. 맡은 AI 가 안 되면 다음 AI 로
//!   turn      AI 를 한 번 부르기. 오는 것을 저장소에 적는다
//!   ending    끝맺기와 멈춘 까닭
//!   followup  이어서 시키기, 다시 하기, 설정 바꾸기
//!   hold      멈춰 두기와 이어서 하기. 한도·인터넷·로그인·저장 공간 때문에 선 일이 저절로 잇기
//!   control   시작 전 글 고치기, 앞으로 옮기기, 하던 일 바꾸기, 모두 그만두기, 터미널로 열기
//!   again     고친 본체를 넣은 뒤 하던 일이 끝나면 다시 켜기
//!   remarks   결과에 남긴 메모를 모아 다시 맡기기
//!   missions  미션으로 나눈 일과 다른 AI 의 검토
//!   before    시작 전 카드의 답을 기다리기
//!   early     확인이 남은 일의 결과를 먼저 보이기
//!   trial     끝난 일을 다른 대화의 AI 가 직접 돌려 보고 판정하기
//!   finish    완주: 만들고, 다른 AI 가 직접 해 보고, 고치기를 다 될 때까지
//!   handoff   끊긴 일의 넘김 파일과 바통
//!   offline   연결이 끊겨 시작도 못 한 일을 저절로 다시 하기(rest: 한도가 풀릴 때까지 쉬기)
//!   prompt    AI 에게 줄 글(lean: 일에 맞는 안내만, fit: 본체에 없는 도구 바꾸기)
pub mod again;
mod aloud;
pub mod before;
#[cfg(test)]
mod before_tests;
mod choose;
mod chosen;
#[cfg(test)]
mod chosen_tests;
#[cfg(test)]
mod clash_tests;
mod control;
#[cfg(test)]
mod control_tests;
mod desk;
mod disk;
#[cfg(test)]
mod draft_tests;
pub mod early;
mod ending;
#[cfg(test)]
mod ending_tests;
#[cfg(test)]
pub mod fake;
pub mod finish;
mod fit;
mod folders;
#[cfg(test)]
mod follows_tests;
mod followup;
mod handoff;
pub mod hold;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod kin_tests;
#[cfg(test)]
mod landed_tests;
#[cfg(all(test, unix))]
mod last_tests;
mod lean;
#[cfg(all(test, unix))]
mod link_tests;
pub mod missions;
mod offline;
#[cfg(all(test, unix))]
mod own_tests;
#[cfg(all(test, unix))]
mod pr_tests;
mod prompt;
mod queue;
mod quick;
#[cfg(test)]
mod race_tests;
mod ram;
mod remarks;
pub mod rest;
mod review;
#[cfg(all(test, unix))]
mod review_tests;
mod routes;
#[cfg(test)]
mod rule_tests;
mod run;
#[cfg(test)]
mod ship_tests;
mod shots;
#[cfg(test)]
mod site_tests;
#[cfg(test)]
mod stale_tests;
pub mod steps;
#[cfg(test)]
mod tests;
pub mod trial;
#[cfg(test)]
mod trial_tests;
mod turn;
pub mod waits;

pub use choose::{based, front, second, BIG};
pub use chosen::Chosen;
pub use desk::{checking, owner};
pub use folders::{folder_of, home_of};
pub use followup::{amend, carry_on, configure, follow, say, Once};
pub(crate) use followup::{is_auto, renames};

use crate::app::A;
use crate::lastask;
use crate::pieces::Piece;
use crate::site::rec;
use crate::store::{Row, Store};
use crate::util::*;
use desk::{desk, Halt};
use serde_json::json;

/// 줄에 선 일이 있는지 보고 돌리게 깨운다. 일을 새로 넣거나 상태를 바꾼 뒤에 부른다.
pub fn kick(app: &A) {
    desk(app).ring();
}

/// 도는 일이나 줄에 선 일을 멈춘다. 멈췄으면 true. 미션으로 나눈 일이면 딸린 미션도 함께 멈춘다.
pub fn cancel(app: &A, jid: i64) -> bool {
    let s = &app.store;
    let Some(j) = s.job(jid).filter(|j| ["planning", "queued", "running", "failed"].contains(&j.s("status"))) else { return false };
    let root = rec::owner(&j);
    if j.s("status") != "failed" {
        lastask::unsay(s, root, true); // 앞서 받은 허락으로 더 하지 않는다
    }
    if j.s("kind") == "project" {
        // 하나씩 그만두면 그사이에 일꾼이 남은 미션을 집어 간다
        s.x("UPDATE jobs SET status='canceled', finished=?, hold=NULL WHERE parent=? AND status='queued' AND followup IS NULL", (now(), jid));
    }
    let running = desk(app).halt(jid, Halt::Cancel);
    if !running {
        if has_result(&j) && j.b("followup") {
            // 아직 시작하지 않은 이어 하기를 그만두면 앞 결과로 되돌린다
            let at = s.one("SELECT at FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", [jid]).map_or_else(now, |r| r.f("at"));
            let plan = s.drop_pending_followup_plan(&j);
            s.update_job(jid, json!({"status": "done", "step": 4, "followup": null, "error": null, "hold": null, "finished": at, "plan": plan}));
            crate::drafts::undone(s, jid);
            lastask::settle(app, root); // 앞 결과의 확인은 아직 남아 있다
            return true;
        }
        s.update_job(jid, json!({"status": "canceled", "finished": now(), "followup": null, "hold": null}));
        s.cancel_asks_of(jid); // 시작 전에 묻던 카드가 그만둔 일에 남지 않게
        lastask::forget(app, &j, GAVE_UP);
    }
    if j.s("kind") == "project" {
        for k in s.children(jid) {
            s.cancel_asks_of(k.i("id"));
            cancel(app, k.i("id"));
        }
    } else if let Some(p) = j.oi("parent").filter(|p| *p > 0 && !running) {
        missions::step(app, p);
        lastask::settle(app, p);
    }
    desk(app).ring();
    true
}

/// 줄에 선 일이 시작하지 않고 기다리는 까닭.
pub fn waits_for(app: &A, jid: i64) -> Option<String> {
    waits::of(&app.store, jid)
}

/// 멈춘 일을 다시 한다.
pub fn retry(app: &A, jid: i64) -> Result<(), String> {
    followup::retry(app, jid)
}

/// 끊긴 차례를 이어 적은 글(data/handoff/<일>.md). 없으면 None.
pub fn handoff_note(jid: i64) -> Option<std::path::PathBuf> {
    Some(handoff::file(jid)).filter(|p| p.is_file())
}

/// 다른 일에 알려 줄 것: 앞 차례의 바통과 사용자가 답한 것.
pub fn learned(app: &A, jid: i64) -> Vec<String> {
    handoff::learned(app, jid)
}

/// 이 일이 고친 파일(AI 가 부른 도구에서 본 것).
pub fn wrote(s: &Store, jid: i64) -> Vec<String> {
    handoff::edited(s, jid)
}

/// 지금 도는 일 번호.
pub fn running(app: &A) -> Vec<i64> {
    desk(app).ids()
}

/// 그만둔 일의 카드를 내리며 남기는 말
const GAVE_UP: &str = "일을 그만둬서 내렸어요";

/// 끝낸 결과가 있는 일인가: 끝났거나, 끝낸 뒤 이어 하다 멈춘 일.
fn has_result(j: &Row) -> bool {
    j.s("status") == "done" || j.b("summary") || j.b("path")
}

/// 이름 뒤에 이/가를 붙인다.
fn ga(word: &str) -> String {
    format!("{word}{}", if jong(word) { "이" } else { "가" })
}

/// 끌 때: 도는 AI 를 모두 끝낸다. 하던 일은 저장소에 그대로 남아 다시 켤 때 잇는다.
fn stop(app: &A) {
    finish::closing(app);
    for id in desk(app).ids() {
        desk(app).halt(id, Halt::Closing);
    }
}

pub const PIECE: Piece = Piece {
    name: "work",
    also: &[("jobctl", 1)],
    routes: routes::routes,
    state: queue::state,
    finished: remarks::finished,
    start: |app| {
        finish::start(app);
        queue::start(app);
    },
    stop,
    ..Piece::NONE
};

//! 시안 고르기(server/drafts.py): 취향으로 고를 만한 것을 만드는 일이면 서로 다른 시안을 여러 개 만들게 하고, 사람이 하나를 고르면 그 안으로 마무리한다.
//!   want   몇 개를 만들지             words  일을 시킬 때와 고른 뒤에 AI 에게 건네는 말
//!   read   끝난 글의 "시안:" 줄 읽기   pick   고르기와 다시 만들기
//!   view   화면에 줄 모양과 시안 파일
mod pick;
mod read;
#[cfg(test)]
mod tests;
mod view;
mod want;
mod words;

pub use pick::heard;
pub use view::picks;
pub use words::guide;

use crate::pieces::Piece;
use crate::prelude::*;
use serde::{Deserialize, Serialize};

/// 내 차례에 붙는 줄의 제목
pub const PICK_TITLE: &str = "시안 고르기";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    /// 시안 글자(A, B …)
    key: String,
    name: String,
    desc: String,
    /// 작업 폴더 기준의 파일 자리
    path: String,
}

/// 다시 만들기 앞의 판.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Old {
    round: i64,
    items: Vec<Item>,
}

/// 일 하나가 낸 시안(kv "drafts:<일>"). 칸 이름은 Mac 판과 같다.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Rec {
    round: i64,
    items: Vec<Item>,
    /// open(고르기를 기다린다) picked(고른 안으로 마무리한다) again(다시 만든다)
    state: String,
    at: f64,
    /// 내 차례에 붙인 줄
    mine: Option<i64>,
    history: Vec<Old>,
    path: String,
    picked: Option<String>,
    picked_at: Option<f64>,
    note: Option<String>,
    /// 고른 안으로 마무리한 결과
    #[serde(rename = "final")]
    last: Option<String>,
    final_at: Option<f64>,
}

impl Rec {
    fn of(s: &Store, job: i64) -> Option<Rec> {
        Rec::from(s.get(&key(job)))
    }

    fn from(v: Value) -> Option<Rec> {
        serde_json::from_value(v).ok().filter(|r: &Rec| !r.items.is_empty())
    }

    fn save(&self, s: &Store, job: i64) {
        s.set(&key(job), json!(self));
    }

    fn item(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key)
    }

    /// 앞 판까지, 새 판부터.
    fn all(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().chain(self.history.iter().rev().flat_map(|h| &h.items))
    }

    /// 지금 고를 수 있나. 고르거나 다시 만들던 일이 끝내지 못하고 멈췄으면 다시 고를 수 있다.
    fn open(&self, job_status: &str) -> bool {
        let busy = ["planning", "queued", "running"].contains(&job_status);
        self.state == "open" || (!busy && self.final_at.is_none())
    }
}

fn key(job: i64) -> String {
    format!("drafts:{job}")
}

/// 나누는 AI 가 적은 수와 글을 보고 몇 개를 만들지 정해 둔다.
pub fn plan(s: &Store, job: i64, text: &str, planner: &Value) {
    s.set(&format!("drafts:want:{job}"), want::count(text, planner.as_i64()));
}

/// 안을 골라 그것으로 이어 하는 일인가.
pub fn is_picked(s: &Store, job: i64) -> bool {
    Rec::of(s, job).is_some_and(|r| r.state == "picked")
}

/// 사람이 고른 시안: (이름, 고른 때, 시안 수). rec 은 kv 에 적힌 그대로다.
pub fn chosen(rec: &Value) -> Option<(String, f64, usize)> {
    let rec = Rec::from(rec.clone())?;
    Some((rec.item(rec.picked.as_ref()?)?.name.clone(), rec.picked_at?, rec.items.len()))
}

/// 고르라고 여쭙는 한 줄.
pub fn ask_text(n: usize) -> String {
    format!("시안 {n}개 가운데 하나를 골라 주세요")
}

/// 고른 안으로 마무리하던 것이나 다시 만들던 것을 그만뒀다. 앞 시안 가운데 다시 고르게 한다.
pub fn undone(s: &Store, job: i64) {
    let Some(mut rec) = Rec::of(s, job).filter(|r| r.state != "open" && r.final_at.is_none()) else { return };
    rec.state = "open".into();
    (rec.picked, rec.picked_at) = (None, None);
    rec.mine = Some(ask(s, job, rec.items.len()));
    rec.save(s, job);
    s.changed();
}

/// 스레드의 시안 고르기 카드를 내 차례에서 뺐거나 되돌렸다. 짝인 확인할 것 줄도 함께 맞춘다.
pub fn closed(s: &Store, job: i64, off: bool) {
    let Some(rec) = Rec::of(s, job).filter(|r| r.state == "open") else { return };
    let hit = match (rec.mine, off) {
        (Some(m), true) => {
            s.x("UPDATE mine SET status='dropped', done_at=? WHERE id=? AND job_id=? AND title=? AND status='open'", (now(), m, job, PICK_TITLE))
        }
        (Some(m), false) => s.x("UPDATE mine SET status='open', done_at=NULL WHERE id=? AND job_id=? AND title=? AND status='dropped'", (m, job, PICK_TITLE)),
        (None, true) => s.x("UPDATE mine SET status='dropped', done_at=? WHERE job_id=? AND title=? AND status='open'", (now(), job, PICK_TITLE)),
        (None, false) => s.x("UPDATE mine SET status='open', done_at=NULL WHERE job_id=? AND title=? AND status='dropped'", (job, PICK_TITLE)),
    };
    if hit > 0 {
        s.changed();
    }
}

/// 더는 고를 수 없는 옛 시안 고르기 줄을 거둔다. 다른 확인할 것은 건드리지 않고, 기록은 남는다.
pub fn tidy(s: &Store) {
    let closed = crate::turn::close::Closed::read(s);
    let rows = s.q("SELECT id,job_id,created FROM mine WHERE status='open' AND job_id IS NOT NULL AND title=?", [PICK_TITLE]);
    let old: Vec<i64> = rows.iter().filter(|r| left_over(s, &closed, r)).map(|r| r.i("id")).collect();
    for id in &old {
        s.x("UPDATE mine SET status='dropped', done_at=? WHERE id=? AND status='open'", (now(), *id));
    }
    if !old.is_empty() {
        note!("남은 시안 고르기 줄 {}개를 거뒀어요", old.len());
        s.changed();
    }
}

/// 내 차례에서 뺐거나, 일이나 스레드가 사라진 줄인가. 최근 삭제된 항목에 있는 스레드는 되살릴 수 있으니 아니다.
fn left_over(s: &Store, closed: &crate::turn::close::Closed, line: &Row) -> bool {
    let id = line.i("job_id");
    let (Some(job), Some(rec)) = (s.one("SELECT finished FROM jobs WHERE id=?", [id]), Rec::of(s, id)) else { return true };
    let hidden = "SELECT t.id FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? AND t.state='hidden' AND t.deleted_at IS NULL";
    rec.state != "open"
        || rec.mine.is_some_and(|m| m != line.i("id"))
        || closed.has(&format!("job:{id}"), job.f("finished").max(line.f("created")).max(rec.at))
        || s.one(hidden, [id]).is_some()
}

/// 내 차례에 "시안 고르기" 한 줄을 붙인다.
fn ask(s: &Store, job: i64, n: usize) -> i64 {
    let note = format!("시안 {n}개를 나란히 보고 마음에 드는 하나를 눌러 주세요. 고르면 그 안으로 이어서 마무리해요.");
    s.add_mine(PICK_TITLE, s.job(job).unwrap_or_default().os("title"), Some(job), Some(&note))
}

pub const PIECE: Piece = Piece {
    name: "drafts",
    routes: |r| {
        r.post("/jobs/{n}/pick", pick::pick);
        r.get("/jobs/{n}/draft/{s}", view::file);
        r.get("/jobs/{n}/draft/{s}/thumb", view::thumb);
    },
    state: view::state,
    start: |app| tidy(&app.store),
    every: 600,
    tick: |app| tidy(&app.store),
    finishing: read::finishing,
    finished: read::finished,
    ..Piece::NONE
};

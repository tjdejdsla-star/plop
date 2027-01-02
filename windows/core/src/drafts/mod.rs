//! 시안 고르기(server/drafts.py): 취향으로 고를 만한 것을 만드는 일이면 서로 다른 시안을 여러 개 만들게 하고, 사람이 하나를 고르면 그 안으로 마무리한다.
//!   want   몇 개를 만들지             words  일을 시킬 때와 고른 뒤에 AI 에게 건네는 말
//!   read   끝난 글의 "시안:" 줄 읽기   pick   고르기와 다시 만들기
//!   revise 말로 고쳐 달라고 한 시안 내리기
//!   meant  스레드에서 기다리는 시안과 그 시안을 두고 한 말
//!   view   화면에 줄 모양과 시안 파일
//!   kept   지난 판의 사본
mod groups;
mod kept;
#[cfg(test)]
mod kept_tests;
mod meant;
mod pick;
mod read;
mod revise;
#[cfg(test)]
mod revise_tests;
#[cfg(test)]
mod tests;
mod view;
mod want;
mod words;

pub use kept::{drop_all, hold, pin};
pub use meant::{meant, of_thread, question};
pub use pick::heard;
pub use revise::{passed, told};
pub use view::{attach, choice_card, for_job, picks, snapshot};
pub use words::{guide, pressed};

use crate::pieces::Piece;
use crate::prelude::*;
use serde::{Deserialize, Serialize};

/// 내 차례에 붙는 줄의 제목
pub const PICK_TITLE: &str = "시안 고르기";
const PICKED_PER_TOPIC: &str = "주제마다 시안을 하나씩 골랐어요";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    /// 시안 글자(A, B …)
    key: String,
    name: String,
    desc: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    group: String,
    /// 작업 폴더 기준의 파일 자리
    path: String,
}

impl Item {
    /// 겹친 글자를 다른 글자로 바꾼다. 이름이 글자뿐이던 시안("A안")은 이름도 함께 바꾼다.
    fn rekey(&mut self, key: String) {
        if self.name == format!("{}안", self.key) {
            self.name = format!("{key}안");
        }
        self.key = key;
    }
}

/// 다시 만들기 앞의 판.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Old {
    round: i64,
    path: String,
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notes: Vec<String>,
    picked_at: Option<f64>,
    note: Option<String>,
    /// 카드의 단추가 아니라 말로 고쳐 달라고 했다
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    told: bool,
    /// 이미 넘어갔거나 새 일이 이어받은 시안이다. 하던 것을 그만둬도 다시 여쭙지 않는다
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    skipped: bool,
    /// 고른 안으로 마무리한 결과
    #[serde(rename = "final")]
    last: Option<String>,
    final_at: Option<f64>,
}

impl Rec {
    fn main_is_draft(&self) -> bool {
        self.items.iter().any(|i| i.path == self.path)
    }

    fn drafts_only(&self) -> bool {
        self.final_at.is_none() && self.main_is_draft()
    }

    fn matches(&self, path: &str) -> bool {
        (!path.is_empty() && self.path == path) || self.items.iter().any(|i| i.path == path)
    }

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
        self.state == "open" || (!busy(job_status) && self.final_at.is_none())
    }
}

/// 아직 끝나지 않은 일인가. 이어 하는 동안에는 시안을 고를 수 없다.
fn busy(job_status: &str) -> bool {
    ["planning", "queued", "running"].contains(&job_status)
}

fn key(job: i64) -> String {
    format!("drafts:{job}")
}

/// 시안만 낸 차례의 화면 사진은 직접 적은 것만 쓴다. 이후에 낸 최종본까지 가리지 않는다.
pub(crate) fn drafts_only(v: Value, path: &str) -> bool {
    Rec::from(v).is_some_and(|rec| rec.matches(path) && rec.drafts_only())
}

/// 나누는 AI 가 적은 수와 글을 보고 몇 개를 만들지 정해 둔다.
pub fn plan(s: &Store, job: i64, text: &str, planner: &Value) {
    s.set(&format!("drafts:want:{job}"), want::count(text, planner.as_i64()));
}

/// 안을 골라 그것으로 이어 하는 일인가.
pub fn is_picked(s: &Store, job: i64) -> bool {
    Rec::of(s, job).is_some_and(|r| r.state == "picked")
}

/// 앞 차례의 카드에 적힌 시안(글자)이나 비교 문서(report-판)의 파일이 아직 있는가. 다른 꼴로 적힌 것은 있는 것으로 친다.
pub fn opens(s: &Store, job: i64, at: &str) -> bool {
    // 시안을 내지 않은 일도 지난 사진과 파일을 차례별로 따로 보관한다.
    if at.starts_with("turn-") {
        return view::find(job, None, at).is_some();
    }
    let Some(rec) = Rec::of(s, job) else { return false };
    let path = match at.strip_prefix("report-").map(|n| n.parse::<i64>().unwrap_or(0)) {
        Some(n) if n == rec.round.max(1) => Some(&rec.path),
        Some(n) => rec.history.iter().find(|h| h.round == n).map(|h| &h.path),
        None if at.chars().count() == 1 => rec.all().find(|i| i.key == at).map(|i| &i.path),
        None => return true,
    };
    path.is_some_and(|p| crate::result::files::seen(p).is_some())
}

/// 프로젝트 대화와 스레드에 남길 선택 기록. 주제별 선택은 마지막 답을 받은 뒤 한 번만 남긴다.
pub struct Chosen {
    pub name: String,
    pub at: f64,
    pub what: String,
}

pub fn chosen(rec: &Value) -> Option<Chosen> {
    let rec = Rec::from(rec.clone())?;
    let key = rec.picked.as_ref()?;
    let (name, what) =
        if rec.choices.len() > 1 { (rec.selection(), PICKED_PER_TOPIC.to_string()) } else { (rec.item(key)?.name.clone(), ask_text(rec.items.len())) };
    Some(Chosen { name, at: rec.picked_at?, what })
}

/// 고르라고 여쭙는 한 줄.
pub fn ask_text(n: usize) -> String {
    match n {
        1 => "이 시안이 마음에 들면 골라 주세요".into(),
        _ => format!("시안 {n}개 가운데 하나를 골라 주세요"),
    }
}

/// 고른 안으로 마무리하던 것이나 다시 만들던 것을 그만뒀다. 앞 시안 가운데 다시 고르게 한다.
pub fn undone(s: &Store, job: i64) {
    let Some(mut rec) = Rec::of(s, job).filter(|r| r.state != "open" && r.final_at.is_none()) else { return };
    // 말로 고치던 차례였으면 그 앞에 고른 주제는 고른 채로 둔다
    if !rec.told {
        rec.choices.clear();
        rec.notes.clear();
    }
    (rec.state, rec.told, rec.note) = ("open".into(), false, None);
    (rec.picked, rec.picked_at) = (None, None);
    let skipped = std::mem::take(&mut rec.skipped);
    rec.mine = Some(ask(s, job, &rec));
    rec.save(s, job);
    if skipped {
        passed(s, job);
    }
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
fn ask(s: &Store, job: i64, rec: &Rec) -> i64 {
    let n = rec.items.len();
    let note = if rec.groups().len() > 1 {
        "주제마다 시안을 하나씩 골라 주세요. 모두 고르면 이어서 마무리해요.".to_string()
    } else if n == 1 {
        "시안을 보고 마음에 들면 눌러 주세요. 고르면 그 안으로 이어서 마무리해요.".to_string()
    } else {
        format!("시안 {n}개를 나란히 보고 마음에 드는 하나를 눌러 주세요. 고르면 그 안으로 이어서 마무리해요.")
    };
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

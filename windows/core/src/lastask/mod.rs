//! Super 로 맡긴 일은 하는 동안 묻지 않는다. 허락이 필요한 것은 하지 않고 적어 두었다가, 다 한 뒤에 한 번만 여쭌다.
//!
//!   defer    하는 동안: 물었을 동작을 하지 않고 적어 두고(AI 에게는 바로 답한다), 허락받은 동작은 한 번 지나가게 한다
//!   settle   다 한 뒤: 원본에 합치기, 올리기, 적어 둔 동작, 남겨 둔 단계를 카드 한 장에 모은다
//!   answer   그 카드의 답: 적용하기, 고칠 곳 말하기, 합치기만 하기, 버리기
//!   apply    허락한 대로 원본에 합치고 나머지를 같은 대화에 이어서 시킨다
//!   back     그만두거나 다른 말을 했을 때 거두고 도로 적기
//!   print    같은 동작인지 견줄 지문     read·words·asked   적어 둔 동작을 쉬운 말로     split   명령을 낱말로
//!
//! 무엇을 위험하다고 볼지는 여기서 바꾸지 않는다(permissions). 허락은 도구, 입력, 폴더, 그 명령이 여는 파일의 내용이 모두 같을 때 한 번만 통한다.
mod answer;
mod apply;
mod asked;
mod back;
mod defer;
mod install;
mod print;
mod read;
mod settle;
mod split;
#[cfg(test)]
mod tests;
mod words;

use crate::agents::left;
use crate::permissions::levels::{self, Level};
use crate::prelude::*;
use crate::result::lines;
use crate::site::rec::owner;
use crate::store::Finish;
use crate::{schedule, threads};
use parking_lot::{ReentrantMutex, ReentrantMutexGuard};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use read::dot;

pub use answer::{answer_card, refusal};
pub use back::{forget, heard, unsay, withdrawn};
pub(crate) use defer::{apple_waits, has_command, install_command, install_sent, installation_listed};
pub use defer::{blind, defer, ship, take, Deed, SHIP_NOTE};
pub(crate) use install::mismatch as install_mismatch;
pub(crate) use read::{letter, letter_headers};
pub(crate) use settle::{already_in, merge_only, waiting_for_pick};
pub use settle::{need_of, save_point, settle};
pub use words::does;

pub const KIND: &str = "마지막 확인";
/// 허용 기록에 남는 말
pub const NOTE: &str = "마지막에 확인할 것";
/// 마지막 카드에서 허락한 것을 시키는 말의 첫머리. 사람이 이어 한 말과 가른다
const MARK: &str = "[마지막 확인]";

/// 일(나눈 일이면 큰 일)마다 적어 둔 것.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Rec {
    /// 마지막으로 준 번호
    seq: i64,
    items: Vec<Item>,
    holds: Vec<Hold>,
    ship: Option<Ship>,
    chose: Vec<Chose>,
    /// 사람이 직접 해야 하는 것
    #[serde(rename = "self")]
    own: Vec<String>,
    sites: Vec<Seat>,
    /// 결과에 적어 청한 예약
    books: Vec<Book>,
    /// 이미 답을 들은 예약. 이어 한 차례의 결과에 같은 줄이 또 적혀도 다시 여쭙지 않는다
    booked: Vec<Book>,
    /// 떠 있는 카드
    card: i64,
    /// 고칠 곳을 말해서 거둔 동작의 이름
    withdrawn: Vec<String>,
    /// 거둔 것 그대로. 하던 말을 그만두면 도로 적는다
    back: Option<Box<Rec>>,
    /// 올리는 명령을 적어 달라고 했나
    told: bool,
    sent: Sent,
    /// 속을 다 읽지 못해 나눠서 다시 내라고 한 동작의 지문
    dim: Vec<String>,
    /// 그만둔 고침 앞의 가지 끝
    was: BTreeMap<String, String>,
}

/// 하지 않고 적어 둔 동작 하나.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    id: String,
    fp: String,
    tool: String,
    input: Value,
    cwd: String,
    job: i64,
    /// 명령을 미룬 시점의 전송 대상. 설정 파일이 나중에 바뀌어도 원래 확인할 내용이 사라지지 않는다.
    apple: Option<crate::ship::review::Destination>,
    /// 이 컴퓨터 밖으로 나가나
    out: bool,
    /// 도구 입력을 그대로 보여 줄 수 없을 때, AI 에게 어떻게 다시 하라고 할지
    redo: String,
    /// 잃는 것이 있나
    grave: bool,
    title: String,
    /// plop 이 지은 물음 한 문장. AI 가 쓴 글은 여기 넣지 않는다
    ask: String,
    line: String,
    /// AI 가 적은 까닭
    why: String,
    detail: String,
    at: f64,
}

/// 되돌릴 수 없어 남겨 둔 단계.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Hold {
    id: String,
    q: String,
    pick: String,
    does: String,
}

/// 청한 예약 하나.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    id: String,
    when: String,
    text: String,
}

impl Book {
    fn same(&self, b: &Book) -> bool {
        (&self.when, &self.text) == (&b.when, &b.text)
    }
}

/// 추천대로 정한 것.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Chose {
    q: String,
    pick: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ship {
    pub what: String,
    pub how: String,
}

/// 원본에 넣기를 기다리는 자리. 보여 준 뒤에 바뀌었는지 보려고 가지 끝을 함께 적는다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Seat {
    job: i64,
    name: String,
    origin: PathBuf,
    dir: PathBuf,
    branch: String,
    base: String,
    tip: String,
    files: Vec<String>,
    /// 바뀐 파일 수
    n: usize,
    /// 넣기 앞에 알아야 할 흠
    bad: String,
    needs: Vec<String>,
}

/// 이번 차례에 허락받아 시킨 것: 동작의 지문과 올린 곳.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Sent {
    fp: Vec<String>,
    /// 같은 설치를 다시 묻지 않기 위한 값. 실행 허락은 원래 명령의 지문에만 준다.
    installs: Vec<String>,
    to: Vec<String>,
}

/// 허락 하나. 하루가 지나거나 나갈 커밋이 달라지면 통하지 않는다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Leave {
    until: f64,
    heads: Value,
    /// 직접 복사하는 설치는 명령에 git이 없어도 허락 뒤 원본이 바뀔 수 있다.
    install: Option<String>,
    x: Item,
}

/// 카드에서 고른 것. 곧 치워질 자리에서 먼저 할 동작이 있으면 그것이 끝날 때까지 여기 둔다.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Go {
    aid: i64,
    yes: String,
    sites: Vec<Seat>,
    ship: Option<Ship>,
    items: Vec<Item>,
    holds: Vec<Hold>,
    skipped: Vec<String>,
}

fn key(root: i64) -> String {
    format!("lastask:{root}")
}

/// 허락한 동작들: {지문: Leave}
fn ok_key(root: i64) -> String {
    format!("lastask_ok:{root}")
}

fn go_key(root: i64) -> String {
    format!("lastask_go:{root}")
}

/// 카드와 적어 둔 것을 함께 고치는 동안. 저장소의 자물쇠를 쥔 채 부르지 않는다.
fn alone() -> ReentrantMutexGuard<'static, ()> {
    static ONE: ReentrantMutex<()> = ReentrantMutex::new(());
    ONE.lock()
}

impl Rec {
    fn load(s: &Store, root: i64) -> Rec {
        let mut v = s.get(&key(root));
        if let Some(back) = v.get_mut("back").and_then(Value::as_object_mut) {
            back.retain(|_, v| !v.is_null());
        }
        serde_json::from_value(v).unwrap_or_default()
    }

    fn save(&self, s: &Store, root: i64) {
        let mut v = json!(self);
        let full = v.as_object_mut().is_some_and(|m| {
            m.retain(|_, v| truthy(v));
            m["sent"]["fp"].as_array().is_none_or(Vec::is_empty).then(|| m.shift_remove("sent"));
            !m.is_empty()
        });
        if full {
            s.set(&key(root), v);
        } else {
            s.del(&key(root));
        }
    }

    fn next(&mut self, kind: char) -> String {
        self.seq += 1;
        format!("{kind}{}", self.seq)
    }
}

fn leaves(s: &Store, root: i64) -> BTreeMap<String, Leave> {
    serde_json::from_value(s.get(&ok_key(root))).unwrap_or_default()
}

fn going(s: &Store, root: i64) -> Option<Go> {
    serde_json::from_value(s.get(&go_key(root))).ok()
}

fn clear(s: &Store, root: i64) {
    [key(root), ok_key(root), go_key(root)].iter().for_each(|k| s.del(k));
}

/// 마지막 카드에서 허락한 것을 하거나 그 카드를 채우는 차례인가. 사람이 새로 시킨 말이 아니다.
pub fn granted(said: &str) -> bool {
    said.trim_start().starts_with(MARK)
}

/// 이 일을 마지막에 한 번만 묻나. 바로 답하는 가벼운 부탁은 대화라서 그대로 묻는다.
pub fn on(s: &Store, j: &Row) -> bool {
    fits(levels::effective(&conf::get(), s, &levels::facts(s, Some(j))).0, j)
}

pub fn fits(level: Level, j: &Row) -> bool {
    level == Level::Super && j.s("kind") != "quick"
}

/// 적어 둔 것이 있는 일인가.
fn has(s: &Store, root: i64) -> bool {
    [key(root), ok_key(root), go_key(root)].iter().any(|k| truthy(&s.get(k)))
}

/// 고르는 물음을 추천대로 정하고 적어 둔다. hold 면 되돌릴 수 없는 단계라 남겨 둔다. 남길 말을 준다.
pub fn choose(s: &Store, j: &Row, q: &str, pick: &str, does: &str, hold: bool) -> String {
    let (root, _one) = (owner(j), alone());
    let mut rec = Rec::load(s, root);
    let (q, pick) = (q.to_string(), pick.to_string());
    let said = if hold {
        rec.holds.retain(|h| h.q != q);
        let id = rec.next('h');
        let said = format!("마지막에 확인할게요: {q}");
        rec.holds.push(Hold { id, q, pick, does: does.into() });
        said
    } else {
        const MOST: usize = 10;
        rec.chose.retain(|c| c.q != q);
        let said = format!("추천대로 골랐어요: {q} → {pick}");
        rec.chose.push(Chose { q, pick });
        rec.chose.drain(..rec.chose.len().saturating_sub(MOST));
        said
    };
    rec.save(s, root);
    said
}

/// 결과에 적어 청한 예약을 마지막 카드에 함께 올린다.
pub fn book(s: &Store, j: &Row, when: &str, text: &str) {
    let (root, _one) = (owner(j), alone());
    let mut rec = Rec::load(s, root);
    let new = Book { id: String::new(), when: when.into(), text: text.into() };
    if rec.books.iter().chain(&rec.booked).any(|b| b.same(&new)) || schedule::has(s, text, threads::of(s, "job", root)) {
        return;
    }
    rec.books.retain(|b| b.text != new.text);
    let id = rec.next('b');
    rec.books.push(Book { id, ..new });
    rec.save(s, root);
}

const BY_HAND: &str = "직접 마무리하기";

/// plop 이 하지 않는 것(결제 누르기, 은행 로그인): 끝에 '직접 할 것' 한 줄로 알린다.
pub fn by_hand(s: &Store, j: &Row, what: &str) {
    const MOST: usize = 6;
    let (root, what) = (owner(j), head(&one_line(what), 160));
    {
        let _one = alone();
        let mut rec = Rec::load(s, root);
        if rec.own.contains(&what) {
            return;
        }
        rec.own.push(what.clone());
        rec.own.drain(..rec.own.len().saturating_sub(MOST));
        rec.save(s, root);
    }
    s.note_quiet(j.i("id"), &format!("직접 해 주셔야 해요: {what}"));
}

/// 결과 글에서 사용자의 몫을 적는 줄의 이름
const MINE: &str = r"내가\s*할\s*일";

/// 결과 글 끝에 대신 정한 것과 직접 해 주실 것을 붙인다.
fn finishing(app: &A, j: &Row, fin: &mut Finish) {
    let Some(text) = fin.text.as_mut().filter(|t| !t.trim().is_empty()) else { return };
    let once = j.s("kind") != "review" && on(&app.store, j);
    if let Some(site) = lines::last(text, "로그인").and_then(|l| site(&l)).filter(|_| once && j.b("parent")) {
        by_hand(&app.store, j, &(site + words::LOGIN)); // 나눈 일의 결과는 바로 보이지 않는다. 큰 일의 몫으로 모은다
    }
    let rec = Rec::load(&app.store, owner(j));
    let chose: Vec<String> = rec.chose.iter().map(|c| format!("- {} '{}'", c.q, c.pick)).collect();
    let own: Vec<String> = rec.own.iter().map(|w| format!("- {w}")).collect();
    for (head, rows) in [("이렇게 정했어요", chose), ("직접 해 주셔야 하는 일", own)] {
        if !rows.is_empty() && !text.contains(head) {
            *text = format!("{}\n\n{head}\n{}", text.trim_end(), rows.join("\n"));
        }
    }
    // 여쭐 것이 없으면 마지막 카드도 없다. AI 가 빠뜨려도 내 몫으로 남은 것은 결과에서 바로 보여야 한다
    if !rec.own.is_empty() && lines::all(text, MINE).is_empty() {
        *text = format!("{text}\n\n내가 할 일: {BY_HAND} | {} | 오늘", rec.own.join(" · "));
    }
    if once {
        sign_in(text);
    }
}

/// '로그인:' 줄이 말하는 곳. 웹 주소면 사이트만, 아니면 적힌 이름 그대로.
fn site(line: &str) -> Option<String> {
    let [url, _] = lines::columns::<2>(line);
    let name = if left::web(&url) { left::host(&url) } else { url.trim() };
    Some(head(name, 60)).filter(|n| !n.is_empty() && !n.contains("://"))
}

/// 로그인이 필요하다고 적었으면 '내가 할 일' 한 줄로도 보인다. 카드가 없을 때도 결과에서 바로 알아야 한다.
fn sign_in(text: &mut String) {
    let Some(line) = lines::last(text, "로그인") else { return };
    let [_, what] = lines::columns::<2>(&line);
    let Some(site) = site(&line).filter(|site| !lines::all(text, MINE).iter().any(|m| m.contains(site))) else { return };
    let what = if what.is_empty() { String::new() } else { format!("{} ", dot(&head(&what.replace('|', " "), 60))) };
    let row = format!("내가 할 일: {site}{} | {what}로그인한 뒤 이 대화에 이어서 해 달라고 말해 주세요. | 오늘", words::LOGIN);
    // 앞의 몇 줄만 보이므로 이미 적힌 것보다 앞에 둔다. 이것이 있어야 일이 이어진다
    let first = text.lines().position(|l| !lines::all(l, MINE).is_empty());
    match first {
        Some(n) => *text = text.lines().enumerate().flat_map(|(k, l)| (k == n).then_some(row.as_str()).into_iter().chain([l])).collect::<Vec<_>>().join("\n"),
        None => *text = format!("{}\n\n{row}", text.trim_end()),
    }
}

/// 카드를 내기 전에 꺼졌던 일.
fn start(app: &A) {
    let s = &app.store;
    let kept = s.q("SELECT k FROM kv WHERE k GLOB 'lastask:*' OR k GLOB 'lastask_go:*' OR (k GLOB 'landed:*' AND v LIKE '%\"code\":\"last\"%')", []);
    let mut roots: Vec<i64> = kept.iter().filter_map(|r| r.s("k").rsplit(':').next()?.parse().ok()).collect();
    roots.sort_unstable();
    roots.dedup();
    roots.into_iter().for_each(|root| settle(app, root));
}

pub const PIECE: Piece = Piece { name: "lastask", start, finishing, ..Piece::NONE };

//! 한 줄을 받는 곳(server/worker.py 의 받기·대화·계획). 물음이면 바로 답하고, 일이면 나눠 줄에 세운다.
//!
//!   capture     화면이 보낸 몸을 읽는다(POST /capture)
//!   sort        대화 AI 에게 갈지, 바로 일이 될지 가른다
//!   plain       AI 없이 바로 답하는 말(지금 뭐 해, 할 일 적기)
//!   about       스레드와 끝난 일 안에서 이어 말하기
//!   reply       대화 AI 에게 묻고 늘어나는 글을 화면에 보낸다(session: 이어 하기, status: 지금 현황)
//!   held        답할 AI 가 없을 때 온 말을 두었다가 풀리면 차례로 묻는다
//!   heard       인터넷에 내보내도 되는 낱말(사람이 말했거나 방금 찾은 것)
//!   draw        그려 달라는 그림을 그 자리에서 한 장 그린다
//!   drop        설명 없이 던진 주소와 파일에 붙이는 안내
//!   offer       답만 한 말에 맡아서 해 둘 일이 남았으면 '일로 맡기기'를 권한다
//!   split       답 끝의 표시 줄을 떼어 일·확인할 것·예약으로 넘긴다(marks, hand)
//!   named       사람이 말로 정한 AI 를 찾는다
//!   tasks       일을 올린다(race: 같은 일을 여러 AI 에게)
//!   plan        받은 글을 AI 가 일 단위로 나누면 줄에 세운다(amend: 앞 일을 바꾸는 말과 줄 순서)
//!   route_line  말이 어디로 갔는지 알리고, 사람이 옮긴 것을 기억한다
mod about;
mod amend;
mod answered;
pub mod attach;
mod capture;
pub mod council;
mod doing;
mod draw;
mod drop;
pub mod greet;
pub mod hand;
mod heard;
pub mod held;
mod lane;
mod many;
mod marks;
mod moves;
mod named;
mod offer;
pub mod once;
mod pick;
mod plain;
mod plan;
mod plan_ask;
mod preset;
pub mod race;
mod reply;
mod route_line;
mod session;
mod sheet;
mod shown;
mod sort;
mod split;
mod spots;
pub mod status;
mod tasks;
#[cfg(test)]
mod tests;
mod watch;
use crate::engines::Stop;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};

pub use attach::{bring_in, save as save_files, MARK as ATT_MARK};
pub use capture::{send, send_remote_line};
pub use doing::thing;
pub use marks::{cut, is_ack};
pub use reply::aid;

/// 받은 한 줄.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub text: String,
    /// 어디서 왔나: web, phone, windows, schedule …
    pub src: String,
    /// auto(알아서), ask(대화), task(일)
    pub mode: String,
    /// 정해 준 AI
    pub want: Option<String>,
    /// 함께 온 첨부를 저장하고 만든 [첨부] 글
    pub att: String,
    /// 결과 위에 찍은 곳(spots.rs). 말풍선에 남는다
    pub marks: Value,
    /// 다른 일이 보낸 말이면 그 일과 까닭: {"job": 12, "why": "…"}. 말풍선에 남고, 받는 AI 가 읽는 글에는 섞지 않는다
    pub handed: Value,
    /// 보고 있던 자리와 보낼 때 고른 것: {"thread": 3, "job": 12, "room": "여행", "project": "여행", "perm": "read", "folder": {…}, "refs": "@ 로 가리킨 것"}
    pub here: Value,
}

impl Line {
    /// 내 말풍선에 딸려 남길 것.
    fn extra(&self) -> Value {
        let mut out = json!({});
        for (k, v) in [("marks", &self.marks), ("handed", &self.handed)] {
            if !v.is_null() {
                out[k] = v.clone();
            }
        }
        out
    }
}

/// 받아서 처리를 시작하고 바로 답한다(POST /capture 의 답과 같은 모양).
pub fn take(app: &A, line: Line) -> Result<Value, Bad> {
    sort::take(app, line)
}

/// 다른 일이 맡긴 한 건은 이미 나눠진 일이다. 사용자 답변, 기존 결과 덧쓰기,
/// 예약과 계획 AI를 거치지 않는다. 계보를 붙인 다음 줄에 세운다.
pub(crate) fn delegated(app: &A, line: &Line) -> Result<(i64, i64), Bad> {
    let (bare, _) = crate::rules::strip_tag(&line.text);
    let want = named::named(bare);
    let from = tasks::From { text: line.text.clone(), src: &line.src, want: want.as_deref(), here: &line.here, handed: false };
    let new = tasks::add(app, &from, &[bare.to_owned()]);
    let id = new.parts.first().and_then(|part| part["id"].as_i64()).unwrap_or(0);
    if id <= 0 || new.entry <= 0 {
        return bad(500, "하위 일을 저장하지 못했어요.");
    }
    let mut out = json!({"parts": new.parts});
    route_line::label(app, line, &mut out, false, "rule", false);
    Ok((new.entry, id))
}

pub(crate) fn start_delegated(app: &A, entry: i64, here: &Value) {
    plan::line_up(app, entry, here);
}

/// 질문 카드에 적은 글을 그 스레드에서 한 말로 읽는다.
pub fn answer(app: &A, thread: i64, ask: i64, text: &str) -> Result<Value, Bad> {
    take(app, Line { text: text.into(), src: "hub".into(), mode: "auto".into(), here: json!({"thread": thread, "answers": ask}), ..Line::default() })
}

/// plop 이 먼저 말한다(예약이 끝났거나 알릴 것이 있을 때).
pub fn say(app: &A, text: &str, extra: Value) -> i64 {
    let extra = if extra.is_null() { json!({}) } else { extra };
    app.store.add_talk("hub", text, true, extra)
}

/// 일 하나의 스레드에 알린다 → 적은 줄의 번호.
pub fn tell(app: &A, job: i64, text: &str, extra: Value) -> i64 {
    let mut extra = if extra.is_null() { json!({}) } else { extra };
    extra["job"] = json!(job);
    let line = say(app, text, extra);
    if let Some(t) = crate::threads::of(&app.store, "job", job) {
        crate::threads::attach(&app.store, "talk", line, t);
    }
    app.store.changed();
    line
}

/// 사람이 단추로 고른 일 하나를 맡긴다 → 만든 일의 번호. 여러 줄이어도 쪼개지 않고, 시작해도 되는지 다시 묻지 않는다.
pub fn hand_in(app: &A, text: &str, src: &str, here: Value) -> Vec<i64> {
    hand_over(app, text, src, here, true)
}

/// 다른 조각에서 말로 시킨 일 하나를 맡긴다. 대화로 시킨 일과 똑같이 다룬다.
pub fn hand_on(app: &A, text: &str, src: &str, here: Value) -> Vec<i64> {
    hand_over(app, text, src, here, false)
}

fn hand_over(app: &A, text: &str, src: &str, here: Value, chosen: bool) -> Vec<i64> {
    let from = tasks::From { text: text.into(), src, want: None, here: &here, handed: false };
    let new = tasks::add(app, &from, &[text.to_string()]);
    let ids: Vec<i64> = new.parts.iter().map(|p| int(&p["id"])).collect();
    if chosen {
        ids.iter().for_each(|id| crate::work::before::chosen(&app.store, *id));
    }
    plan::queue(app, new.entry, here);
    ids
}

/// 답 하나에서 생긴 일들.
pub struct Handed {
    pub jobs: Vec<i64>,
    /// 대답 없이 통째로 일로 넘겼다
    pub whole: bool,
}

pub fn handed(s: &Store, reply: i64) -> Handed {
    let ex = s.talk_extra(reply);
    let id = |j: &Value| j.as_i64().or(j["id"].as_i64());
    let jobs = ["moved", "then"].iter().flat_map(|k| ex[*k]["jobs"].as_array().into_iter().flatten().filter_map(id)).collect();
    Handed { jobs, whole: ex["moved"].is_object() }
}

/// 지금 맡을 AI 가 하나도 없나.
pub fn nobody(app: &A) -> bool {
    reply::nobody(app)
}

/// 대화 한 차례: 내 말 하나와 답할 자리 하나.
#[derive(Clone, Debug, Default)]
struct Turn {
    me: i64,
    reply: i64,
    /// 받은 글(프로젝트 표시와 첨부까지)
    text: String,
    src: String,
    /// '물어보기'로 정해 보냈다: 일로 넘기지 않고 답한다
    forced: bool,
    /// 찾아 달라는 말에 찾지 않고 답해서 같은 AI 에게 다시 묻는다
    look: bool,
    /// 앞 대화까지 읽고 풀어 쓴 뜻. 그 연결을 열어 다시 묻는다
    means: Option<String>,
    /// 이 말을 읽는 동안 답을 기다리는 필수 질문(asks)
    asked: Vec<i64>,
    /// 판단을 적지 않고 답해서 같은 AI 에게 다시 묻는다
    judged: bool,
    want: Option<String>,
    here: Value,
}

/// 켜져 있는 동안 들고 있는 것.
#[derive(Default)]
struct Talks {
    talk: lane::Lane,
    plan: lane::Lane,
    /// 답하는 중인 자리와 멈추는 손잡이
    runs: Mutex<HashMap<i64, Stop>>,
    /// 다른 차례가 쓰고 있는 이어 하기 번호
    busy: Mutex<HashSet<String>>,
    route: route_line::Marks,
}

fn routes(r: &mut Router) {
    r.post("/capture", capture::capture);
    r.post("/capture/receipt", capture::receipt);
    r.get("/att/{s}/{s}", attach::show);
    r.post("/reroute", route_line::reroute);
    r.get("/talk", |app, rq| {
        let (talk, more) = app.store.talk_before(rq.q("before").and_then(|n| n.parse().ok()).unwrap_or(0), 60);
        Ok(json!({"talk": talk, "more": more}).into())
    });
    r.post("/talk/new", about::fresh);
    r.post("/talk/{n}/pick", many::pick);
    r.post("/talk/{n}/stop", moves::stop);
    r.post("/talk/{n}/move", moves::shift);
    r.post("/capture/undo", moves::undo);
    preset::routes(r);
}

fn state(app: &A, out: &mut Map<String, Value>) {
    route_line::state(app, out);
    about::state(app, out);
}

fn start(app: &A) {
    once::start(&app.store);
    shown::carry_over(&app.store);
    plan::recover(app);
}

/// 끌 때 답하던 AI 를 남겨 두지 않는다.
fn stop(app: &A) {
    app.of::<Talks>().runs.lock().values().for_each(Stop::now);
}

fn finished(app: &A, _: &Row, _: &crate::store::Finish) {
    route_line::settle(&app.store);
}

pub const PIECE: Piece = Piece {
    name: "talkroute",
    also: &[("talkabout", 1), ("talkreply", 1), ("presets", 1), ("askmany", 1)],
    routes,
    state,
    start,
    every: 5,
    tick: |app| route_line::settle(&app.store),
    finished,
    stop,
    ..Piece::NONE
};

/// 대화를 맡을 AI 를 늘 켜 둔다. 켤 자리를 살피느라 AI 의 프로그램에 묻기도 해서 때마다 할 일을 막지 않게 제 스레드에서 한다.
pub const READY: Piece = Piece { name: "talkready", start: ready, every: 60, tick: ready, ..Piece::NONE };

fn ready(app: &A) {
    let app = app.clone();
    App::thread("대화 켜 두기", move || reply::ready(&app));
}

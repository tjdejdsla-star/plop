//! 예약 한 줄과 그 표(server/schedule.py 의 sched, workmore.py 의 덧칸).
use super::when::{self, say, When};
use crate::prelude::*;
use serde::{Deserialize, Serialize};

/// 켜 둘 수 있는 예약 수
const MAX_ON: i64 = 50;
pub const MAX_TEXT: usize = 2000;
const NEW_IS_OFF: &str = "새로 받은 예약이라 꺼 둔 채로 시작해요. 예약 목록에서 켜 주세요.";
/// 다른 곳에서 옮겨 온 예약에 적는 말
pub const BROUGHT_IS_OFF: &str = "가져온 예약이라 꺼 둔 채로 시작해요. 예약 목록에서 켜 주세요.";
/// 끝난·지운 예약을 표에 남겨 두는 날 수. 일정은 지난 뒤에도 달력에 남아야 해서 더 오래 둔다
const KEEP: f64 = 14.0 * 86400.0;
const KEEP_EVENT: f64 = 400.0 * 86400.0;

const TABLE: &str = "
CREATE TABLE IF NOT EXISTS sched(
  id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, att TEXT, want TEXT, kind TEXT DEFAULT 'run',
  rule TEXT, say TEXT, next REAL, status TEXT DEFAULT 'on', src TEXT, created REAL,
  last REAL, last_note TEXT, last_ref TEXT, runs INTEGER DEFAULT 0, updated REAL,
  thread INTEGER, until REAL, checks TEXT, quiet INTEGER, project TEXT);
CREATE INDEX IF NOT EXISTS sched_next ON sched(status, next);";

pub fn table(s: &Store) {
    s.script(TABLE);
    s.add_column("sched", "capped", "INTEGER");
    s.add_column("sched", "before_cancel", "TEXT");
}

/// 때가 되면 할 일의 종류
pub const RUN: &str = "run";
pub const REMIND: &str = "remind";
pub const DAILY: &str = "daily";

/// 돌리기 전에 살필 것. 바뀐 것이 없으면 그 차례는 건너뛴다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Checks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mail: bool,
}

impl Checks {
    pub fn any(&self) -> bool {
        *self != Checks::default()
    }
}

/// 이어 갈 스레드.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    Fixed(i64),
    /// 첫 차례가 든 스레드. 아직 한 번도 안 했으면 None
    First(Option<i64>),
}

/// 덧칸: 몇 번만, 언제까지, 어느 스레드에.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    pub max_runs: Option<i64>,
    pub until: Option<f64>,
    pub follow: Option<Follow>,
}

fn more_key(id: i64) -> String {
    format!("sched_more:{id}")
}

impl More {
    fn read(s: &Store, id: i64) -> More {
        let v = s.get(&more_key(id));
        let follow = match &v["thread"] {
            Value::Bool(true) => Some(Follow::First(v["thread_id"].as_i64())),
            t => t.as_i64().map(Follow::Fixed),
        };
        More { max_runs: v["max_runs"].as_i64().filter(|n| *n > 0), until: v["until"].as_f64(), follow }
    }

    fn save(&self, s: &Store, id: i64) {
        let mut v = Map::new();
        if let Some(n) = self.max_runs {
            v.insert("max_runs".into(), json!(n));
        }
        if let Some(t) = self.until {
            v.insert("until".into(), json!(t));
        }
        match self.follow {
            Some(Follow::Fixed(t)) => drop(v.insert("thread".into(), json!(t))),
            Some(Follow::First(t)) => {
                v.insert("thread".into(), json!(true));
                if let Some(t) = t {
                    v.insert("thread_id".into(), json!(t));
                }
            }
            None => {}
        }
        if v.is_empty() {
            s.del(&more_key(id));
        } else {
            s.set(&more_key(id), Value::Object(v));
        }
    }

    /// 이어 갈 스레드의 번호. 첫 차례를 기다리는 것이면 None.
    pub fn thread(&self) -> Option<i64> {
        match self.follow? {
            Follow::Fixed(t) => Some(t),
            Follow::First(t) => t,
        }
    }
}

/// 새로 적을 예약.
#[derive(Clone, Debug, PartialEq)]
pub struct New {
    pub text: String,
    pub when: When,
    pub kind: &'static str,
    pub more: More,
    pub quiet: bool,
    pub checks: Checks,
    pub project: Option<String>,
}

impl New {
    pub fn of(text: &str, when: When, kind: &'static str) -> New {
        New { text: text.into(), when, kind, more: More::default(), quiet: false, checks: Checks::default(), project: None }
    }
}

/// 어디서 온 예약인지와 시킬 때 함께 건넬 것.
#[derive(Clone, Copy, Debug, Default)]
pub struct From<'a> {
    pub src: &'a str,
    pub want: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub att: &'a str,
    /// 말한 스레드. 거기서 맡긴 일은 그 스레드에 이어 붙는다
    pub thread: Option<i64>,
    /// 상한이 붙은 말(일 AI, 확장)로 만든 예약인가. 때가 되어 도는 일도 평소 단계를 넘지 못한다
    pub capped: bool,
}

/// 예약 하나.
#[derive(Clone, Debug)]
pub struct Booked {
    pub id: i64,
    pub text: String,
    pub att: String,
    pub want: Option<String>,
    pub effort: Option<String>,
    pub kind: String,
    pub rule: when::Rule,
    said: String,
    /// 다음 차례
    pub next: Option<f64>,
    /// on · paused · done · cancelled · missed
    pub status: String,
    pub created: f64,
    /// 마지막으로 한 때와 그때 적은 말
    pub last: Option<f64>,
    pub note: String,
    /// 마지막 차례에 생긴 것: {"jobs": [번호], "talk": 번호, "ask": 번호}
    pub made: Value,
    pub runs: i64,
    pub quiet: bool,
    pub checks: Checks,
    pub project: Option<String>,
    pub capped: bool,
    pub more: More,
}

impl Booked {
    fn read(s: &Store, r: &Row) -> Booked {
        let id = r.i("id");
        let text = |k: &str| r.os(k).filter(|v| !v.is_empty()).map(String::from);
        // 고른 AI 와 노력은 Mac 의 plop 과 같이 한 칸에 적는다: "claude:opus@high", 노력만 골랐으면 "@high"
        let part = |n: usize| r.s("want").split('@').nth(n).filter(|v| !v.is_empty()).map(String::from);
        Booked {
            id,
            text: r.s("text").into(),
            att: r.s("att").into(),
            want: part(0),
            effort: part(1),
            kind: text("kind").unwrap_or(RUN.into()),
            rule: when::Rule::read(r.s("rule")),
            said: r.s("say").into(),
            next: r.of("next"),
            status: r.s("status").into(),
            created: r.f("created"),
            last: r.of("last").filter(|t| *t > 0.0),
            note: r.s("last_note").into(),
            made: r.json("last_ref"),
            runs: r.i("runs"),
            quiet: r.b("quiet"),
            checks: serde_json::from_value(r.json("checks")).unwrap_or_default(),
            project: text("project"),
            capped: r.b("capped"),
            more: More::read(s, id),
        }
    }

    pub fn live(&self) -> bool {
        matches!(self.status.as_str(), "on" | "paused")
    }

    /// 사람이 몸으로 가는 약속이면 그 이름과 날.
    pub fn event(&self) -> Option<&when::Event> {
        self.rule.event.as_ref()
    }

    /// 화면과 말에서 부르는 이름.
    pub fn title(&self) -> String {
        match self.event() {
            Some(e) => e.title.clone(),
            None if self.kind == DAILY => "하루 정리".into(),
            None => crate::rules::tidy(&self.text),
        }
    }

    /// 언제 하는지. "내일 오전 9시"는 날이 바뀌면 틀린 말이 되니 한 번짜리는 지금에서 본 말로 다시 적는다.
    pub fn say(&self, now: f64) -> String {
        match self.next {
            Some(next) if self.event().is_none() => say::when(&self.rule, next, now),
            _ if self.rule.repeats() => say::rule(&self.rule),
            _ => self.said.clone(),
        }
    }

    pub fn jobs(&self) -> Vec<i64> {
        jobs(&self.made)
    }
}

/// 한 차례에 생긴 것 가운데 일의 번호들.
pub fn jobs(made: &Value) -> Vec<i64> {
    made["jobs"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect()
}

pub fn one(s: &Store, id: i64) -> Option<Booked> {
    s.one("SELECT * FROM sched WHERE id=?", [id]).map(|r| Booked::read(s, &r))
}

/// 켜 두었거나 멈춰 둔 예약. 곧 할 것부터.
pub fn live(s: &Store) -> Vec<Booked> {
    of(s, "status IN ('on','paused')")
}

pub fn missed(s: &Store) -> Vec<Booked> {
    of(s, "status='missed'")
}

fn of(s: &Store, which: &str) -> Vec<Booked> {
    s.q(&format!("SELECT * FROM sched WHERE {which} ORDER BY (next IS NULL), next, id"), []).iter().map(|r| Booked::read(s, r)).collect()
}

/// 때가 된 것.
pub fn due(s: &Store, now: f64) -> Vec<Booked> {
    s.q("SELECT * FROM sched WHERE status='on' AND next IS NOT NULL AND next<=? ORDER BY next, id", [now]).iter().map(|r| Booked::read(s, r)).collect()
}

/// 사람이 아닌 곳(신호, 다른 AI, 일의 결과)에서 생긴 예약인가. 남의 글이 사람 없이 도는 일을 만들지 못하게 꺼 둔 채로 적는다.
fn from_outside(src: &str) -> bool {
    matches!(src, "signal" | "webhook" | "agent" | "mail" | "calendar" | "github" | "hook" | "import") || src.starts_with("job")
}

/// 예약 하나를 적는다. 못 적으면 사람에게 할 말.
pub fn add(s: &Store, new: &New, from: From) -> Result<Booked, String> {
    let (text, at) = (head(&one_line(&new.text), MAX_TEXT), now());
    if text.chars().count() < 2 {
        return Err("무엇을 할지가 비어 있어요.".into());
    }
    let said = match &new.when.rule.event {
        Some(e) => super::event::say(e, at),
        None => say::when(&new.when.rule, new.when.next, at),
    };
    let want = [from.want.map(String::from), from.effort.map(|e| format!("@{e}"))].into_iter().flatten().reduce(|a, b| a + &b);
    let id = {
        let db = s.lock(); // 함께 온 여러 예약이 한도를 넘기지 않게 세고 적는 사이를 막는다
        let on: i64 = db.query_row("SELECT COUNT(*) FROM sched WHERE status IN ('on','paused')", [], |r| r.get(0)).unwrap_or(0);
        if on >= MAX_ON {
            return Err(format!("예약이 {MAX_ON}개로 가득 찼어요. 안 쓰는 것을 지운 뒤 다시 해 주세요."));
        }
        let (status, note) = if from_outside(from.src) { ("paused", Some(NEW_IS_OFF)) } else { ("on", None) };
        s.ins(
            "INSERT INTO sched(text,att,want,kind,rule,say,next,status,last_note,src,created,updated,capped) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
            (&text, from.att, want, new.kind, new.when.rule.text(), &said, new.when.next, status, note, from.src, at, at, from.capped.then_some(1)),
        )
    };
    extend(s, id, new, from.thread);
    s.changed();
    one(s, id).ok_or_else(|| "예약을 적지 못했어요.".into())
}

fn extend(s: &Store, id: i64, new: &New, thread: Option<i64>) {
    let mut more = new.more.clone();
    if new.kind == RUN && more.follow.is_none() {
        more.follow = thread.map(Follow::Fixed);
    }
    if more != More::default() {
        more.save(s, id);
    }
    if new.quiet {
        set_quiet(s, id, true);
    }
    if new.checks.any() {
        set_checks(s, id, &new.checks);
    }
    if new.project.is_some() {
        set_project(s, id, new.project.as_deref());
    }
}

pub fn set_more(s: &Store, id: i64, more: &More) {
    more.save(s, id);
    s.changed();
}

pub fn set_quiet(s: &Store, id: i64, on: bool) {
    s.x("UPDATE sched SET quiet=?, updated=? WHERE id=?", (on.then_some(1), now(), id));
}

pub fn set_checks(s: &Store, id: i64, checks: &Checks) {
    let text = checks.any().then(|| serde_json::to_string(checks).unwrap_or_default());
    s.x("UPDATE sched SET checks=?, updated=? WHERE id=?", (text, now(), id));
}

pub fn set_project(s: &Store, id: i64, project: Option<&str>) {
    s.x("UPDATE sched SET project=?, updated=? WHERE id=?", (project, now(), id));
}

/// 상한을 붙인다. 사람이 뒤에 고쳐도 떼지 않는다.
pub fn cap(s: &Store, id: i64) {
    s.x("UPDATE sched SET capped=1 WHERE id=?", [id]);
}

pub fn set_when(s: &Store, id: i64, when: &When, said: &str) {
    s.x("UPDATE sched SET rule=?, next=?, say=?, updated=? WHERE id=?", (when.rule.text(), when.next, said, now(), id));
    s.changed();
}

pub fn set_text(s: &Store, id: i64, text: &str, kind: &str) {
    s.x("UPDATE sched SET text=?, kind=?, updated=? WHERE id=?", (head(&one_line(text), MAX_TEXT), kind, now(), id));
    s.changed();
}

// 다시 켤 때 지나간 차례는 건너뛰고 다음 차례부터 한다.
fn next_on(b: &Booked, at: f64) -> Option<f64> {
    if b.status != "on" && b.rule.repeats() && b.next.is_none_or(|t| t <= at) {
        b.rule.next_done(at, b.last.unwrap_or(0.0))
    } else {
        b.next
    }
}

/// 지우는 순간의 상태를 같은 문장에서 보관한다. 목록이 늦게 도착해도 스위치 값을 잃지 않는다.
pub fn set_status(s: &Store, b: &Booked, status: &str, note: Option<&str>) {
    let at = now();
    let next = if status == "on" { next_on(b, at) } else { b.next };
    s.x(
        "UPDATE sched SET before_cancel=CASE WHEN ?1='cancelled' THEN status END,
         status=?1, next=?2, last_note=COALESCE(?3,last_note), updated=?4 WHERE id=?5",
        (status, next, note, at, b.id),
    );
    s.changed();
}

/// 지웠던 예약만 복구한다. 멈춘 예약은 실행 대상에 단 한 번도 들어가지 않아야 한다.
pub fn undo_cancel(s: &Store, b: &Booked) -> bool {
    let at = now();
    if b.status != "cancelled" || s.x(
        "UPDATE sched SET status=CASE WHEN before_cancel='on' THEN 'on' ELSE 'paused' END,
         next=CASE WHEN before_cancel='on' THEN ? ELSE next END, before_cancel=NULL, updated=?
         WHERE id=? AND status='cancelled'",
        (next_on(b, at), at, b.id),
    ) != 1 {
        return false;
    }
    s.changed();
    true
}

/// 다음 차례를 적는다. 더 없으면 끝난 예약이 된다.
pub fn set_next(s: &Store, id: i64, next: Option<f64>) {
    let status = if next.is_some() { "on" } else { "done" };
    s.x("UPDATE sched SET next=?, status=?, updated=? WHERE id=?", (next, status, now(), id));
}

pub fn finish(s: &Store, id: i64, note: Option<&str>) {
    s.x("UPDATE sched SET status='done', next=NULL, last_note=COALESCE(?, last_note), updated=? WHERE id=?", (note, now(), id));
    s.changed();
}

/// 이번 차례에 적어 둘 말.
pub fn set_note(s: &Store, id: i64, note: &str) {
    s.x("UPDATE sched SET last_note=?, updated=? WHERE id=?", (note, now(), id));
}

/// 한 차례를 했다.
pub fn set_ran(s: &Store, id: i64, note: &str, made: &Value) {
    let at = now();
    s.x("UPDATE sched SET last_note=?, last=?, runs=runs+1, last_ref=?, updated=? WHERE id=?", (note, at, made.to_string(), at, id));
}

/// 대화가 뒤늦게 맡긴 일을 마지막 차례에 적는다.
pub fn tie(s: &Store, b: &Booked, reply: i64, jobs: &[i64]) {
    if b.made["talk"] == reply {
        let made = json!({"jobs": jobs, "talk": reply}).to_string();
        s.x("UPDATE sched SET last_ref=?, updated=? WHERE id=?", (made, now(), b.id));
    }
}

/// 때를 놓쳐 물어본 메신저 물음을 적어 둔다.
pub fn set_missed(s: &Store, id: i64, ask: i64) {
    let made = json!({"ask": ask}).to_string();
    s.x("UPDATE sched SET status='missed', last_note='때를 놓쳐 물어봄', last_ref=?, updated=? WHERE id=?", (made, now(), id));
}

/// 오래전에 끝난 줄을 치운다.
pub fn sweep(s: &Store, at: f64) {
    let old = "status IN ('done','cancelled','missed') AND updated<? AND (status='cancelled' OR rule NOT LIKE '%\"event\"%' OR updated<?)";
    let ids: Vec<i64> = s.q(&format!("SELECT id FROM sched WHERE {old}"), (at - KEEP, at - KEEP_EVENT)).iter().map(|r| r.i("id")).collect();
    for id in ids {
        s.x("DELETE FROM sched WHERE id=?", [id]);
        for key in [more_key(id), super::history::key(id), super::check::key(id)] {
            s.del(&key);
        }
    }
}

//! 일을 멈춰 두기와 이어서 하기(server/jobctl.py).
//! AI 를 끄고 까닭을 jobs.hold 에 적어 줄에 세워 둔다. 켜 둔 채 세우지 않으므로 plop 을 다시 켜도, 며칠 뒤에도 하던 데서 잇는다.
//! 사용자가 멈춘 것은 이어서 하기를 눌러야 움직이고, 한도·인터넷·로그인·저장 공간 때문에 선 것은 풀리면 저절로 잇는다.
use super::desk::{desk, Halt};
use super::routes::find;
use super::{finish, followup, rest};
use crate::app::App;
use crate::engines::{self, when_ko};
use crate::prelude::*;
use crate::{conf, os, threads};
use parking_lot::Mutex;
use std::collections::HashSet;

/// 저장 공간이 모자라 멈춘 일은 이만큼 비면 잇는다
const FREE: u64 = 5_000_000_000;
/// 로그인했는지 다시 보는 사이(초)
const LOOK_AGAIN: f64 = 300.0;
/// 인터넷이 이어졌는지 다시 보는 사이(초)
const TRY_AGAIN: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// 사용자가 멈췄다
    User,
    /// 이어 해도 같은 데서 멈춘다
    Still,
    /// 까닭을 모르고 자꾸 멈춘다
    Broken,
    Limit,
    /// 대화에 쓸 몫을 남겨 둔다
    Share,
    /// 결과를 확인할 AI 가 쉰다
    Eyes,
    Net,
    Login,
    Disk,
}

/// 까닭의 이름, 화면에 보일 말, 이어서 하기를 누르면 되는 것(단추가 바로 곁에 있는 카드에서는 뺀다)
const SAY: [(Why, &str, &str, &str); 9] = [
    (Why::User, "user", "멈춰 뒀어요.", "이어서 하기를 누르면 하던 데서 이어 해요."),
    (Why::Still, "still", "이어 해도 자꾸 같은 데서 멈춰서 세워 뒀어요.", "이어서 하기를 누르면 다시 해 봐요."),
    (Why::Broken, "broken", "세 번 멈췄지만 원인을 찾지 못해 중지했어요.", "이어서 하기를 누르면 다시 해 봐요."),
    (Why::Limit, "limit", "{who} 사용 한도가 차서 대기 중이에요. {when}쯤 자동으로 이어서 해요.", ""),
    (Why::Share, "share", "대화에 쓸 사용량을 남겨 두려고 대기 중이에요. {when}쯤 자동으로 이어서 해요.", "이어서 하기를 누르면 지금 해요."),
    (Why::Eyes, "eyes", "결과를 확인할 AI 의 사용 한도가 차서 대기 중이에요. {when}쯤 자동으로 이어서 해요.", ""),
    (Why::Net, "net", "인터넷 연결을 기다리고 있어요. 연결되면 자동으로 이어서 해요.", ""),
    (Why::Login, "login", pc!("PC 에서 {who} 로그인을 해 주세요. 로그인하면 자동으로 이어서 해요."), ""),
    (Why::Disk, "disk", pc!("PC 저장 공간이 부족해 멈췄어요. 공간이 확보되면 자동으로 이어서 해요."), ""),
];

impl Why {
    fn row(self) -> (&'static str, &'static str, &'static str) {
        SAY.iter().find(|r| r.0 == self).map_or(("", "", ""), |r| (r.1, r.2, r.3))
    }

    pub fn name(self) -> &'static str {
        self.row().0
    }

    pub fn of(name: &str) -> Option<Why> {
        SAY.iter().find(|r| r.1 == name).map(|r| r.0)
    }

    /// 사용자가 이어서 하기를 눌러야만 다시 움직이나.
    pub fn yours(self) -> bool {
        matches!(self, Why::User | Why::Still | Why::Broken)
    }
}

/// 멈춰 둔 까닭 한 장.
#[derive(Clone, Debug)]
pub struct Hold {
    pub why: Why,
    pub at: f64,
    /// 이때 다시 본다
    pub until: Option<f64>,
    /// 화면에 보일 AI 이름
    pub who: String,
    /// 풀리기를 기다리는 AI
    pub engine: String,
}

impl Hold {
    pub fn new(why: Why) -> Hold {
        Hold { why, at: now(), until: None, who: String::new(), engine: String::new() }
    }

    /// 그 AI 때문에 멈춘 까닭.
    pub fn by(why: Why, e: &dyn engines::Engine, until: Option<f64>) -> Hold {
        Hold { until, who: e.label(), engine: e.name().into(), ..Hold::new(why) }
    }

    /// 멈춰 있지 않으면 None.
    pub fn of(j: &Row) -> Option<Hold> {
        let d = j.json("hold");
        let why = Why::of(st(&d["why"]))?;
        Some(Hold { why, at: num(&d["at"]), until: d["until"].as_f64(), who: st(&d["who"]).into(), engine: st(&d["engine"]).into() })
    }

    /// jobs.hold 에 적는 글.
    pub fn row(&self) -> String {
        let mut d = json!({"why": self.why.name(), "at": self.at});
        for (k, v) in [("until", json!(self.until)), ("who", json!(self.who)), ("engine", json!(self.engine))] {
            if truthy(&v) {
                d[k] = v;
            }
        }
        d.to_string()
    }

    /// 왜 멈춰 있는지 한 줄. more 면 어떻게 다시 움직이는지까지.
    pub fn say(&self, more: bool) -> String {
        let (_, why, how) = self.why.row();
        let said = if more && !how.is_empty() { format!("{why} {how}") } else { why.into() };
        said.replace("{who}", if self.who.is_empty() { "AI" } else { &self.who }).replace("{when}", &when_ko(self.until.unwrap_or_else(now)))
    }

    fn due(&self) -> bool {
        now() >= self.until.unwrap_or(0.0)
    }
}

pub fn yours(j: &Row) -> bool {
    Hold::of(j).is_some_and(|h| h.why.yours())
}

/// 왜 멈춰 있고 어떻게 다시 움직이는지 한 줄. 멈춰 있지 않으면 None.
pub fn why(j: &Row) -> Option<String> {
    Hold::of(j).map(|h| h.say(true))
}

// ---------------------------------------------------------------- 화면에 보일 것
/// 일 하나를 다루는 단추.
pub fn act(j: &Row, id: &str, label: &str, path: &str, body: Value) -> Value {
    json!({"id": id, "label": label, "call": {"path": format!("/jobs/{}/{path}", j.i("id")), "body": body}})
}

/// 카드에 놓을 한 줄과 단추. main 은 가장 눈에 띄게 그릴 단추다. rest 는 저절로 풀리기를 기다리는 동안 둘 단추.
pub fn line(j: &Row, rest: Vec<Value>) -> Option<Value> {
    let h = Hold::of(j)?;
    let you = h.why.yours() || matches!(h.why, Why::Login | Why::Disk);
    let acts = if you || h.why == Why::Share {
        let mut go = act(j, "resume", "이어서 하기", "resume", json!({}));
        go["main"] = json!(you);
        vec![go]
    } else {
        rest
    };
    let state = if you && h.why != Why::User { "held" } else { "off" };
    Some(json!({"id": "hold", "state": state, "text": h.say(false), "acts": acts}))
}

/// plop 이 스스로 풀지 못해 세워 둔 일의 내 차례 카드와 멈춘 때. 사용자가 멈춘 것과 저절로 풀리는 것은 내 차례가 아니다.
pub fn need(j: &Row) -> Option<(Value, f64)> {
    let h = Hold::of(j).filter(|h| matches!(h.why, Why::Still | Why::Broken))?;
    let l = line(j, vec![])?;
    Some((json!({"kind": "stuck", "text": l["text"], "acts": l["acts"], "ref": format!("job:{}", j.i("id")), "step": "이어서 하기"}), h.at))
}

/// 화면의 일 한 장에 얹는 것.
pub fn public(j: &Row) -> Option<Value> {
    Hold::of(j).map(|h| json!({"why": h.why.name(), "say": h.say(true), "yours": h.why.yours()}))
}

/// 눌러야 움직이는 일들. 다른 데서 이어서 하기를 누른 것을 화면이 알게, 없을 때도 빈 목록으로 보낸다.
pub fn paused_jobs(s: &Store) -> Vec<i64> {
    s.q("SELECT id, hold FROM jobs WHERE status='queued' AND hold IS NOT NULL ORDER BY id", []).iter().filter(|j| yours(j)).map(|j| j.i("id")).collect()
}

// ---------------------------------------------------------------- 세우기와 풀기
/// 멈춤 표시를 본 그대로일 때만 바꾼다. 살피는 사이에 사용자가 멈추거나 그만둔 것을 덮지 않게.
fn swap(s: &Store, j: &Row, to: Option<&Hold>) -> bool {
    s.x("UPDATE jobs SET hold=? WHERE id=? AND hold=?", (to.map(Hold::row), j.i("id"), j.s("hold"))) > 0
}

/// 줄에 세울 때의 칸: 하던 대화가 있으면 거기서 잇는다.
fn in_line(j: &Row) -> Value {
    json!({"status": "queued", "step": 1, "error": null, "followup": followup::next_words(j)})
}

/// 필수 질문은 카드 자체가 대기 기록이다. 멈추기 단추와 별개로, 답이 와야만 줄에서 풀린다.
pub fn for_reply(app: &A, jid: i64) {
    desk(app).halt(jid, Halt::Hold);
    threads::touched(app);
}

/// 하던 일을 세워 줄에 둔다. 사용자가 멈춘 것은 다른 까닭이 덮지 않는다.
pub fn put(app: &A, jid: i64, h: &Hold) {
    let _g = app.store.lock();
    let Some(j) = app.store.job(jid) else { return };
    let mut f = in_line(&j);
    if Hold::of(&j).is_none_or(|was| was.why != Why::User) {
        f["hold"] = json!(h.row());
    }
    app.store.update_job(jid, f);
}

/// 멈추라고 한 일의 AI 가 꺼졌다: 하던 데서 이을 수 있게 줄에 세운다. 그사이 끝났거나 그만둔 일이면 멈춤 표시만 지운다.
pub fn parked(app: &A, jid: i64) {
    let _g = app.store.lock();
    let Some(j) = app.store.job(jid) else { return };
    match j.s("status") {
        "running" => {
            let mut f = in_line(&j);
            if let Some(report) = super::early::again(&j) {
                f["report"] = report;
            }
            app.store.update_job(jid, f);
        }
        "queued" => {}
        _ => app.store.update_job(jid, json!({"hold": null})),
    }
}

/// 멈춰 둔 일이면 화면에 보일 까닭, 시작해도 되면 None. 풀렸으면 표시를 지운다.
pub fn held(app: &A, j: &Row) -> Option<String> {
    let h = Hold::of(j)?;
    if !h.why.yours() && free(app, j, &h) && swap(&app.store, j, None) {
        app.store.note_quiet(j.i("id"), "이어서 해요.");
        return None;
    }
    Some(h.say(true))
}

/// 저절로 풀리는 까닭이 풀렸나.
fn free(app: &A, j: &Row, h: &Hold) -> bool {
    match h.why {
        Why::Disk => os::disk(&conf::data()).is_none_or(|(free, _)| free >= FREE),
        Why::Login => {
            if engines::back_since(app, &h.engine, h.at) {
                return true;
            }
            if h.due() && swap(&app.store, j, Some(&Hold { until: Some(now() + LOOK_AGAIN), ..h.clone() })) {
                engines::poke(app);
            }
            false
        }
        Why::Net => {
            if h.due() {
                peek(app, j, h);
            }
            false
        }
        _ => h.due(),
    }
}

/// 인터넷이 이어졌는지 살피는 중인 일
#[derive(Default)]
struct Peeking(Mutex<HashSet<i64>>);

/// 닿는지 보는 데 몇 초가 걸린다. 다른 일이 시작하는 것을 막지 않게 옆에서 본다.
fn peek(app: &A, j: &Row, h: &Hold) {
    let jid = j.i("id");
    if !app.of::<Peeking>().0.lock().insert(jid) {
        return;
    }
    let (app, j, h) = (app.clone(), j.clone(), h.clone());
    App::thread("인터넷 보기", move || {
        let cut = engines::get(&h.engine).is_some_and(|e| e.cut_off());
        let still = Hold { until: Some(now() + TRY_AGAIN), ..h };
        if swap(&app.store, &j, cut.then_some(&still)) && !cut {
            app.store.note(jid, "인터넷이 이어져서 하던 데서 이어 해요.");
            desk(&app).ring();
        }
        app.of::<Peeking>().0.lock().remove(&jid);
    });
}

// ---------------------------------------------------------------- 사람이 누른 것
/// 나눈 일의 미션 가운데 아직 안 끝났고 멈춰 둔(held) 것이나 아닌 것.
fn kids(app: &A, j: &Row, held: bool) -> Vec<i64> {
    let open = |k: &Row| ["queued", "running"].contains(&k.s("status")) && k.b("hold") == held;
    app.store.children(j.i("id")).iter().filter(|k| open(k)).map(|k| k.i("id")).collect()
}

/// 미션으로 나뉘어 스스로는 돌지 않는 일인가. 끝난 뒤 이어 시킨 말은 스스로 한다.
fn divided(j: &Row) -> bool {
    j.s("kind") == "project" && !j.b("followup")
}

/// 하던 데를 적어 두고 AI 를 끈다. 안 되면 까닭.
pub fn pause(app: &A, j: &Row) -> Result<(), &'static str> {
    let (s, jid) = (&app.store, j.i("id"));
    if divided(j) {
        let kids = kids(app, j, false);
        if kids.is_empty() {
            return Err("멈출 일이 없어요.");
        }
        for k in kids.iter().filter_map(|k| s.job(*k)) {
            let _ = pause(app, &k); // 그사이 끝난 미션은 둔다
        }
        return Ok(());
    }
    if !["queued", "running"].contains(&j.s("status")) {
        return Err("하고 있거나 기다리는 일만 멈출 수 있어요.");
    }
    // 끄기 앞에 적는다: 끄는 사이에 plop 이 꺼져도 멈춘 채로
    s.update_job_quiet(jid, json!({"hold": Hold::new(Why::User).row()}));
    if !desk(app).halt(jid, Halt::Hold) && j.s("status") == "running" {
        s.update_job(jid, json!({"hold": null}));
        return Err("지금 막 끝나고 있어요.");
    }
    s.note(jid, "멈춰 뒀어요.");
    threads::touched(app); // 상태 소식은 잇단 것을 묶어, 멈췄다 바로 이은 것이 화면에 안 바뀐 것으로 보인다
    Ok(())
}

/// 줄 맨 앞에서 하던 데를 잇는다.
pub fn resume(app: &A, j: &Row) {
    let (s, jid) = (&app.store, j.i("id"));
    if divided(j) {
        for k in kids(app, j, true).iter().filter_map(|k| s.job(*k)) {
            resume(app, &k);
        }
        return;
    }
    if !j.b("hold") {
        return;
    }
    rest::forget(s, jid);
    finish::pressed(app, jid);
    s.update_job_quiet(jid, json!({"hold": null, "pos": s.top_pos(j)}));
    s.note(jid, "이어서 해요.");
    threads::touched(app);
    desk(app).ring();
}

/// POST /jobs/N/pause, /jobs/N/resume
pub fn route(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    if rq.s(1) != "pause" {
        resume(app, &j);
        return Ok(json!({"ok": true, "paused": false}).into());
    }
    pause(app, &j).map_err(|why| Bad::new(400, why))?;
    Ok(json!({"ok": true, "paused": true, "say": Hold::new(Why::User).say(true)}).into())
}

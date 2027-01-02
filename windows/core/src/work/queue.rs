//! 줄 돌리기: 줄에 선 일을 차례대로, 정한 개수까지 함께 시작한다(server/worker.py 의 _work_loop·_dispatch·_slot, queue_policy.py).
//! 스레드 하나가 5초마다, 또는 종이 울릴 때 한 바퀴 돈다. 시작하지 못한 일에는 까닭을 남긴다(화면의 wait_why).
use super::choose::{choose, Choice, NoAi};
use super::desk::{desk, Halt, Seat};
use super::{again, before, finish, folders, followup, hold, missions, offline, ram, rest, run, waits};
use crate::app::{App, A};
use crate::site::rec::owner;
use crate::store::Row;
use crate::talk::{council, race};
use crate::util::*;
use crate::{conf, engines, kin, lastask, os, pieces, route, site, threads, usage};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const PAUSED: &str = "paused";
/// Claude 의 이번 주 한도가 이만큼(%) 차면 한 번에 하나씩만 한다
const WEEK_TIGHT: i64 = 95;

pub fn paused(app: &A) -> bool {
    truthy(&app.store.get(PAUSED))
}

/// 새 일을 시작하지 않게 하거나 다시 시작하게 한다. 도는 일은 그대로 끝까지 간다.
pub fn pause(app: &A, on: bool) {
    app.store.set(PAUSED, on);
    if !on {
        rest::clear(&app.store); // 계속 누르면 한도로 쉬던 것도 다시 해 본다
        engines::wake(app, None);
    }
    app.store.changed();
    desk(app).ring();
}

/// 켤 때 한 번: 남은 것을 추스르고 줄 돌리기 스레드를 띄운다.
pub fn start(app: &A) {
    missions::pick_up(app);
    let app = app.clone();
    App::thread("일 줄", move || {
        while !app.closing() {
            pieces::safely("work", "줄 돌리기", || turn(&app));
            desk(&app).nap(Duration::from_secs(5));
        }
    });
}

/// 한 바퀴.
fn turn(app: &A) {
    app.store.expire_asks();
    watch(app);
    offline::tick(app);
    again::look(app);
    let waits = match (paused(app), again::holds(app)) {
        (true, _) => all_wait(app, "멈춤이 풀리면 시작"),
        (_, true) => all_wait(app, "plop 이 다시 켜지면 시작"),
        _ => dispatch(app),
    };
    if waits::put(&app.store, waits) {
        app.store.changed();
    }
}

/// 아무 일도 시작하지 않는 동안 줄에 선 일들의 까닭. 따로 멈춰 둔 일은 그 까닭이 앞선다.
fn all_wait(app: &A, all: &str) -> HashMap<i64, String> {
    let why = |id: i64| app.store.job(id).and_then(|j| hold::why(&j)).unwrap_or_else(|| all.into());
    app.store.queued_ids().into_iter().map(|id| (id, why(id))).collect()
}

/// 소식이 끊긴 일을 끊고, 말씀하신 때가 된 완주는 나온 결과로 마친다.
fn watch(app: &A) {
    for jid in desk(app).ids() {
        finish::late(app, jid);
    }
    for (jid, live) in desk(app).seats().into_iter().flat_map(|(jid, s)| s.lives.into_iter().map(move |l| (jid, l))) {
        let Some(min) = live.lost() else { continue };
        // 사람의 답을 기다리는 시간은 멈춘 것이 아니다
        if app.store.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending' AND IFNULL(kind,'')!='고르기'", [jid]) > 0 {
            live.heard();
            continue;
        }
        app.store.note(jid, &format!("{min}분 동안 소식이 없어 실행을 끊었어요."));
        live.cut(min);
    }
}

/// 줄을 앞에서부터 보며 시작할 수 있는 일을 시작한다. 기다리는 일마다 까닭을 돌려준다.
fn dispatch(app: &A) -> HashMap<i64, String> {
    let ids = app.store.queued_ids();
    rest::sweep(&app.store, &ids);
    let mut waits = HashMap::new();
    if ids.is_empty() {
        desk(app).ram.lock().idle();
        return waits;
    }
    let mut round = Round::new(app);
    let mut starts = vec![];
    for jid in ids {
        let Some(j) = app.store.job(jid).filter(|j| j.s("status") == "queued") else { continue };
        if desk(app).at(jid, |_| ()).is_some() {
            continue; // 앞 차례를 끝맺는 중이다
        }
        match round.ready(&j) {
            Ok(Go::Run(first)) => {
                if round.sit(&j, &first) {
                    starts.push((jid, *first));
                }
            }
            Ok(Go::Project) => {
                {
                    let _guard = app.store.lock();
                    if paused(app) || !app.store.update_job_if(jid, "queued", json!({"status": "running", "step": 2})) {
                        continue;
                    }
                }
                missions::step(app, jid);
                lastask::settle(app, jid);
            }
            Ok(Go::Settled) => {}
            Err(why) => {
                waits.insert(jid, why);
            }
        }
    }
    // 모두 자리에 앉힌 뒤에 시작해야 서로를 "함께 하는 일"로 안다
    for (jid, first) in starts {
        let app = app.clone();
        App::thread(&format!("일 {jid}"), move || slot(&app, jid, first));
    }
    waits
}

/// 시작할 일을 어떻게 할지.
enum Go {
    Run(Box<Result<Choice, NoAi>>),
    /// 미션을 거느린 일은 스스로 돌지 않는다
    Project,
    /// 돌리지 않고 이미 정리했다(맡을 AI 가 없는 검토)
    Settled,
}

/// 한 바퀴 동안 보는 것.
struct Round<'a> {
    app: &'a A,
    cfg: Arc<Value>,
    ram: ram::Level,
    /// 확인 카드의 답을 기다리는 일. 자리를 차지하지 않는다
    held: HashSet<i64>,
    /// 시작해도 되는지 묻고 있는 일
    unsaid: HashSet<i64>,
    /// 먼저 기다린 일이 맡아 둔 스레드(스레드, 그 일)
    booked: Vec<(i64, i64)>,
    /// 계획을 다른 AI 와 함께 보는 일이 있는 스레드와 그 일의 자리
    planned: HashMap<i64, f64>,
    /// 미션들이 나눠 하는 중인 일과 그 스레드. 스스로 돌지 않아 자리에는 없다
    shared: Vec<(i64, i64)>,
}

impl Round<'_> {
    fn new(app: &A) -> Round<'_> {
        let cfg = conf::get();
        let ram = desk(app).ram.lock().look(&cfg, now(), os::memory);
        desk(app).disk.lock().look(os::disk(&conf::work_dir()).map(|(free, _)| free));
        let unsaid = before::unsaid(&app.store);
        Round { app, held: app.store.waiting_ids(), shared: shared(app, &unsaid), unsaid, booked: vec![], planned: council::threads(app), cfg, ram }
    }

    /// 지금 시작해도 되나. 안 되면 까닭.
    fn ready(&mut self, j: &Row) -> Result<Go, String> {
        if crate::choice::waiting_for_reply(&self.app.store, j.i("id")) {
            return Err("답을 기다리고 있어요".into());
        }
        let seats = desk(self.app).seats();
        let quick = j.s("kind") == "quick";
        if finish::late(self.app, j.i("id")) {
            return Err(rest::SOON.into()); // 이제 마지막 답만 쓴다. 다음 바퀴에 시작한다
        }
        if let Some(why) = hold::held(self.app, j) {
            if !hold::yours(j) {
                self.book(thread_of(self.app, j), j);
            }
            return Err(why);
        }
        if [j.i("id"), j.i("parent")].iter().any(|id| self.unsaid.contains(id)) {
            return Err(before::WAIT.into());
        }
        if let Some(why) = desk(self.app).disk.lock().wait(self.app, j).filter(|_| j.s("need") == "code") {
            return Err(why);
        }
        self.room(&seats, quick)?;
        let thread = thread_of(self.app, j);
        if let Some(at) = rest::until(&self.app.store, j).or_else(|| self.asleep(j)) {
            self.book(thread, j);
            return Err(rest::say(at));
        }
        self.clash(&seats, j, thread).inspect_err(|_| self.book(thread, j))?;
        if !missions::after_done(self.app, j) {
            let big = j.oi("parent").unwrap_or(j.i("id"));
            return Err(kin::turns::wait(&self.app.store, big).unwrap_or("먼저 할 일이 끝나면 시작".into()));
        }
        if let Some(why) = kin::joint::wait(self.app, j) {
            return Err(why);
        }
        if j.s("kind") == "project" && !j.b("followup") {
            return Ok(Go::Project);
        }
        let first = match missions::reviewer(self.app, j) {
            None => choose(self.app, j, &[]),
            Some(Ok(c)) => Ok(c),
            Some(Err(why)) => {
                missions::skip_review(self.app, j, &why);
                return Ok(Go::Settled);
            }
        };
        match &first {
            Err(NoAi::Resting(at)) => {
                self.book(thread, j);
                Err(rest::say(*at))
            }
            Ok(c) => {
                self.engine_room(&seats, c, quick).inspect_err(|_| self.book(thread, j))?;
                Ok(Go::Run(Box::new(first)))
            }
            Err(NoAi::None(_)) => Ok(Go::Run(Box::new(first))),
        }
    }

    /// 완주를 맡을 센 AI 가 모두 쉬면 풀리는 때. 마지막 답만 남았으면 쉬는 AI 로도 맺는다.
    fn asleep(&self, j: &Row) -> Option<f64> {
        let app = self.app;
        (finish::on(j) && !finish::ending(app, j.i("id"))).then(|| route::asleep(app, &route::Want::of_job(app, j))).flatten()
    }

    /// 자리가 있나. 가벼운 부탁은 자리가 찼어도 하나까지 더 받는다.
    fn room(&self, seats: &HashMap<i64, Seat>, quick: bool) -> Result<(), String> {
        let used = seats.keys().filter(|id| !self.held.contains(id)).count();
        let most = (int(&self.cfg["parallel"]).max(1)) as usize;
        let limit = desk(self.app).ram.lock().seats(most, used > 0, &self.cfg, now());
        // 답이 한꺼번에 와도 넘치지 않게 모두 더한 수는 두 배까지만
        let full = used >= limit || seats.len() >= (2 * limit).max(2);
        if !full || (quick && limit >= 2 && !seats.values().any(|s| s.quick)) {
            return Ok(());
        }
        Err(match (limit, self.ram) {
            (0, _) => "램이 여유로워지면 시작",
            (_, ram::Level::Warn) => "메모리가 부족해 한 번에 하나씩 진행",
            _ => "앞의 일이 끝나면 시작",
        }
        .into())
    }

    /// 이 일이 먼저 기다렸다. 뒤에 온 일이 그 스레드를 앞지르지 못한다.
    fn book(&mut self, thread: Option<i64>, j: &Row) {
        self.booked.extend(thread.map(|t| (t, j.i("id"))));
    }

    /// 같은 스레드의 일은 하나씩, 같은 프로젝트의 코드도 한 번에 하나만 고친다.
    fn clash(&self, seats: &HashMap<i64, Seat>, j: &Row, thread: Option<i64>) -> Result<(), String> {
        let shares = |job: i64, at: Option<i64>| at.is_some() && at == thread && !race::side_by_side(&self.app.store, job, j.i("id"));
        let planned = thread.and_then(|t| self.planned.get(&t)).is_some_and(|pos| *pos < j.f("pos"));
        let others = self.booked.iter().chain(&self.shared);
        if planned || others.filter(|(_, job)| *job != j.i("id")).any(|(t, job)| shares(*job, Some(*t))) || seats.iter().any(|(id, s)| shares(*id, s.thread)) {
            return Err(waits::SAME_THREAD.into());
        }
        let lane = lane(self.app, j);
        if lane.is_some_and(|l| l != conf::work_dir() && seats.values().any(|s| s.code.as_ref() == Some(&l))) {
            return Err("같은 프로젝트 코드를 고치는 중".into());
        }
        Ok(())
    }

    /// 맡을 AI 가 한 번에 받는 수. 내 PC 의 AI 는 하나씩 돌린다.
    fn engine_room(&self, seats: &HashMap<i64, Seat>, c: &Choice, quick: bool) -> Result<(), String> {
        let name = c.engine.name();
        let local = c.engine.auth() == engines::Auth::Local;
        let busy = seats.iter().filter(|(id, s)| s.engine == name && !self.held.contains(id)).count() as i64;
        let saving = c.engine.kind() == "claude_code" && self.saving(name);
        let set = int(&self.cfg["engines"][name]["max_parallel"]);
        let most = match set {
            _ if saving => 1,
            n if n > 0 => n,
            _ if local => 1,
            _ => 10,
        };
        if busy < most + (quick && !local) as i64 {
            return Ok(());
        }
        Err(match (saving, local) {
            (true, _) => "Claude 한도를 아끼려 차례 대기".into(),
            (_, true) => pc!("내 PC AI 앞 일이 끝나면 시작").into(),
            _ => format!("{} 앞 일이 끝나면 시작", c.pick.label),
        })
    }

    /// Claude 의 한도가 거의 찼나. 여럿이 함께 쓰면 모두 하다 만다.
    fn saving(&self, engine: &str) -> bool {
        let used = |window: &str| {
            let r = usage::limit(self.app, window, engine);
            if num(&r["reset"]) > now() {
                int(&r["pct"])
            } else {
                0
            }
        };
        used("five") >= int(&self.cfg["parallel_save_at"]).max(1) || used("week") >= WEEK_TIGHT
    }

    /// 자리에 앉힌다. 그사이 그만둔 일이면 false.
    fn sit(&self, j: &Row, first: &Result<Choice, NoAi>) -> bool {
        let jid = j.i("id");
        let seat = Seat {
            engine: first.as_ref().map(|c| c.engine.name().to_string()).unwrap_or_default(),
            quick: j.s("kind") == "quick",
            thread: thread_of(self.app, j),
            code: lane(self.app, j),
            ..Default::default()
        };
        let d = desk(self.app);
        if !d.sit(jid, seat) {
            return false;
        }
        let begun = {
            let _g = self.app.store.lock(); // 시작하려는 사이에 멈추기를 누를 수 있다
            !paused(self.app)
                && !crate::choice::waiting_for_reply(&self.app.store, jid)
                && !self.app.store.job(jid).is_some_and(|j| hold::yours(&j))
                && self.app.store.update_job_if(jid, "queued", json!({"status": "running", "step": 1, "started": now(), "error": null}))
        };
        if !begun {
            d.leave(jid);
            return false;
        }
        d.ram.lock().started(jid, now());
        true
    }
}

/// 코드를 고치는 일이면 그 폴더. 제 자리를 받는 일은 저마다 다르다.
fn lane(app: &A, j: &Row) -> Option<PathBuf> {
    (j.s("need") == "code").then(|| site::lane(app, j, &folders::home_of(app, j)))
}

/// 미션을 거느리고 하는 중인 일들(스레드, 그 일). 시작해도 되는지 묻고 있거나 멈춰 둔 일은 스레드를 차지하지 않는다.
fn shared(app: &A, unsaid: &HashSet<i64>) -> Vec<(i64, i64)> {
    let rows = app.store.q("SELECT * FROM jobs WHERE kind='project' AND status='running' AND followup IS NULL", []);
    let works = rows.iter().filter(|j| !unsaid.contains(&j.i("id")) && hold::why(j).is_none());
    works.filter_map(|j| Some((thread_of(app, j)?, j.i("id")))).collect()
}

/// 자리를 나눌 스레드. 미션과 검토, 가벼운 부탁은 앞 일을 기다리지 않는다.
fn thread_of(app: &A, j: &Row) -> Option<i64> {
    if j.b("parent") || ["mission", "review", "quick"].contains(&j.s("kind")) {
        return None;
    }
    threads::of(&app.store, "job", j.i("id"))
}

/// 일 하나의 스레드: 돌리고, 자리를 비우고, 뒤를 정리한다.
fn slot(app: &A, jid: i64, first: Result<Choice, NoAi>) {
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run::run(app, jid, first)));
    if done.is_err() && !app.closing() {
        let error = "plop 안에서 문제가 생겼어요. '다시'를 누르면 이어서 해요.";
        app.store.update_job_if(jid, "running", json!({"status": "failed", "error": error, "finished": now()}));
    }
    let halt = desk(app).leave(jid).and_then(|s| s.halt);
    if app.closing() {
        return; // 저장소를 그대로 두어 다시 켤 때 잇는다
    }
    app.store.cancel_asks_of(jid);
    pieces::safely("work", "일 뒤 정리", || after(app, jid, halt));
    app.store.changed();
    let later = app.clone();
    app.rt.spawn(async move {
        // 끝난 일이 진행 목록에서 빠지는 것을 화면에 알린다
        tokio::time::sleep(Duration::from_secs_f64(crate::store::KEEP_DONE_SEC + 1.0)).await;
        later.store.changed();
    });
    desk(app).ring();
}

/// 일이 자리를 비운 뒤: 바뀐 요청이면 다시 세우고, 미션이면 프로젝트의 다음 걸음을 정한다.
fn after(app: &A, jid: i64, halt: Option<Halt>) {
    match halt {
        Some(Halt::Amend | Halt::Switch) => followup::again(app, jid, halt),
        Some(Halt::Hold) => {
            hold::parked(app, jid);
            followup::hand_down(app, jid);
        }
        _ => followup::hand_down(app, jid),
    }
    let Some(j) = app.store.job(jid) else { return };
    if let Some(pid) = j.oi("parent").filter(|p| *p > 0) {
        missions::step(app, pid);
    }
    lastask::settle(app, owner(&j)); // 다 끝났으면 여쭐 것을 카드 한 장으로
}

/// 화면에 보낼 상태에 얹는 것: 돌리는 중인지, 램, 기다리는 까닭, 멈춰 둔 일.
pub fn state(app: &A, out: &mut serde_json::Map<String, Value>) {
    let d = desk(app);
    out.insert("worker".into(), json!(word(app)));
    if let Some(r) = d.ram.lock().public() {
        out.insert("ram".into(), r);
    }
    let whys = waits::all(&app.store);
    for j in out.get_mut("jobs").and_then(Value::as_array_mut).into_iter().flatten().filter(|j| j["status"] == "queued") {
        if let Some(why) = whys[j["id"].to_string()].as_str() {
            j["wait_why"] = json!(why);
        }
    }
    out.insert("paused_jobs".into(), json!(hold::paused_jobs(&app.store)));
}

/// 돌리기의 상태 한 낱말.
pub fn word(app: &A) -> &'static str {
    match (paused(app), desk(app).ids().is_empty()) {
        (true, _) => "paused",
        (_, false) => "busy",
        _ => "idle",
    }
}

#[test]
fn a_pause_between_selecting_and_starting_also_stops_the_next_job() {
    let d = super::tests::open(json!({}));
    let id = d.add("허락을 받고 이어갈 일");
    let j = d.app.store.job(id).unwrap();
    let round = Round::new(&d.app);
    let first = choose(&d.app, &j, &[]);
    pause(&d.app, true);
    assert!(!round.sit(&j, &first));
    assert!(desk(&d.app).ids().is_empty());
    assert_eq!(d.app.store.job(id).unwrap().s("status"), "queued");
    pause(&d.app, false);
    assert!(round.sit(&j, &first));
    desk(&d.app).leave(id);
}

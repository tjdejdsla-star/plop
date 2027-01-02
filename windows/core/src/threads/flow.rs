//! 스레드 하나의 흐름(server/flow.py): 지금 상태 넷(me 내 차례 · run 하는 중 · new 새 결과 · done 끝남), 걸음, 끝맺음.
use super::need::need;
use super::page::{Page, ACTIVE};
use super::text::{ago, doing, plain, report, whole};
use super::{show, who};
use crate::models;
use crate::store::{Row, Store};
use crate::turn;
use crate::util::*;
use crate::work::early::CHECK;
use crate::work::finish;
use crate::work::hold::Hold;
use serde_json::{json, Value};

/// 이보다 오래 열어 보지 않은 결과는 새 결과로 치지 않는다.
pub const NEW_DAYS: f64 = 7.0;
const STEPS_MAX: usize = 12;

/// 스레드의 지금.
#[derive(Default)]
pub struct Phase {
    pub name: &'static str,
    /// 밑글 한 줄: 내 차례면 부탁, 하는 중이면 지금 하는 것, 새 결과면 결과
    pub now: String,
    pub need: Value,
    pub steps: Vec<Value>,
    pub result: String,
    pub result_job: Option<i64>,
    /// 남은 일을 모두 사용자가 멈춰 둔 스레드
    rests: bool,
}

impl Phase {
    /// 화면에 알리는 이름. 멈춰 둔 스레드도 안에서는 하는 중이라 알림과 정리는 달라지지 않는다.
    pub fn shown(&self) -> &'static str {
        if self.rests {
            "paused"
        } else {
            self.name
        }
    }
}

fn live(jobs: &[&Row]) -> bool {
    jobs.iter().any(|j| ACTIVE.contains(&j.s("status")))
}

pub fn phase(s: &Store, page: &Page, t: &Row) -> Phase {
    let mut p = of_jobs(s, page, t);
    if p.name == "me" {
        p.need = turn::snooze(turn::dress(p.need, t.i("id")), t.i("id"));
        return p;
    }
    // 담아 둔 메모를 꺼내 여쭤본 스레드는 고르실 때까지 내 차례다
    let Some(need) = crate::memo::need(s, t.i("id")) else { return p };
    Phase { name: "me", now: st(&need["text"]).into(), need: turn::snooze(turn::dress(need, t.i("id")), t.i("id")), steps: p.steps, ..Phase::default() }
}

fn of_jobs(s: &Store, page: &Page, t: &Row) -> Phase {
    let jobs = page.jobs(t.i("id"));
    let mut need = match need(s, page, &jobs) {
        Value::Null => page.asked.get(&t.i("id")).cloned().unwrap_or(Value::Null),
        need => need,
    };
    let steps = steps(s, &jobs, &need);
    if !need.is_null() {
        if !truthy(&need["sub"]) {
            need["sub"] = need["text"].clone();
        }
        return Phase { name: "me", now: st(&need["text"]).into(), need, steps, ..Phase::default() };
    }
    let Some(last) = jobs.last() else {
        return Phase { name: "done", now: "대화".into(), ..Phase::default() };
    };
    if live(&jobs) {
        let (id, now) = (t.i("id"), plain(&now_line(page, t.i("id")).0, Some(60)));
        return Phase { name: "run", now, steps, rests: page.rests(id), ..Phase::default() };
    }
    let result = result_line(s, last);
    let seen = match t.of("seen_at") {
        None => !page.fresh.contains(&last.i("id")),
        Some(at) => last.f("finished") <= at,
    };
    let fresh = last.s("status") != "failed" && !seen && now() - last.f("finished") < NEW_DAYS * 86400.0;
    Phase {
        name: if fresh { "new" } else { "done" },
        now: if fresh { result.clone() } else { String::new() },
        steps,
        result,
        result_job: Some(last.i("id")),
        ..Phase::default()
    }
}

/// 결과 한 줄. 끝내지 못했으면 멈춘 까닭.
fn result_line(s: &Store, j: &Row) -> String {
    if let Some(why) = Some(j).filter(|j| j.s("status") == "failed").and_then(|j| super::stopped::of(s, j)) {
        return plain(&why.why(j), Some(90));
    }
    let rep = report(j);
    plain(j_head(j, &rep), Some(90))
}

pub fn j_head<'a>(j: &'a Row, rep: &'a Value) -> &'a str {
    match st(&rep["head"]) {
        "" => j.s("summary"),
        h => h,
    }
}

/// 스레드 한 줄의 상태 글: 하는 중, 기다림, 내 차례, 끝남 3분 전, 멈춤, 그만둠, 대화
pub fn state(page: &Page, thread: i64) -> String {
    let Some(j) = page.latest(thread) else { return "대화".into() };
    if page.waiting(thread) {
        return "내 차례".into();
    }
    match j.s("status") {
        "running" => "하는 중".into(),
        // 옛 앱은 모르는 글이면 내 차례로 묶는다. 멈췄다는 것은 phase 가 말한다
        "queued" if page.rests(thread) => "하는 중".into(),
        "planning" | "queued" => "기다림".into(),
        "done" => format!("끝남 {}", ago(j.f("finished"))),
        "failed" => "멈춤".into(),
        _ => "그만둠".into(),
    }
}

/// 지금 하는 것 한 줄과 맡은 AI. 끝난 스레드는 빈 글.
pub fn now_line(page: &Page, thread: i64) -> (String, Option<&'static str>) {
    let newest = |want: &[&str]| page.raw(thread).iter().rev().find(|j| want.contains(&j.s("status")));
    match state(page, thread).as_str() {
        "내 차례" => ("내 차례예요".into(), None),
        "하는 중" | "기다림" => {
            let Some(j) = newest(&["running"]) else { return (newest(&["planning", "queued"]).map(|j| before(page, j)).unwrap_or_default(), None) };
            let ai = working_ai(page, j);
            let now = job_now(page, j);
            if ai == Some("codex") {
                let pick = models::display_pick(j);
                return (who::codex_line(pick["model_label"].as_str().unwrap_or("모델 미확인"), &now), ai);
            }
            (now, ai)
        }
        _ => (String::new(), None),
    }
}

/// 아직 시작하지 않은 일의 한 줄.
fn before(page: &Page, j: &Row) -> String {
    if j.s("status") == "planning" {
        return doing(j).unwrap_or_else(|| "준비하는 중".into());
    }
    Some(waits(page, j)).filter(|w| !w.is_empty()).unwrap_or_else(|| "차례를 기다려요".into())
}

/// 이 일이 지금 하는 것이나 기다리는 까닭. 모르면 빈 글.
pub fn now_of(page: &Page, j: &Row) -> String {
    match j.s("status") {
        "queued" => waits(page, j),
        "planning" => Some(job_now(page, j)).filter(|now| !now.is_empty()).unwrap_or_else(|| "준비하는 중".into()),
        _ => job_now(page, j),
    }
}

/// 줄에 선 일이 멈춰 있거나 기다리는 까닭. 모르면 빈 글.
fn waits(page: &Page, j: &Row) -> String {
    Hold::of(j).map(|h| h.say(false)).unwrap_or_else(|| page.why(j.i("id")).unwrap_or("").into())
}

/// 일의 지금 과정. 미션으로 나눈 일이면 하는 중인 미션의 것.
fn job_now(page: &Page, j: &Row) -> String {
    match super::finish::early(j) {
        Some(_) if finish::now_line(j).is_some() => return finish::now_line(j).unwrap_or("").into(),
        Some((CHECK, _)) => return "다 했어요. 마지막으로 확인하고 있어요.".into(),
        Some(_) => return "다 했어요. 확인하다 찾은 것을 고치고 있어요.".into(),
        None => {}
    }
    let own = doing(j);
    own.or_else(|| page.working(j.i("id")).take(3).find_map(doing)).unwrap_or_default()
}

/// 줄여서 보낸 한 줄의 줄이지 않은 글. 미션의 말이면 그 미션의 기록에서 찾는다.
pub fn now_full(page: &Page, j: &Row, line: &str) -> Option<String> {
    whole(j, line).or_else(|| page.working(j.i("id")).find_map(|k| whole(k, line)))
}

fn working_ai(page: &Page, j: &Row) -> Option<&'static str> {
    let (engine, model) = match page.runs.get(&j.i("id")) {
        Some(r) => (r.s("engine"), r.s("model")),
        None => (j.s("engine"), j.s("model")),
    };
    Some(models::family(engine, model)).filter(|f| !engine.is_empty() && *f != "tool")
}

/// 걸음 목록: 일마다 한 걸음. 많으면 앞의 끝난 것은 "n단계 끝남" 하나로 접는다.
fn steps(s: &Store, jobs: &[&Row], need: &Value) -> Vec<Value> {
    let mut extra = vec![];
    if !need.is_null() {
        let t = if truthy(&need["step"]) { &need["step"] } else { &need["text"] };
        extra.push(json!({"t": t, "s": "m"}));
    }
    let ended = |j: &&&Row| ["done", "canceled", "failed"].contains(&j.s("status"));
    let mut jobs: Vec<&Row> = jobs.iter().filter(|j| need["kind"] != "stuck" || j.s("status") != "failed").copied().collect();
    let room = STEPS_MAX - extra.len();
    let mut out = vec![];
    if jobs.len() > room {
        let fold = jobs.len() - room + 1;
        if jobs[..fold].iter().all(|j| ended(&j)) {
            out.push(json!({"t": format!("{fold}단계 끝남"), "s": "d"}));
            jobs.drain(..fold);
        } else {
            jobs.drain(..jobs.len() - room);
        }
    }
    out.extend(jobs.iter().map(|j| step(s, j)));
    out.extend(extra);
    out
}

fn step(s: &Store, j: &Row) -> Value {
    let state = match j.s("status") {
        "done" | "canceled" | "failed" => "d",
        "running" => "r",
        _ => "w",
    };
    let mut out = json!({"t": title(j), "s": state, "job": j.i("id")});
    who::annotate(&mut out, j, false);
    who::fill(&mut out, &who::meta(j));
    if state != "d" {
        let plan = who::plan_steps(s, j);
        if !plan.is_empty() {
            out["plan"] = json!(plan);
        }
    }
    out
}

/// 걸음과 결과 카드에 쓰는 일 이름.
pub fn title(j: &Row) -> String {
    match plain(j.s("title"), Some(30)) {
        t if t.is_empty() => "일".into(),
        t => t,
    }
}

/// 스레드 맨 끝 맺음 카드. 끝났으면 결과(result), 아직이면 지금까지(sofar). 첫 걸음이 끝나기 앞이면 None.
pub fn end(s: &Store, page: &Page, t: &Row, p: &Phase) -> Option<Value> {
    let jobs = page.jobs(t.i("id"));
    let dones: Vec<&Row> = jobs.iter().filter(|j| ["done", "canceled"].contains(&j.s("status"))).copied().collect();
    let last = dones.iter().find(|j| Some(j.i("id")) == p.result_job).or(dones.last())?;
    let rep = report(last);
    let files = crate::result::show::list(s, last, &rep);
    let whole = plain(j_head(last, &rep), Some(200));
    let (kind, head) = if ["new", "done"].contains(&p.name) && !live(&jobs) {
        ("result", whole)
    } else {
        let sofar = &page.sofar.get(&t.i("id")).cloned().unwrap_or_default();
        let enough = dones.len() > 1 && int(&sofar["n"]) >= dones.len() as i64 - 1;
        ("sofar", if enough && truthy(&sofar["head"]) { st(&sofar["head"]).into() } else { whole })
    };
    if head.is_empty() && files.is_empty() {
        return None;
    }
    let changes = rep["changes"].as_array().map_or(0, |c| c.iter().filter(|c| truthy(&c["after"])).count());
    // 내 차례 카드에 볼 것이 있으면 맺음 카드의 그림은 뺀다
    let card = if truthy(&p.need["show"]) { vec![] } else { show::for_card(&files) };
    Some(json!({"kind": kind, "head": head, "show": card, "changes_n": changes, "job": last.i("id")}))
}

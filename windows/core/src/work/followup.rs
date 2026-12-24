//! 이미 있는 일에 말을 보태거나 다시 시킨다: 이어서 시키기, 바뀐 요청, 다시 하기, AI·모델·노력 바꾸기, 잠시 멈추기
//! (server/worker.py 의 _amend·configure_job·_requeue_*, server/jobctl.py).
use super::desk::{desk, Halt};
use super::{ga, has_result, missions, run};
use crate::app::A;
use crate::engines;
use crate::models;
use crate::permissions::{levels::Level, round};
use crate::prelude::Bad;
use crate::route::EFFORTS;
use crate::store::{Row, Store, RECOVER_AGAIN};
use crate::threads::{self, stopped};
use crate::util::*;
use serde_json::{json, Map, Value};

pub const AMEND_HEAD: &str = "\n\n[뒤에 들어온 요청으로 바뀐 점 - 앞의 지시와 다르면 이것을 따른다]\n";
const AMEND_FOLLOW: &str = "뒤에 들어온 요청이 이 일을 바꿨다. 이미 한 것은 살리되, 아래에 맞게 결과를 고쳐서 끝까지 해 줘. 끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약에 무엇이 바뀌었는지 한마디 적는다.\n\n[바뀐 요청]\n";
pub const AGAIN: &str = "멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘.";
const REDO: &str = "바뀐 모델과 노력으로 앞서 나온 결과를 다시 확인하고 더 완성도 있게 마무리해 줘.";
/// 잠시 멈춘 일은 이만큼(초) 지나면 저절로 이어 한다
pub const FREEZE_SEC: f64 = 2.0 * 3600.0;

/// 일이 도는 동안 받은 말. 다시 켜도 남게 kv 에 둔다.
fn later_key(jid: i64) -> String {
    format!("later:{jid}")
}

fn waiting_words(app: &A, jid: i64) -> Vec<String> {
    app.store.get(&later_key(jid)).as_array().into_iter().flatten().map(|v| st(v).to_string()).filter(|s| !s.is_empty()).collect()
}

/// 이어 시킨 말로 일의 이름이 바뀔 수 있나: 끊긴 것을 잇기만 하는 말이면 하는 일은 그대로다.
pub fn renames(j: &Row) -> bool {
    let only_resumes = [AGAIN, run::AFTER_LIMIT, RECOVER_AGAIN];
    let said = j.s("followup").trim_start();
    !said.is_empty() && !["review", "quick"].contains(&j.s("kind")) && !only_resumes.iter().any(|r| said.starts_with(r))
}

/// 말 하나에 딸려 온 것. 그 말로 하는 차례에만 쓴다.
#[derive(Default)]
pub struct Once<'a> {
    /// 고른 AI
    pub want: Option<&'a str>,
    /// 고른 노력
    pub effort: Option<&'a str>,
    /// 고른 권한 단계
    pub level: Option<Level>,
    /// 사람이 아니라 맡긴 일이 시켰다
    pub by_job: bool,
}

impl Once<'_> {
    fn level(&self, s: &Store, j: &Row) -> Option<Level> {
        if self.by_job {
            return Some(round::narrow(s, j));
        }
        self.level
    }

    /// 일에 적을 AI 와 노력. AI 를 새로 골랐으면 앞의 AI 에 맞춘 노력은 비운다.
    fn picked(&self) -> Map<String, Value> {
        let who = self.want.map(|w| ("want".to_string(), json!(w)));
        let effort = (self.want.is_some() || self.effort.is_some()).then(|| ("effort".to_string(), json!(self.effort)));
        who.into_iter().chain(effort).collect()
    }

    /// 아직 끝나지 않은 일을 이 말이 바꿨다. 고른 것이 없으면 그 일이 하던 대로 둔다.
    pub fn change(&self, s: &Store, j: &Row) {
        if let Some(level) = self.level(s, j) {
            round::open(s, j.i("id"), Some(level));
        }
        let picked = self.picked();
        if !picked.is_empty() {
            s.update_job_quiet(j.i("id"), Value::Object(picked));
        }
    }
}

/// 끝난 일에 새로 한 말을 잇는다. 그사이 상태가 바뀌었으면 잇지 않고 false.
pub fn follow(app: &A, j: &Row, text: &str, once: &Once<'_>) -> bool {
    let s = &app.store;
    let mut f = once.picked();
    f.extend([("error".into(), Value::Null), ("finished".into(), Value::Null)]);
    let hit = {
        let _g = s.lock(); // 고른 단계가 적히기 전에 일이 시작되지 않게
        let level = once.level(s, j);
        let hit = s.requeue_followup(j, text, None, Value::Object(f));
        if hit {
            round::open(s, j.i("id"), level);
        }
        hit
    };
    desk(app).ring();
    hit
}

/// 하던 일을 잇기만 하는 말을 보탠다(고른 답, 올리기 허락). 도는 중이면 적어 두었다가 끝난 뒤에 잇는다.
pub fn say(app: &A, jid: i64, text: &str) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("이어서 시킬 말이 비어 있어요.".into());
    }
    let j = app.store.job(jid).ok_or("그 일을 찾지 못했어요.")?;
    match j.s("status") {
        "planning" | "queued" => {
            add_words(app, &j, text);
            app.store.note(jid, "시작하기 전에 받은 말을 함께 넣었어요.");
        }
        "running" => {
            let _g = app.store.lock();
            let mut words = waiting_words(app, jid);
            words.push(text.into());
            app.store.set(&later_key(jid), json!(words));
            app.store.note(jid, "지금 하는 것을 끝낸 뒤 이어서 할게요.");
        }
        // "B안으로 해 줘" 는 새로 시키는 말이 아니라 시안을 고른 말이다
        _ if crate::drafts::heard(app, jid, text).is_some() => {}
        _ => {
            if !app.store.requeue_followup(&j, text, None, json!({"error": null, "finished": null})) {
                return Err("그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.".into());
            }
            desk(app).ring();
        }
    }
    Ok(())
}

/// 끝났거나 멈춘 일이 하던 것을 단추 하나로 마저 한다. label 은 새 단계의 이름. 그사이 상태가 바뀌었으면 false.
pub fn carry_on(app: &A, j: &Row, text: &str, label: &str) -> bool {
    let hit = app.store.requeue_followup(j, text, Some(label), json!({"error": null, "finished": null}));
    if hit {
        desk(app).ring();
    }
    hit
}

/// 아직 시작하지 않은 일의 지시에 보탠다.
fn add_words(app: &A, j: &Row, text: &str) {
    let jid = j.i("id");
    if let Some(f) = j.os("followup") {
        app.store.update_job(jid, json!({"followup": format!("{f}\n\n{text}")}));
        return;
    }
    let body = j.os("body").unwrap_or(j.s("raw"));
    app.store.update_job(jid, json!({"body": format!("{body}{AMEND_HEAD}{text}")}));
    if j.s("kind") == "project" {
        missions::add_words(app, jid, &format!("{AMEND_HEAD}{text}"));
    }
}

/// 뒤에 온 말이 이 일을 바꿨다: 끝난 일이면 이어서 하고, 도는 중이면 멈추고 바뀐 요청으로 이어서 한다.
pub fn amend(app: &A, jid: i64, text: &str, once: &Once<'_>) -> Result<(), String> {
    let j = app.store.job(jid).ok_or("그 일을 찾지 못했어요.")?;
    if !["planning", "queued", "running"].contains(&j.s("status")) {
        return if follow(app, &j, text, once) { Ok(()) } else { Err("그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.".into()) };
    }
    once.change(&app.store, &j);
    if j.s("status") == "running" && desk(app).at(jid, |_| ()).is_some() {
        let key = format!("amend:{jid}");
        // 멈추는 사이에 또 바꾸면 두 말을 모두 전한다
        let before = Some(st(&app.store.get(&key)).to_string()).filter(|t| !t.is_empty()).map(|t| t + "\n\n").unwrap_or_default();
        app.store.set(&key, format!("{before}{}", text.trim()));
        desk(app).halt(jid, Halt::Amend);
        return Ok(());
    }
    say(app, jid, text)
}

/// 멈춰 세운 까닭대로 다시 줄에 세운다(자리를 비운 뒤 queue 가 부른다).
pub fn again(app: &A, jid: i64, halt: Option<Halt>) {
    let Some(j) = app.store.job(jid).filter(|j| j.s("status") != "done") else { return };
    let follow = match halt {
        Some(Halt::Amend) => {
            let key = format!("amend:{jid}");
            let text = st(&app.store.get(&key)).to_string();
            app.store.del(&key);
            Some(format!("{AMEND_FOLLOW}{text}"))
        }
        _ => j.os("followup").map(String::from).or_else(|| j.b("session_id").then(|| AGAIN.to_string())),
    };
    back(app, &j, follow, None);
}

/// 줄 맨 앞에 다시 세운다. 미션이면 프로젝트도 다시 도는 것으로.
fn back(app: &A, j: &Row, follow: Option<String>, plan: Option<Value>) {
    let top = app.store.one("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')", []).and_then(|r| r.of("m"));
    let mut f = json!({"status": "queued", "step": 1, "error": null, "finished": null, "followup": follow, "pos": top.unwrap_or(j.f("pos")) - 1.0});
    if let Some(p) = plan {
        f["plan"] = p;
    }
    app.store.update_job(j.i("id"), f);
    if let Some(text) = &follow {
        threads::again(&app.store, j, text, false);
    }
    if let Some(p) = j.oi("parent").filter(|p| *p > 0) {
        app.store.update_job(p, json!({"status": "running", "step": 2, "error": null, "finished": null}));
    }
    desk(app).ring();
}

/// 일이 끝난 자리에서: 도는 동안 받은 말을 잇고, 같은 스레드의 다음 일에 앞 결과를 물려준다.
pub fn hand_down(app: &A, jid: i64) {
    let Some(j) = app.store.job(jid) else { return };
    let words = waiting_words(app, jid);
    match j.s("status") {
        "done" if !words.is_empty() => {
            app.store.del(&later_key(jid));
            app.store.requeue_followup(&j, &words.join("\n\n"), None, Value::Null);
            return;
        }
        "canceled" => app.store.del(&later_key(jid)),
        "done" | "failed" => {}
        _ => return,
    }
    if j.b("parent") || !has_result(&j) {
        return;
    }
    let next = app.store.one(
        "SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND j.status='queued' AND j.id!=? \
         AND i.thread=(SELECT thread FROM thread_items WHERE kind='job' AND ref=?) ORDER BY j.pos LIMIT 1",
        [jid, jid],
    );
    if let Some(n) = next.map(|r| r.i("id")) {
        let key = format!("carry:{n}");
        if !truthy(&app.store.get(&key)) {
            app.store.set(&key, json!({"job": jid}));
        }
    }
}

/// 멈춘 일을 다시 한다. 하던 대화가 있으면 하던 데서.
pub fn retry(app: &A, jid: i64) -> Result<(), String> {
    const NO: &str = "멈춘 일만 다시 할 수 있어요.";
    let j = app.store.job(jid).ok_or("그 일을 찾지 못했어요.")?;
    if !["failed", "canceled"].contains(&j.s("status")) {
        return Err(NO.into());
    }
    if j.s("kind") == "project" && !has_result(&j) {
        return if missions::retry(app, jid) { Ok(()) } else { Err(NO.into()) };
    }
    let mut follow = j.b("session_id").then(|| AGAIN.to_string());
    let words = waiting_words(app, jid);
    if !words.is_empty() {
        app.store.del(&later_key(jid));
        follow = Some(format!("{}\n\n{}", follow.unwrap_or_else(|| AGAIN.into()), words.join("\n\n")));
    }
    back(app, &j, follow, None);
    Ok(())
}

// ---------------------------------------------------------------- 잠시 멈추기
/// 도는 일의 프로그램을 그 자리에 세운다. 도는 일이 아니면 false. 이미 세워 두었으면 시간만 늘린다.
pub fn freeze(app: &A, jid: i64) -> bool {
    let fresh = desk(app).at(jid, |s| {
        let still = s.paused.is_some() || (s.halt.is_none() && s.stop.freeze(true));
        still.then(|| s.paused.replace(now() + FREEZE_SEC).is_none())
    });
    if fresh == Some(Some(true)) {
        app.store.note(jid, "잠시 멈췄어요.");
    }
    fresh.flatten().is_some()
}

/// 세워 둔 프로그램을 다시 돌린다. 세워 두지 않았으면 false.
pub fn unfreeze(app: &A, jid: i64) -> bool {
    let hit = desk(app).at(jid, |s| {
        let was = s.paused.take().is_some();
        if was {
            s.stop.freeze(false);
            s.heard = now();
        }
        was
    });
    if hit == Some(true) {
        app.store.changed();
    }
    hit == Some(true)
}

// ---------------------------------------------------------------- AI·모델·노력 바꾸기
/// 화면에서 고른 것. 빈 글은 "자동".
#[derive(Default)]
pub struct Config {
    pub engine: String,
    pub model: String,
    pub effort: String,
    /// 바꾸고 바로 다시 한다
    pub rerun: bool,
}

/// 맡을 AI·모델·노력을 바꾼다. 도는 중이면 하던 단계를 멈추고 바뀐 것으로 잇는다. 안 되면 (코드, 까닭).
pub fn configure(app: &A, jid: i64, c: &Config) -> Result<(), (u16, String)> {
    let s = &app.store;
    let j = s.job(jid).ok_or((404, "그 일을 찾지 못했어요.".to_string()))?;
    let t = match missions::only_one(app, &j) {
        Some(t) => t,
        None => return Err((409, "미션으로 나뉜 일은 각 단계를 눌러 바꿔 주세요.".into())),
    };
    if t.s("status") == "done" && !c.rerun {
        return Err((409, "끝난 일은 다시 하기로만 바꿀 수 있어요.".into()));
    }
    if c.rerun && stopped::barred(s, &t) {
        return Err((409, "실행 상태를 확인하고 있어요. 가능한 경우에만 다시 시도 단추가 나타나요.".into()));
    }
    let c = &Config { model: whole(app, c), engine: c.engine.clone(), effort: c.effort.clone(), rerun: c.rerun };
    let want = named(app, c).map_err(|why| (400, why.to_string()))?;
    if want.is_some() {
        ready(app, c)?;
    }
    let id = t.i("id");
    s.update_job_quiet(id, json!({"want": want, "effort": if c.effort.is_empty() { Value::Null } else { json!(c.effort) }}));
    let running = t.s("status") == "running";
    let switch = running && differs(&t, c) && desk(app).halt(id, Halt::Switch);
    if c.rerun && ["failed", "canceled", "done"].contains(&t.s("status")) {
        rerun(app, &t, c);
    }
    let who = if c.engine.is_empty() { "자동".to_string() } else { engines::get(&c.engine).map(|e| e.label()).unwrap_or_default() };
    let model = if c.model.is_empty() { String::new() } else { models::label(&c.engine, &c.model) };
    let effort = models::effort_label(&c.effort);
    let effort = if effort.is_empty() { String::new() } else { format!("공들이는 정도 {effort}") };
    let label = [who, model, effort].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    let tail = match (switch, running) {
        (true, _) => ". 하던 단계를 멈추고 바뀐 설정으로 이어서 해요.",
        (_, true) => ". 지금 단계는 그대로 하고 다음에 시작할 때부터 써요.",
        _ => "",
    };
    s.note(id, &format!("설정을 바꿨어요: {label}{tail}"));
    if let Some(p) = t.oi("parent").filter(|p| *p > 0) {
        s.note(p, &format!("「{}」 설정 변경: {label}", t.s("title")));
    }
    desk(app).ring();
    Ok(())
}

/// 화면은 "이름-노력" 이 모델 하나인 AI(Gemini)를 이름으로 묶어 보이고 노력을 따로 고르게 한다. 고른 것을 진짜 모델 이름으로 바꾼다.
fn whole(app: &A, c: &Config) -> String {
    let known = engines::get(&c.engine).map(|e| e.models()).unwrap_or_default();
    if c.model.is_empty() || known.contains(&c.model) || engines::own(app, &c.engine).contains(&c.model) {
        return c.model.clone();
    }
    // 노력을 고르지 않았으면 넉넉한 쪽부터, 그 모델에 없는 노력이면 바로 아래 것부터
    let fits = |efforts: &[&str]| efforts.iter().map(|e| format!("{}-{e}", c.model)).find(|m| known.contains(m));
    let below: Vec<&str> = EFFORTS.iter().rev().skip_while(|e| **e != c.effort).copied().collect();
    fits(&below).or_else(|| fits(&["high", "medium", "low"])).unwrap_or_else(|| c.model.clone())
}

/// 고른 것을 jobs.want 의 글("claude:opus")로. AI 를 고르지 않았으면 None, 고를 수 없는 것이면 까닭.
fn named(app: &A, c: &Config) -> Result<Option<String>, &'static str> {
    if !c.effort.is_empty() && models::effort_label(&c.effort).is_empty() {
        return Err("공들이는 정도가 올바르지 않아요.");
    }
    if c.engine.is_empty() {
        return if c.model.is_empty() { Ok(None) } else { Err("모델을 고르려면 AI도 함께 골라 주세요.") };
    }
    let known = engines::get(&c.engine).ok_or("없는 AI예요.")?.models();
    if !c.model.is_empty() && !known.is_empty() && !known.contains(&c.model) && !engines::own(app, &c.engine).contains(&c.model) {
        return Err("그 모델은 지금 고를 수 없어요.");
    }
    Ok(Some(if c.model.is_empty() { c.engine.clone() } else { format!("{}:{}", c.engine, c.model) }))
}

/// 고른 AI 가 지금 일할 수 있나.
fn ready(app: &A, c: &Config) -> Result<(), (u16, String)> {
    let e = engines::get(&c.engine).filter(|e| e.available()).ok_or((409, "이 AI 는 지금 쓸 수 없어요. 설정 > AI 에서 확인해 주세요.".to_string()))?;
    match rests(app, c) {
        None => Ok(()),
        Some(until) => Err((409, format!("{} 사용량을 다 써서 {}까지 쉬어요. 그 전에는 다른 AI 가 맡아요.", ga(&e.label()), engines::when_ko(until)))),
    }
}

/// 보낼 때 고른 {engine, model, effort} → (맡을 AI 의 글, 노력). 고르지 않은 칸은 None. engine 에 "claude:opus" 처럼 모델이 붙어 있어도 된다.
pub fn picked(app: &A, d: &Value) -> Result<(Option<String>, Option<String>), Bad> {
    let word = |k: &str| st(&d[k]).trim().to_string();
    let (engine, own) = word("engine").split_once(':').map(|(e, m)| (e.to_string(), m.to_string())).unwrap_or((word("engine"), word("model")));
    let mut c = Config { engine, model: own, effort: word("effort").to_lowercase(), rerun: false };
    c.model = whole(app, &c);
    let want = named(app, &c).map_err(|why| Bad::new(400, format!("{why} 다시 골라 주세요.")))?;
    Ok((want, Some(c.effort).filter(|e| !e.is_empty())))
}

/// 고른 AI 나 그 모델이 한도로 쉬는 중이면 풀리는 때.
fn rests(app: &A, c: &Config) -> Option<f64> {
    let model = c.model.to_lowercase();
    let models = engines::resting_models(app, &c.engine).into_iter().filter(|(m, _)| model.contains(&m.to_lowercase()));
    models.map(|(_, until)| until).chain(engines::resting(app, &c.engine)).reduce(f64::max)
}

/// 도는 일을 멈추고 다시 불러야 할 만큼 바뀌었나. 자동으로 돌리거나 지금과 같으면 그대로 둔다.
fn differs(j: &Row, c: &Config) -> bool {
    let pick = j.v("pick");
    let engine = j.os("engine").unwrap_or(st(&pick["engine"]));
    let model = j.os("model").unwrap_or(st(&pick["model"]));
    (!c.engine.is_empty() && c.engine != engine)
        || (!c.model.is_empty() && !c.model.eq_ignore_ascii_case(model))
        || (!c.effort.is_empty() && c.effort != st(&pick["effort"]))
}

fn rerun(app: &A, j: &Row, c: &Config) {
    if j.s("status") == "done" {
        app.store.mark_job(j.i("id"), "redo", None);
        let plan = app.store.append_followup_plan(j, REDO, Some("바뀐 설정으로 다시 마무리"), &[]);
        return back(app, j, Some(REDO.into()), Some(plan));
    }
    let same = c.engine.is_empty() || c.engine == j.s("engine");
    back(app, j, (same && j.b("session_id")).then(|| AGAIN.to_string()), None);
}

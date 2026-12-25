//! AI 를 한 번 부른다: 단계를 켜고, 글을 짜고, 도는 동안 오는 것을 저장소에 적고, 끝을 돌려준다(server/worker.py 의 _run_one 가운데).
use super::choose::Choice;
use super::desk::desk;
use super::prompt::{self, Setup};
use super::{early, folders, handoff, quick, steps, trial};
use crate::app::A;
use crate::engines::{limit_notice, Event, Fail, Outcome, Req, Role, Tools};
use crate::hands::{self, Hand};
use crate::permissions::caged;
use crate::store::{Row, ToolStart};
use crate::term::output;
use crate::util::*;
use crate::{conf, extend, ship, site, usage};
use regex::Regex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

/// 넘길 AI 가 있는 AI 는 도구도 안 쓰며 이만큼(초) 조용하면 끊고 넘긴다
const MUTE_SEC: f64 = 300.0;
const FINISH_ASK: &str = "방금 멈췄다. 맡은 일이 아직 남았으면 끝까지 하고, 다 했으면 지시문에 적힌 끝맺는 형식(요약: / 파일:)으로 답을 마쳐라. 하지 못한 것이 있으면 무엇을 왜 못 했는지 요약에 적는다.";
static SUMMARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*요약\s*[:：]").unwrap());

/// 앞서 하다 멈춘 AI.
pub struct Before {
    pub label: String,
    pub fail: Fail,
    /// "한도에 닿아" 같은 까닭
    pub why: &'static str,
}

/// 한 번 부른 끝.
pub struct Took {
    pub out: Outcome,
    pub began: f64,
    pub resumed: bool,
    /// 말을 하거나 도구를 쓰기 시작했나
    pub acted: bool,
    /// 다시 물어도 답이 없었다
    pub mute: bool,
    /// 소식이 없어 끊었으면 기다린 분
    pub silent: Option<i64>,
    pub limit: Duration,
    /// 요약 끝에 붙일 말(직접 돌려 본 검토의 판정)
    pub stamp: &'static str,
    /// 도는 동안 마지막에 한 말
    said: String,
}

impl Took {
    /// 남겨 둘 글: 끝 글, 없으면 도는 동안 마지막에 한 말. "한도에 닿았다" 는 안내는 한 일이 아니므로 뺀다.
    pub fn words(&self) -> &str {
        let said = [self.out.text.as_str(), &self.said];
        said.into_iter().find(|t| !t.trim().is_empty() && !limit_notice(t)).unwrap_or("")
    }
}

/// more 는 이 AI 가 안 될 때 넘길 AI 가 있나.
pub fn take(app: &A, j: &Row, c: &Choice, before: Option<&Before>, more: bool) -> Took {
    let resume = resumes(j, c, before);
    let kept = early::kept(j).filter(|_| resume);
    let fresh = resume && kept.is_none() && j.s("kind") != "review" && handoff::should_split(app, j);
    let resume = resume && !fresh;
    let plan = steps::open(app, j, resume, &c.pick);
    let active = &plan[steps::base(&plan)..];
    let began = now();
    ship::began(app, j);
    app.store.update_job(
        j.i("id"),
        json!({"status": "running", "step": 2, "plan": plan, "started": began, "error": null, "engine": c.pick.engine, "model": or_null(&c.pick.model)}),
    );
    // 자리부터 낸다: 지시문에 그 자리가 적힌다
    let seat = trial::seat(app, j, c);
    let cwd = match &seat {
        Some(at) => at.clone(),
        None if j.s("kind") == "review" => conf::work_dir(),
        None => site::enter(app, j, folders::home_of(app, j)),
    };
    let was = before.map(|b| b.label.as_str());
    let setup = Setup { resume, fresh, active, before: was, engine: &c.pick.engine, label: &c.pick.label, model: &c.pick.model, trial: seat.as_deref() };
    let mut texts = prompt::build(app, j, &setup);
    let (gear, told) = extend::for_job(app, j, c.engine.as_ref(), &cwd);
    texts.prompt += &told;
    let hand = seat.is_none().then(|| hands::of(app, j, c.engine.kind())).flatten();
    texts.system += &hands::note(app, j, hand);
    let call = Call { app, j, c, system: texts.system, cwd, only: seat.map(|at| vec![at]), gear, hand, more, limit: time_limit(j), began };
    if let Some(text) = kept {
        app.store.note_quiet(j.i("id"), "나와 있던 결과는 그대로 두고, 마지막 확인부터 이어서 해요.");
        let mut took = call.kept(text, j.of("started").unwrap_or(began));
        trial::pass(&call, &mut took);
        return took;
    }
    early::clear(&app.store, j.i("id"));
    let session = j.os("session_id").filter(|_| resume).map(String::from);
    let mut took = call.go(texts.prompt, session, if resume { "followup" } else { "work" });
    took.resumed = resume;
    if resume && !took.acted && took.out.fail == Some(Fail::Other) {
        // 하던 대화가 이 PC 에 남아 있지 않다(오래되면 AI 앱이 지운다)
        app.store.update_job_quiet(j.i("id"), json!({"session_id": null}));
        app.store.note_quiet(j.i("id"), "하던 대화를 다시 열지 못해, 앞 결과를 들고 새 대화로 이어서 해요.");
        if let Some(j) = app.store.job(j.i("id")).filter(|j| j.s("status") == "running") {
            return take(app, &j, c, before, more);
        }
    }
    call.ask_to_finish(&mut took);
    trial::pass(&call, &mut took);
    took
}

fn or_null(s: &str) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        json!(s)
    }
}

/// 하던 대화를 그대로 이을 수 있나: 같은 AI 의 같은 모델이고, 끊긴 대화가 아닐 때.
fn resumes(j: &Row, c: &Choice, before: Option<&Before>) -> bool {
    let same_model = c.pick.model.is_empty() || j.os("model").is_none_or(|m| m.eq_ignore_ascii_case(&c.pick.model));
    j.b("followup") && j.b("session_id") && j.s("engine") == c.pick.engine && before.is_none() && same_model && !handoff::dead(j.i("id"), j.s("session_id"))
}

fn time_limit(j: &Row) -> Duration {
    let t = &conf::get()["timeouts"];
    let sec = if j.s("kind") == "quick" { num(&t["quick"]).max(num(&t["talk"])) } else { num(&t["work"]) };
    Duration::from_secs_f64(if sec > 0.0 { sec } else { 10800.0 })
}

pub struct Call<'a> {
    pub app: &'a A,
    pub j: &'a Row,
    pub c: &'a Choice,
    system: String,
    pub cwd: PathBuf,
    /// 직접 돌려 보는 검토가 쓸 수 있는 자리
    only: Option<Vec<PathBuf>>,
    gear: extend::Gear,
    hand: Option<Hand>,
    more: bool,
    limit: Duration,
    began: f64,
}

impl Call<'_> {
    pub fn go(&self, prompt: String, session: Option<String>, kind: &str) -> Took {
        let (app, j, c) = (self.app, self.j, self.c);
        let jid = j.i("id");
        let review = j.s("kind") == "review";
        let quick = j.s("kind") == "quick";
        let stop = desk(app).begin(jid, &c.pick.engine, self.patience());
        let req = Req {
            system: self.system.clone(),
            model: c.pick.model.clone(),
            effort: c.pick.effort.clone(),
            cwd: self.cwd.clone(),
            // 이 일이 AI 를 부른 적이 없는데 이을 대화가 있으면 밖에서 가져온 것이다. 그 대화에는 아무것도 더하지 않는다
            fork: session.is_some() && app.store.n("SELECT COUNT(*) FROM runs WHERE job_id=?", [jid]) == 0,
            resume: session,
            tools: if review && self.only.is_none() { Tools::Read } else { Tools::All },
            only: self.only.clone(),
            limit: self.limit,
            job: Some(jid),
            env: self.env(),
            stream: review || quick,
            light: quick,
            gear: self.gear.clone(),
            hand: self.hand,
            ..Req::new(Role::Work, prompt)
        };
        let started = now();
        let mut ear = Ear { app, j, c, acted: false, gemini: 0, said: String::new() };
        output::begin(app, jid, &c.pick.label);
        let inside = self.only.as_ref().map(|_| caged::enter(app, jid));
        let mut out = c.engine.run(app, &req, &mut |ev| ear.hear(ev), &stop);
        drop(inside);
        output::end(app, jid, &out);
        app.store.tool_close_all(jid, "실행이 끝나 결과를 받지 못했어요.");
        let silent = desk(app).at(jid, |s| s.silent).flatten();
        if silent.is_some() {
            out.fail = Some(Fail::Down);
        }
        let out = out.check(c.engine.as_ref());
        let silent = silent.filter(|_| !out.is_cut());
        self.record(kind, started, &out, ear.gemini);
        Took { out, began: self.began, resumed: false, acted: ear.acted, mute: false, silent, limit: self.limit, stamp: "", said: ear.said }
    }

    /// 앞서 끝난 차례의 글을 그대로 들고 온다.
    fn kept(&self, text: String, began: f64) -> Took {
        let out = Outcome { text, ..Outcome::default() };
        Took { out, began, resumed: true, acted: true, mute: false, silent: None, limit: self.limit, stamp: "", said: String::new() }
    }

    /// 검토에는 열쇠를 주지 않는다. 읽기만 하는 검토에는 아무것도 주지 않는다.
    fn env(&self) -> Vec<(String, String)> {
        let (app, j) = (self.app, self.j);
        match (j.s("kind") == "review", &self.only) {
            (false, _) => {
                [crate::project::env(app, j), crate::keybox::env(app, j.i("id")), crate::ports::env(j.i("id")), crate::toolkit::env(j.i("id"))].concat()
            }
            (true, Some(_)) => trial::env(app, j),
            (true, None) => vec![],
        }
    }

    /// 소식 없이 기다려 줄 시간(초): 도구가 도는 동안과 아닌 동안.
    fn patience(&self) -> (f64, f64) {
        let idle = int(&conf::get()["idle_min"]);
        let long = std::env::var("PLOP_IDLE_SEC").ok().and_then(|s| s.parse().ok()).unwrap_or((if idle > 0 { idle.max(3) } else { 15 }) as f64 * 60.0);
        (long, if self.more && self.c.engine.kind() != "claude_code" { long.min(MUTE_SEC) } else { long })
    }

    fn record(&self, kind: &str, started: f64, out: &Outcome, gemini: i64) {
        let mut u = out.spent(started);
        u["gemini"] = json!(gemini);
        let model = out.model.as_deref().unwrap_or(&self.c.pick.model);
        self.app.store.add_run(Some(self.j.i("id")), kind, started, &u, Some(&self.c.pick.engine), Some(model));
    }

    /// 끝맺는 말(요약:) 없이 멈춘 AI 에게 같은 대화에서 한 번만 더 묻는다. Claude Code 는 스스로 끝맺어 묻지 않는다.
    fn ask_to_finish(&self, took: &mut Took) {
        let (app, jid) = (self.app, self.j.i("id"));
        let asks = took.out.ok() && self.j.s("kind") != "quick" && self.c.engine.kind() != "claude_code" && !SUMMARY.is_match(&took.out.text);
        let session = app.store.job(jid).and_then(|j| j.os("session_id").map(String::from));
        if !asks || session.is_none() || desk(app).halted(jid).is_some() {
            return;
        }
        app.store.note_quiet(jid, &format!("{} 끝맺는 말 없이 멈춰서 한 번 더 물었어요.", tie(&self.c.pick.label, "이", "가")));
        let again = self.go(FINISH_ASK.into(), session, "followup");
        if again.out.ok() && !again.out.text.trim().is_empty() {
            let text = format!("{}\n\n{}", took.out.text, again.out.text).trim().to_string();
            took.out = Outcome { text, ..again.out };
        } else {
            // 다시 물어도 답이 없으면 끝난 것으로 적지 않는다
            let known = matches!(again.out.fail, Some(Fail::Limit | Fail::Login | Fail::Down | Fail::Stopped));
            let fail = if known { again.out.fail } else { Some(Fail::Down) };
            took.mute = !known;
            took.out = Outcome { text: std::mem::take(&mut took.out.text), fail, ..again.out };
        }
        took.silent = again.silent;
    }
}

/// 도는 동안 오는 것을 저장소에 적는다.
struct Ear<'a> {
    app: &'a A,
    j: &'a Row,
    c: &'a Choice,
    acted: bool,
    gemini: i64,
    /// 가벼운 부탁의 답이 늘어나는 글
    said: String,
}

impl Ear<'_> {
    fn hear(&mut self, ev: Event) {
        let (s, jid) = (&self.app.store, self.j.i("id"));
        let d = desk(self.app);
        d.at(jid, |seat| seat.heard = now());
        output::hear(self.app, jid, &ev);
        self.acted |= matches!(ev, Event::Delta(_) | Event::Text(_) | Event::Tool { .. } | Event::ToolEnd { .. });
        match ev {
            Event::Session(id) => s.update_job_quiet(jid, json!({"session_id": id})),
            Event::Text(t) => {
                steps::heard(self.app, jid, &t);
                self.said = t;
                quick::saying(self.app, self.j, &self.said);
            }
            Event::Delta(t) => {
                self.said += &t;
                quick::saying(self.app, self.j, &self.said);
            }
            Event::Gap => self.said.clear(),
            Event::Tool { id, name, input } => {
                self.gemini += name.to_lowercase().contains("gemini") as i64;
                s.tool_start(ToolStart { job: Some(jid), engine: &self.c.pick.engine, model: &self.c.pick.model, tool: &name, call_id: &id }, &input);
                d.at(jid, |seat| seat.tools.insert(id));
            }
            Event::ToolEnd { id, ok, text } => {
                s.tool_end(Some(jid), &id, ok, &text);
                d.at(jid, |seat| seat.tools.remove(&id));
            }
            Event::Limit(v) => usage::heard(self.app, &self.c.pick.engine, &v),
            Event::Model(m) => self.model(&m),
            Event::Beat => {}
        }
    }

    /// 부른 것과 다른 모델이 쓰였으면 일에 그대로 적는다. Claude Code 는 줄인 이름(opus)으로 부르고 긴 이름을 알려 주므로 그대로 둔다.
    fn model(&self, model: &str) {
        if self.c.engine.kind() == "claude_code" && !self.c.pick.model.is_empty() {
            return;
        }
        let s = &self.app.store;
        let _g = s.lock();
        let Some(j) = s.job(self.j.i("id")).filter(|j| j.s("status") == "running") else { return };
        let mut pick = j.v("pick").clone();
        let label = crate::models::label(&self.c.pick.engine, model);
        if !pick.is_object() || pick["model_label"] == json!(label) {
            return;
        }
        pick["model"] = json!(model);
        pick["model_label"] = json!(label);
        let mut plan = crate::store::plan_of(&j);
        let at = steps::base(&plan);
        for p in plan[at..].iter_mut().filter(|p| p["s"] != "d") {
            steps::stamp(p, &pick);
        }
        s.update_job_quiet(j.i("id"), json!({"pick": pick, "plan": plan}));
    }
}

//! 이미 있는 일에 말을 보태거나 다시 시킨다: 이어서 시키기, 바뀐 요청, 다시 하기, AI·모델·노력 바꾸기
//! (server/worker.py 의 _amend·configure_job·_requeue_*, server/jobctl.py 의 put_words).
use super::chosen::Chosen;
use super::desk::{desk, Halt};
use super::{ga, has_result, hold, missions, run};
use crate::app::A;
use crate::permissions::{levels::Level, round};
use crate::store::{Row, Store, RECOVER_AGAIN};
use crate::threads::{self, stopped};
use crate::util::*;
use crate::{drafts, engines, lastask, models};
use serde_json::{json, Value};

pub const AMEND_HEAD: &str = "\n\n[뒤에 들어온 요청으로 바뀐 점 - 앞의 지시와 다르면 이것을 따른다]\n";
const CHANGED: &str = "[바뀐 요청]\n";
const AMEND_FOLLOW: &str = "뒤에 들어온 요청이 이 일을 바꿨다. 이미 한 것은 살리되, 아래에 맞게 결과를 고쳐서 끝까지 해 줘. 끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약에 무엇이 바뀌었는지 한마디 적는다.\n\n[바뀐 요청]\n";
pub const AGAIN: &str = "멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘.";
pub const REDO: &str = "바뀐 모델과 노력으로 앞서 나온 결과를 다시 확인하고 더 완성도 있게 마무리해 줘.";

/// 일이 도는 동안 받은 말. 다시 켜도 남게 kv 에 둔다.
fn later_key(jid: i64) -> String {
    format!("later:{jid}")
}

fn waiting_words(app: &A, jid: i64) -> Vec<String> {
    app.store.get(&later_key(jid)).as_array().into_iter().flatten().map(|v| st(v).to_string()).filter(|s| !s.is_empty()).collect()
}

/// 새로 시킨 말 없이 끊긴 것을 잇기만 하나.
pub fn only_goes_on(j: &Row) -> bool {
    let said = j.s("followup").trim_start();
    [AGAIN, run::AFTER_LIMIT, RECOVER_AGAIN].iter().any(|r| said.starts_with(r))
}

/// 다른 AI 의 지적이나 합치다 막힌 것처럼 plop 이 스스로 이어 시킨 말인가.
pub fn is_auto(said: &str) -> bool {
    missions::is_fix(said) || said.starts_with("[각자 자리]") || lastask::granted(said)
}

/// 이번 차례에 사용자가 보탠 말. plop 이 스스로 적은 말뿐이면 None.
pub fn new_words(j: &Row) -> Option<String> {
    let said = j.s("followup").trim();
    let more = [AGAIN, run::AFTER_LIMIT, RECOVER_AGAIN].iter().find_map(|r| said.strip_prefix(r)).unwrap_or(said).trim();
    let own = more.is_empty() || more.starts_with(REDO) || is_auto(more);
    (!own).then(|| more.split_once(CHANGED).map_or(more, |x| x.1).trim().to_string())
}

/// 이어 시킨 말로 일의 이름이 바뀔 수 있나.
pub fn renames(j: &Row) -> bool {
    j.b("followup") && !["review", "quick"].contains(&j.s("kind")) && !only_goes_on(j) && !is_auto(j.s("followup"))
}

/// 말 하나에 딸려 온 것. 그 말로 하는 차례에만 쓴다.
#[derive(Default)]
pub struct Once<'a> {
    /// 고른 AI("claude" 또는 "claude:opus")와 노력
    pub want: Option<&'a str>,
    pub effort: Option<&'a str>,
    /// 고른 권한 단계
    pub level: Option<Level>,
    /// 사람이 아니라 맡긴 일이 시켰다
    pub by_job: bool,
    /// 무엇에 대한 말인지. AI 에게 줄 글의 맨 앞에만 붙고, 화면에 보일 말에는 없다
    pub lead: &'a str,
}

impl Once<'_> {
    fn level(&self, s: &Store, j: &Row) -> Option<Level> {
        if self.by_job {
            return Some(round::narrow(s, j));
        }
        self.level
    }

    /// 아직 끝나지 않은 일을 이 말이 바꿨다. 고른 것이 없으면 그 일이 하던 대로 둔다.
    pub fn change(&self, s: &Store, j: &Row) {
        if let Some(level) = self.level(s, j) {
            round::open(s, j.i("id"), Some(level));
        }
        s.update_job_quiet(j.i("id"), self.picks());
    }

    /// 고른 AI 와 노력을 적을 칸. 노력만 골랐으면 맡던 AI 는 그대로 두고, AI 를 새로 골랐으면 앞 AI 에 맞춘 노력은 지운다.
    fn picks(&self) -> Value {
        match (self.want, self.effort) {
            (Some(who), effort) => json!({"want": who, "effort": effort}),
            (None, Some(effort)) => json!({"effort": effort}),
            (None, None) => json!({}),
        }
    }
}

/// 끝난 일에 새로 한 말을 잇는다. 그사이 상태가 바뀌었으면 잇지 않고 false.
pub fn follow(app: &A, j: &Row, text: &str, once: &Once<'_>) -> bool {
    let s = &app.store;
    lastask::heard(s, j, text);
    let mut f = once.picks();
    (f["error"], f["finished"]) = (Value::Null, Value::Null);
    let hit = {
        let _g = s.lock(); // 고른 단계가 적히기 전에 일이 시작되지 않게
        let level = once.level(s, j);
        let hit = s.requeue_followup(j, text, None, f);
        if hit {
            drafts::told(s, j, text);
            round::open(s, j.i("id"), level);
            if !once.lead.is_empty() {
                s.update_job_quiet(j.i("id"), json!({"followup": format!("{}{text}", once.lead)}));
            }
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
        _ if drafts::heard(app, jid, text).is_some() => {}
        _ => {
            lastask::heard(&app.store, &j, text);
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
    // 두 번 누른 것: 앞의 것이 아직 줄에 있으면 상태가 그대로라 같은 단계가 또 붙는다
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return false;
    }
    lastask::heard(&app.store, j, text);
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
        let words = format!("{f}\n\n{text}");
        lastask::heard(&app.store, j, &words);
        app.store.update_job(jid, json!({"followup": words}));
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
    drafts::told(&app.store, &j, text);
    if j.s("status") == "running" && desk(app).at(jid, |_| ()).is_some() {
        let key = format!("amend:{jid}");
        // 멈추는 사이에 또 바꾸면 두 말을 모두 전한다
        let before = Some(st(&app.store.get(&key)).to_string()).filter(|t| !t.is_empty()).map(|t| t + "\n\n").unwrap_or_default();
        app.store.set(&key, format!("{before}{}", text.trim()));
        app.store.update_job_quiet(jid, json!({"hold": null})); // 막 멈춘 일이면 멈추지 말고 그 말대로 이어 한다
        desk(app).halt(jid, Halt::Amend);
        return Ok(());
    }
    if j.s("status") == "running" {
        say(app, jid, text)?;
        super::before::go(&app.store, jid);
        return Ok(());
    }
    let said = put_words(app, &j, text.trim());
    app.store.note(jid, said);
    super::before::go(&app.store, jid);
    Ok(())
}

/// 시작 전이거나 멈춰 둔 일에 바뀐 말을 넣는다. 사용자가 멈춰 둔 일이면 그 말대로 바로 이어 한다. 돌려주는 것은 알릴 말.
pub fn put_words(app: &A, j: &Row, text: &str) -> &'static str {
    let fresh = j.s("status") == "planning" || !j.b("session_id");
    if fresh {
        add_words(app, j, text);
    } else {
        // 하던 대화가 있는 일은 처음 지시를 다시 읽지 않는다. 앞서 바뀐 말이 있으면 함께 전한다
        let was = j.os("followup").filter(|f| *f != AGAIN).map(|f| f.split_once(CHANGED).map_or(f, |x| x.1));
        let words = was.map(|w| format!("{w}\n\n{text}")).unwrap_or_else(|| text.into());
        let words = format!("{AMEND_FOLLOW}{words}");
        lastask::heard(&app.store, j, &words);
        app.store.update_job_quiet(j.i("id"), json!({"followup": words}));
    }
    match (hold::yours(j), fresh) {
        (true, _) => {
            hold::resume(app, j);
            "말씀하신 대로 이어서 할게요."
        }
        (_, true) => "시작 전이라 지시에 바로 넣었어요.",
        _ => "이어 할 때 바뀐 말대로 할게요.",
    }
}

/// 다시 줄에 설 때 할 말: 하려던 말이 있으면 그것, 하던 대화가 있으면 하던 데서.
pub fn next_words(j: &Row) -> Option<String> {
    j.os("followup").map(String::from).or_else(|| j.b("session_id").then(|| AGAIN.to_string()))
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
        _ => next_words(&j),
    };
    back(app, &j, follow, None);
}

/// 줄 맨 앞에 다시 세운다. 미션이면 프로젝트도 다시 도는 것으로.
fn back(app: &A, j: &Row, follow: Option<String>, plan: Option<Value>) {
    lastask::heard(&app.store, j, follow.as_deref().unwrap_or(""));
    let mut f = json!({"status": "queued", "step": 1, "error": null, "finished": null, "followup": follow, "pos": app.store.top_pos(j)});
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
            let words = words.join("\n\n");
            lastask::heard(&app.store, &j, &words);
            if app.store.requeue_followup(&j, &words, None, Value::Null) {
                drafts::told(&app.store, &j, &words);
            }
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

// ---------------------------------------------------------------- AI·모델·노력 바꾸기
/// 맡을 AI·모델·노력을 바꾼다({engine, model, effort, rerun}). rerun 이면 바꾸고 바로 다시 한다. 도는 중이면 하던 단계를 멈추고 바뀐 것으로 잇는다. 안 되면 (코드, 까닭).
pub fn configure(app: &A, jid: i64, asked: &Value) -> Result<(), (u16, String)> {
    let (s, again) = (&app.store, truthy(&asked["rerun"]));
    let j = s.job(jid).ok_or((404, "그 일을 찾지 못했어요.".to_string()))?;
    let t = match missions::only_one(app, &j) {
        Some(t) => t,
        None => return Err((409, "미션으로 나뉜 일은 각 단계를 눌러 바꿔 주세요.".into())),
    };
    if t.s("status") == "done" && !again {
        return Err((409, "끝난 일은 다시 하기로만 바꿀 수 있어요.".into()));
    }
    if again && stopped::barred(s, &t) {
        return Err((409, "실행 상태를 확인하고 있어요. 가능한 경우에만 다시 시도 단추가 나타나요.".into()));
    }
    let c = &Chosen::read(app, asked).map_err(|why| (400, why.to_string()))?;
    can_take(app, c)?;
    let id = t.i("id");
    s.update_job_quiet(id, json!({"want": c.want(), "effort": c.effort()}));
    let running = t.s("status") == "running";
    let switch = running && differs(&t, c) && desk(app).halt(id, Halt::Switch);
    if again && ["failed", "canceled", "done"].contains(&t.s("status")) {
        rerun(app, &t, c);
    }
    let who = if c.engine.is_empty() { "자동".to_string() } else { engines::get(&c.engine).map(|e| e.label()).unwrap_or_default() };
    let model = if c.model.is_empty() { String::new() } else { models::label(&c.engine, &c.model) };
    let effort = models::effort_label(&c.effort);
    let effort = if effort.is_empty() { String::new() } else { format!("노력 {effort}") };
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

/// 고른 AI 가 지금 맡을 수 있나. 못 하면 까닭.
fn can_take(app: &A, c: &Chosen) -> Result<(), (u16, String)> {
    let Some(e) = engines::get(&c.engine) else { return Ok(()) };
    if !e.available() {
        return Err((409, "이 AI 는 지금 쓸 수 없어요. 설정 > AI 에서 확인해 주세요.".into()));
    }
    match rests(app, c) {
        Some(until) => Err((409, format!("{} 사용량을 모두 써서 {}까지 쓸 수 없어요. 그때까지는 다른 AI가 맡아요.", ga(&e.label()), engines::when_ko(until)))),
        None => Ok(()),
    }
}

/// 고른 AI 나 그 모델이 한도로 쉬는 중이면 풀리는 때.
fn rests(app: &A, c: &Chosen) -> Option<f64> {
    let model = c.model.to_lowercase();
    let models = engines::resting_models(app, &c.engine).into_iter().filter(|(m, _)| model.contains(&m.to_lowercase()));
    models.map(|(_, until)| until).chain(engines::resting(app, &c.engine)).reduce(f64::max)
}

/// 도는 일을 멈추고 다시 불러야 할 만큼 바뀌었나. 자동으로 돌리거나 지금과 같으면 그대로 둔다.
fn differs(j: &Row, c: &Chosen) -> bool {
    let pick = j.v("pick");
    let engine = j.os("engine").unwrap_or(st(&pick["engine"]));
    let model = j.os("model").unwrap_or(st(&pick["model"]));
    (!c.engine.is_empty() && c.engine != engine)
        || (!c.model.is_empty() && !c.model.eq_ignore_ascii_case(model))
        || (!c.effort.is_empty() && c.effort != st(&pick["effort"]))
}

fn rerun(app: &A, j: &Row, c: &Chosen) {
    if j.s("status") == "done" {
        app.store.mark_job(j.i("id"), "redo", None);
        let plan = app.store.append_followup_plan(j, REDO, Some("바뀐 설정으로 다시 마무리"), &[]);
        return back(app, j, Some(REDO.into()), Some(plan));
    }
    let same = c.engine.is_empty() || c.engine == j.s("engine");
    back(app, j, (same && j.b("session_id")).then(|| AGAIN.to_string()), None);
}

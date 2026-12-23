//! 말로 기능 붙이기(server/addonplan.py). 바라는 것을 한 번 말하면 AI 가 기능 하나로 짜서 제안 한 장으로 보이고,
//! 사람은 붙이기, 다르게 말하기, 그만두기만 고른다. 붙이기 전에는 아무것도 생기지 않는다.
//!
//! 짠 결과(fit): addon(명령 없이 된다), same(이미 있는 것과 같다), mac(명령을 만들어야 한다 → 보통 일로 맡긴다), not(기능이 아니다)
mod heard;
mod shape;
use super::{book, desk, run, when};
use crate::prelude::*;
use crate::talk::{self, Line};
use crate::threads::{self, inbox, page};
use shape::{quoted, BUILD};
use std::collections::HashMap;
use std::time::Duration;

pub use heard::heard;

/// 붙일지 답을 기다리는 제안이 든 스레드(알림함이 내 차례를 고를 때 함께 본다).
pub const THREADS: &str = "SELECT thread FROM addon_plans WHERE state='draft' AND thread IS NOT NULL";
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS addon_plans(
  id TEXT PRIMARY KEY, state TEXT, text TEXT, changes TEXT, src TEXT, thread INTEGER, plan TEXT, view TEXT,
  addon TEXT, job INTEGER, error TEXT, at REAL, updated REAL);
CREATE INDEX IF NOT EXISTS addon_plans_thread ON addon_plans(thread, state);
";
const KEEP: f64 = 14.0 * 86400.0;
const TEXT: usize = 1500;
const LIMIT: Duration = Duration::from_secs(300);
const GONE: &str = "그 안은 없어요. 다시 말해 주세요.";

pub fn tables(s: &Store) {
    s.script(SCHEMA);
}

/// 제안 하나.
#[derive(Clone, Default)]
pub struct Plan {
    pub id: String,
    /// thinking, draft, failed, attached, sent(일로 맡김), dropped
    pub state: String,
    /// 처음 한 말과, 다르게 해 달라고 한 말들
    pub text: String,
    pub changes: Vec<String>,
    /// app(설정 화면) 또는 talk(대화)
    pub src: String,
    pub thread: Option<i64>,
    pub plan: Value,
    pub view: Value,
    pub addon: Option<String>,
    pub job: Option<i64>,
    pub error: Option<String>,
    pub at: f64,
    pub updated: f64,
}

/// AI 에게 묻는 길. 시험에서는 정해 둔 답을 준다.
type Ask<'a> = &'a dyn Fn(&str) -> Result<String, String>;

fn read(r: &Row) -> Plan {
    let text = |k: &str| r.os(k).map(String::from);
    Plan {
        id: r.s("id").into(),
        state: r.s("state").into(),
        text: r.s("text").into(),
        changes: r.json("changes").as_array().into_iter().flatten().map(|c| st(c).to_string()).collect(),
        src: r.s("src").into(),
        thread: r.oi("thread"),
        plan: r.json("plan"),
        view: r.json("view"),
        addon: text("addon"),
        job: r.oi("job"),
        error: text("error"),
        at: r.f("at"),
        updated: r.f("updated"),
    }
}

pub fn get(s: &Store, id: &str) -> Option<Plan> {
    s.one("SELECT * FROM addon_plans WHERE id=?", [id]).map(|r| read(&r))
}

pub fn list(s: &Store) -> Vec<Plan> {
    s.q("SELECT * FROM addon_plans WHERE updated>? ORDER BY updated DESC LIMIT 40", [now() - KEEP]).iter().map(read).collect()
}

fn save(s: &Store, p: &mut Plan) {
    p.updated = now();
    s.x(
        "INSERT OR REPLACE INTO addon_plans(id,state,text,changes,src,thread,plan,view,addon,job,error,at,updated) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        rusqlite::params![
            p.id,
            p.state,
            p.text,
            json!(p.changes).to_string(),
            p.src,
            p.thread,
            p.plan.to_string(),
            p.view.to_string(),
            p.addon,
            p.job,
            p.error,
            p.at,
            p.updated
        ],
    );
    s.changed();
}

/// 이 스레드에서 붙일지 기다리는 제안.
fn waiting(s: &Store, thread: i64) -> Option<Plan> {
    s.one("SELECT * FROM addon_plans WHERE thread=? AND state='draft' ORDER BY updated DESC LIMIT 1", [thread]).map(|r| read(&r))
}

/// 스레드마다 내 차례 카드.
pub fn needs(s: &Store, threads: &[i64]) -> HashMap<i64, Value> {
    let rows = page::select(s, "SELECT * FROM addon_plans WHERE state='draft' AND thread IN ({ids}) ORDER BY updated", threads);
    rows.iter().map(|r| (r.i("thread"), read(r).need())).collect()
}

/// 켜질 때: 짜다가 꺼진 제안은 다시 말해 달라고 알린다.
pub fn recover(app: &A) {
    let s = &app.store;
    s.x("DELETE FROM addon_plans WHERE updated<?", [now() - KEEP]);
    for r in s.q("SELECT * FROM addon_plans WHERE state='thinking'", []) {
        let mut p = read(&r);
        fail(s, &mut p, "짜는 동안 plop 이 꺼졌어요. 다시 말해 주세요.");
        tell(app, &mut p);
    }
}

fn fail(s: &Store, p: &mut Plan, why: &str) {
    (p.state, p.error) = ("failed".into(), Some(head(&format!("기능을 짜지 못했어요. {why}"), 240)));
    save(s, p);
}

// ---------------------------------------------------------------- 짜기
/// 말 한 번으로 짜기 시작한다. 짜는 동안 state 는 thinking.
pub fn start(app: &A, text: &str, src: &str, thread: Option<i64>) -> Result<Plan, Bad> {
    let text = text.trim();
    if text.chars().count() < 4 {
        return bad(400, "어떤 기능이 있으면 좋을지 조금 더 말해 주세요.");
    }
    let mut p = Plan {
        id: format!("p{}", token(9).to_lowercase()),
        state: "thinking".into(),
        text: head(text, TEXT),
        src: src.into(),
        thread,
        at: now(),
        ..Plan::default()
    };
    save(&app.store, &mut p);
    behind(app, p.clone(), None);
    Ok(p)
}

/// 다르게 말하기. 앞의 안을 살리고 말한 것만 바꾼다.
pub fn revise(app: &A, id: &str, change: &str) -> Result<Plan, Bad> {
    let s = &app.store;
    let Some(mut p) = get(s, id) else { return bad(404, GONE) };
    if !["draft", "failed"].contains(&p.state.as_str()) {
        return bad(409, "지금은 고칠 수 없는 안이에요.");
    }
    let change = head(change.trim(), 600);
    if change.chars().count() < 2 {
        return bad(400, "어떻게 다르게 할지 말해 주세요.");
    }
    (p.state, p.error) = ("thinking".into(), None);
    p.changes.push(change.clone());
    save(s, &mut p);
    behind(app, p.clone(), Some(change));
    Ok(p)
}

fn behind(app: &A, p: Plan, change: Option<String>) {
    // 시험에서는 진짜 AI 를 부르지 않는다. 시험이 make 를 바로 부른다
    if cfg!(test) {
        return;
    }
    let app = app.clone();
    App::thread("addonplan", move || {
        crate::pieces::safely("addons", "기능 짜기", || {
            make(&app, p, change.as_deref(), &|prompt| crate::engines::once(&app, prompt, "", None, LIMIT).map(|o| o.text));
        });
    });
}

fn make(app: &A, mut p: Plan, change: Option<&str>, ask: Ask) -> Plan {
    let s = &app.store;
    let got = ask(&prompt(s, &p, change)).and_then(|text| run::object(&text).ok_or_else(|| "답을 읽지 못했어요.".into()));
    match got {
        Err(why) => fail(s, &mut p, &why),
        Ok(raw) => {
            p.plan = shape::clean(s, &raw, &p.text);
            p.view = shape::view(s, &p.plan);
            // 화면이 스레드 없는 제안을 보지 않게 먼저 연다
            if p.src == "talk" && p.thread.is_none() {
                p.thread = Some(threads::open(s, None, &format!("기능: {}", st(&p.plan["name"]))));
            }
            (p.state, p.error) = ("draft".into(), None);
            save(s, &mut p);
        }
    }
    if p.src == "talk" {
        tell(app, &mut p);
    }
    p
}

fn prompt(s: &Store, p: &Plan, change: Option<&str>) -> String {
    let links = book::LINKS.map(|(k, name)| format!("{k}({name}, 연결 안 됨)")).join(", ");
    let one = |a: &book::Addon| {
        let what = [st(&a.conf["about"]), a.prompt.as_str(), st(&a.conf["use"]["when"])].into_iter().find(|t| !t.is_empty()).unwrap_or("");
        format!("- {}: {} ({}{})", a.id, a.name, head(&one_line(what), 90), if a.tool() { ", 도구" } else { "" })
    };
    let have: Vec<String> = book::load(s).iter().filter(|a| a.error.is_none()).take(30).map(one).collect();
    let prev = change.map_or(String::new(), |c| {
        let before = head(&p.plan.to_string(), 3000);
        format!("지난번에 짠 안(JSON)과 사용자가 다르게 말한 것. 바뀐 말을 따르고 나머지는 지난 안을 살린다.\n{before}\n다르게 말한 것: {c}\n\n")
    });
    let have = if have.is_empty() { "(없음)".into() } else { have.join("\n") };
    // 사용자 말은 맨 뒤에 넣는다. 말 속의 {have} 같은 글이 바뀌지 않게
    include_str!("plan.md").replace("{links}", &links).replace("{have}", &have).replace("{prev}", &prev).replace("{text}", &p.text)
}

/// 스레드에 plop 의 말 한 줄을 남긴다.
fn say(s: &Store, p: &Plan, text: &str) -> Option<i64> {
    let thread = p.thread?;
    let id = s.add_talk("hub", text, true, json!({"addon_plan": p.id}));
    threads::attach(s, "talk", id, thread);
    Some(id)
}

/// 대화에서 온 안을 다 짰으면 스레드에 제안을 남기고 내 차례로 올린다.
fn tell(app: &A, p: &mut Plan) {
    let s = &app.store;
    if p.src != "talk" {
        return;
    }
    if p.state == "failed" {
        let why = p.error.clone().unwrap_or_default();
        if say(s, p, &why).is_none() {
            s.add_talk("hub", &why, true, json!({"addon_plan": p.id}));
        }
        s.changed();
        return;
    }
    say(s, p, &p.letter());
    let Some(thread) = p.thread else { return };
    inbox::add_news(s, thread);
    let extra = json!({"level": 1, "open": format!("thread:{thread}"), "nid": format!("addonplan-{}", p.id), "thread": thread, "flow": true});
    s.notify("turn", &format!("기능: {}", st(&p.plan["name"])), &p.offer().0, extra);
    s.changed();
}

// ---------------------------------------------------------------- 고르기
/// 붙인다 → {plan, note, talk_id, addon?}. as_new 는 이미 있는 것과 같아도 따로.
pub fn attach(app: &A, id: &str, as_new: bool) -> Result<Value, Bad> {
    let s = &app.store;
    let (p, note) = decide(app, id, as_new)?;
    let mut out = json!({"plan": p.public(), "note": note, "talk_id": say(s, &p, &note)});
    if let Some(a) = p.addon.as_deref().and_then(|id| book::get(s, id)) {
        out["addon"] = a.public(app);
    }
    s.changed();
    Ok(out)
}

/// 붙이고 (그 제안, 한 일을 알리는 말)을 준다. 대화에 적는 것은 부르는 쪽이 한다.
fn decide(app: &A, id: &str, as_new: bool) -> Result<(Plan, String), Bad> {
    let s = &app.store;
    let Some(mut p) = get(s, id) else { return bad(404, GONE) };
    // 두 번 눌러도 한 번만: 기다리는 제안일 때만 바꾸고, 바꾼 쪽만 이어 간다
    if s.x("UPDATE addon_plans SET state='attached' WHERE id=? AND state='draft'", [id]) != 1 {
        return bad(409, if p.state == "thinking" { "아직 짜는 중이에요." } else { "이미 정한 안이에요." });
    }
    let done = settle(app, &mut p, as_new);
    if done.is_err() {
        s.x("UPDATE addon_plans SET state='draft' WHERE id=?", [id]);
    }
    let note = done?;
    save(s, &mut p);
    Ok((p, note))
}

fn settle(app: &A, p: &mut Plan, as_new: bool) -> Result<String, Bad> {
    let (s, plan) = (&app.store, p.plan.clone());
    let mut cells =
        json!({"name": plan["name"], "prompt": book::tailed(st(&plan["prompt"])), "when": plan["when"], "ask": plan["ask"], "links": plan["links"]});
    let more = json!({"about": plan["about"], "input": plan["input"], "output": plan["output"], "made": "me", "plan": head(&p.text, 600)});
    p.state = "attached".into();
    match st(&plan["fit"]) {
        "same" if !as_new => {
            let id = st(&plan["same"]);
            cells["name"] = Value::Null;
            desk::update(s, id, &cells)?;
            let a = desk::must(s, id)?;
            let mut conf = a.conf.clone();
            ["about", "input", "output"].iter().filter(|k| truthy(&more[**k])).for_each(|k| conf[*k] = more[*k].clone());
            book::write(&a.dir, &conf, None).map_err(|e| Bad::new(500, format!("기능을 적지 못했어요: {e}")))?;
            p.addon = Some(a.id);
            Ok(format!("{} 이 말대로 고쳤어요.", quoted(&a.name, "을", "를")))
        }
        "addon" | "same" => {
            cells["name"] = json!(unique(s, st(&plan["name"])));
            let a = desk::create(s, &cells, more)?;
            let note = format!("{} 붙였어요. {}에 돌아요.", quoted(&a.name, "을", "를"), when::label(&a.conf["when"]));
            p.addon = Some(a.id);
            Ok(note)
        }
        BUILD => {
            p.job = order(app, &format!("{} 기능 만들기", st(&plan["name"])), &build(s, p), p.thread);
            p.state = "sent".into();
            Ok(pc!("PC 에서 만들어 붙이는 일로 맡겼어요. 다 붙이면 알릴게요.").into())
        }
        _ => {
            p.job = hand(app, &p.text, p.thread)?;
            p.state = "sent".into();
            Ok("보통 부탁으로 맡겼어요.".into())
        }
    }
}

/// 같은 이름이 있으면 뒤에 수를 붙인다.
fn unique(s: &Store, name: &str) -> String {
    let have: Vec<String> = book::load(s).into_iter().map(|a| a.name).collect();
    if !have.iter().any(|n| n == name) {
        return name.into();
    }
    (2..).map(|i| format!("{name} {i}")).find(|n| !have.contains(n)).unwrap_or_else(|| name.into())
}

/// 명령을 만들어 붙이는 일의 글. 이 PC 에는 plop 의 문서가 없어 붙이는 법을 함께 적는다.
fn build(s: &Store, p: &Plan) -> String {
    let (plan, v) = (&p.plan, &p.view);
    let or = |v: &Value| Some(st(v)).filter(|t| !t.is_empty()).unwrap_or("-").to_string();
    let changes: String = p.changes.iter().map(|c| format!("다르게 말한 것: {c}\n")).collect();
    let mut text = include_str!("build.md").trim_end().replace("{root}", &book::root(s).to_string_lossy());
    for (k, v) in [
        ("{about}", or(&plan["about"])),
        ("{name}", or(&plan["name"])),
        ("{when}", or(&v["when_label"])),
        ("{input}", or(&v["input"])),
        ("{output}", or(&v["output"])),
        ("{task}", or(&plan["task"])),
        ("{changes}", changes),
        ("{text}", p.text.clone()),
    ] {
        text = text.replace(k, &v);
    }
    text
}

fn at(thread: Option<i64>) -> Value {
    thread.map_or(json!({}), |t| json!({"thread": t}))
}

/// 사람이 한 말을 보통 부탁으로 넘긴다 → 일 번호.
fn hand(app: &A, text: &str, thread: Option<i64>) -> Result<Option<i64>, Bad> {
    let out = talk::take(app, Line { text: text.into(), src: "hub".into(), mode: "task".into(), here: at(thread), ..Line::default() })?;
    Ok(out["parts"][0]["id"].as_i64())
}

/// 이 조각이 지은 글을 일 하나로 맡긴다 → 일 번호. 글에 든 때는 기능이 돌 때라 예약으로 읽히지 않게 한다.
pub fn order(app: &A, title: &str, text: &str, thread: Option<i64>) -> Option<i64> {
    let id = talk::hand_in(app, text, "addon", at(thread)).first().copied()?;
    app.store.update_job_quiet(id, json!({"title": head(title, 60)}));
    Some(id)
}

pub fn drop(app: &A, id: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let Some(mut p) = get(s, id) else { return bad(404, "그 안은 없어요.") };
    if ["attached", "sent"].contains(&p.state.as_str()) {
        return bad(409, "이미 붙였어요. 떼려면 내 기능에서 지워 주세요.");
    }
    p.state = "dropped".into();
    save(s, &mut p);
    say(s, &p, "붙이지 않았어요.");
    s.changed();
    Ok(json!({"plan": p.public()}))
}

#[cfg(test)]
pub fn made(app: &A, id: &str, change: Option<&str>, answer: Value) -> (Plan, String) {
    let asked = std::cell::RefCell::new(String::new());
    let p = make(app, get(&app.store, id).unwrap(), change, &|prompt| {
        *asked.borrow_mut() = prompt.into();
        Ok(answer.to_string())
    });
    (p, asked.into_inner())
}

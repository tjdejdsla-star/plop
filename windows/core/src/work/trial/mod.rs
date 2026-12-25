//! 직접 돌려 보는 검토(server/verify.py): 끝난 일을 새 대화의 AI 가 시험·빌드·화면으로 직접 돌려 보고 판정한다.
//! 안 되는 것이 있으면 하던 대화로 한 번 돌려보내 고치게 하고 다시 돌려 본다. 판정은 결과 글과 요약 끝에 남고, 끝내 안 된 것은 원본에 합치지 않는다.
//! 돌려 보는 AI 는 상자(engines::cage) 안에서만 돌아 코드와 결과를 고치지 못한다. 가둘 수 없는 컴퓨터에서는 하지 않는다.
//! 설정 "verify": {"off": false, "who": "code"(바뀐 코드와 기준이 있는 일)|"all"(쉬운 코드도), "rounds": 1(고치게 하는 횟수), "timeout": 900(초)}
mod verdict;

use super::choose::{choose, Choice};
use super::desk::{desk, Halt};
use super::turn::{Call, Took};
use super::{early, ga, handoff, missions, review};
use crate::engines::{self, cage, Event, Fail, Req, Role, Tools};
use crate::permissions::caged;
use crate::prelude::*;
use crate::{conf, models, ports, project, route, ship, toolkit, usage};
use std::path::{Path, PathBuf};
use std::time::Duration;
pub use verdict::{read, Verdict};

const GUIDE: &str = include_str!("guide.md");
/// 화면 찍기를 쓸 수 있을 때 더 알릴 것
const LOOK: &str = "- 웹 화면은 `node {here}/tools/appshot.mjs 보기 \"주소나 html 파일\" --png {box}/shot.png --steps \"click #버튼; wait 300\"` 이 가장 빠르다(누른 뒤의 화면을 남기고 콘솔·네트워크 오류를 알려 준다. 쓰는 법은 `-h`). 고치기 전후를 견주는 사진은 만든 AI 가 이미 찍어 두었으니 다시 찍지 않는다.\n";
/// 통과 기준은 많아야 넷, 한 줄에 이만큼
const MOST: usize = 4;
const LINE: usize = 180;
/// 소식 없이 기다려 줄 시간(초). 시험과 빌드가 길 수 있다
const PATIENCE: f64 = 900.0;
/// 이 등급까지는 가벼운 모델이라 쉬운 일도 센 모델이 마지막에 확인한다
const LIGHT: i64 = 3;
const FIX: &str = "가 네 결과를 직접 돌려 보고(시험·빌드·화면) 아래를 찾았다. 하나씩 직접 확인해서 맞는 것은 고치고, 틀린 지적은 고치지 않고 까닭을 적는다. 고친 뒤 같은 것을 다시 돌려 통과를 확인한다. 끝맺는 형식(요약: / 바뀐 것: / 근거: / 파일:)은 그대로 지키고, 요약에는 최종 결과와 함께 무엇을 고쳤는지 한마디 적는다.\n\n[직접 돌려 본 검토에서 나온 것]\n";

// ---------------------------------------------------------------- 통과 기준
fn key(job: i64) -> String {
    format!("verify:{job}")
}

/// 나누는 AI 가 시작 전에 적은 통과 기준을 남긴다.
pub fn plan(s: &Store, job: i64, it: &Value) {
    let mut out: Vec<String> = vec![];
    for line in it["checks"].as_array().into_iter().flatten().map(|c| head(&one_line(st(c)), LINE)) {
        if line.chars().count() >= 4 && !out.contains(&line) && out.len() < MOST {
            out.push(line);
        }
    }
    if !out.is_empty() {
        s.set(&key(job), json!({"checks": out}));
    }
}

/// 이 일의 통과 기준. 미션이면 큰 일의 것.
fn wanted(s: &Store, j: &Row) -> Vec<String> {
    let of = |id: i64| s.get(&key(id))["checks"].as_array().into_iter().flatten().map(|c| st(c).to_string()).collect::<Vec<_>>();
    let own = of(j.i("id"));
    if own.is_empty() && j.b("parent") {
        return of(j.i("parent"));
    }
    own
}

fn listed(checks: &[String]) -> String {
    checks.iter().enumerate().map(|(n, c)| format!("\n{}. {c}", n + 1)).collect()
}

/// 일을 맡은 AI 에게: 무엇이 되면 통과인지.
pub fn job_note(s: &Store, j: &Row) -> String {
    let checks = wanted(s, j);
    if checks.is_empty() {
        return String::new();
    }
    format!("\n\n[통과 기준] 계획 때 정한 기준이다. 끝내기 전에 기준마다 직접 확인하고(시험·빌드·화면 찍기·명령 결과) '근거:' 에 무엇을 돌려 무엇을 봤는지 적는다. 일이 끝나면 다른 AI 가 이 기준으로 판정한다. 기준이 원문과 어긋나면 원문을 따르고 그렇게 했다고 적는다.{}", listed(&checks))
}

/// 검토하는 AI 에게: 같은 기준으로 판정하게.
pub fn criteria(s: &Store, j: &Row) -> String {
    let checks = wanted(s, j);
    if checks.is_empty() {
        return "\n\n[통과 기준] 시작 전에 정한 기준이 없다. 결과를 본 뒤 새 요구를 만들지 말고, 사용자가 시킨 것마다 한 줄씩 직접 확인한 근거로 판정한다."
            .into();
    }
    format!("\n\n[시작 전 통과 기준] 문구를 그대로 옮겨 빠짐없이 근거와 함께 판정한다.{}", listed(&checks))
}

/// 큰 일의 검토 글을 그 일의 기준과 맞대어 읽는다.
pub fn judged(s: &Store, p: &Row, text: &str) -> Verdict {
    read(text, &wanted(s, p))
}

// ---------------------------------------------------------------- 누가 무엇을
fn set() -> Value {
    conf::get()["verify"].clone()
}

fn on(set: &Value) -> bool {
    !truthy(&set["off"]) && set["who"] != "off"
}

/// 끝난 일을 직접 돌려 볼까. light 는 가벼운 모델이 한 일.
fn wants(app: &A, j: &Row, text: &str, light: bool) -> bool {
    let (set, kind, code) = (set(), j.s("kind"), j.s("need") == "code");
    let (did, planned) = (!handoff::lines_of(text, "바뀐 것", 1).is_empty(), !wanted(&app.store, j).is_empty());
    let never = ["review", "project"].contains(&kind) || kind == "quick" && !light || ship::granted(j.s("followup")) || tried_later(app, j);
    if !on(&set) || never || !(code || planned || light && did) || !missions::brings_home(app, j) {
        return false;
    }
    if light {
        // 바꾼 것 없이 못 했다고 적은 것은 돌려 볼 것이 없다
        return did || handoff::lines_of(text, "못 한 것", 1).is_empty();
    }
    set["who"] == "all" || !code || did && (planned || j.s("lvl") != "easy")
}

/// 곧 큰 일의 검토가 직접 돌려 본다. 같은 확인을 두 번 하지 않는다.
fn tried_later(app: &A, j: &Row) -> bool {
    let waits = |r: &Row| r.s("kind") == "review" && ["planning", "queued"].contains(&r.s("status"));
    let tries = |r: &Row| matches!(missions::reviewer(app, r), Some(Ok(c)) if cage::holds(c.engine.kind()));
    j.b("parent") && app.store.children(j.i("parent")).iter().any(|r| waits(r) && tries(r))
}

/// 돌려 볼 AI: 이 일을 가장 잘 볼, 상자에 가둘 수 있는 AI. 없으면 None.
fn judge(app: &A, j: &Row, light: bool) -> Option<Choice> {
    let mut ask = j.clone();
    ask.set("kind", "review");
    ["followup", "want", "effort"].iter().for_each(|k| ask.set(k, Value::Null));
    if light {
        ask.set("lvl", "hard");
    }
    let mut skip = vec![];
    while let Ok(c) = choose(app, &ask, &skip) {
        if cage::holds(c.engine.kind()) {
            return Some(c);
        }
        skip.push(c.pick.engine);
    }
    None
}

fn name(c: &Choice) -> String {
    let (who, model) = (c.pick.label.clone(), &c.pick.model);
    if model.is_empty() {
        who
    } else {
        format!("{who} {}", models::label(&c.pick.engine, model))
    }
}

/// 돌려 보는 AI 의 폴더. 시험과 빌드가 만드는 것이 여기 쌓이고, 끝나면 치운다.
fn place(jid: i64) -> PathBuf {
    std::env::temp_dir().join(format!("plop-trial-{jid}"))
}

pub fn guide(at: &Path) -> String {
    let look = if toolkit::shoots() { LOOK } else { "" };
    GUIDE.replace("{look}", look).replace("{here}", &toolkit::root().to_string_lossy()).replace("{box}", &at.to_string_lossy())
}

/// 큰 일의 검토를 직접 돌려 볼 자리. 돌려 볼 것이 없거나 가둘 수 없는 AI 면 None(읽기만 한다).
pub fn seat(app: &A, j: &Row, c: &Choice) -> Option<PathBuf> {
    let (s, code) = (&app.store, |k: &Row| k.s("need") == "code");
    let p = s.job(j.i("parent")).filter(|_| j.s("kind") == "review" && on(&set()) && cage::holds(c.engine.kind()))?;
    let at = place(j.i("id"));
    let worth = code(&p) || !wanted(s, &p).is_empty() || s.children(p.i("id")).iter().any(code);
    (worth && std::fs::create_dir_all(&at).is_ok()).then_some(at)
}

pub fn env(app: &A, j: &Row) -> Vec<(String, String)> {
    [project::env(app, j), ports::env(j.i("id"))].concat()
}

// ---------------------------------------------------------------- 돌려 보기
/// 방금 끝난 차례를 돌려 보고, 안 되는 것은 한 번 고치게 한다. 판정은 took 의 글과 도장에 남긴다.
pub fn pass(call: &Call<'_>, took: &mut Took) {
    let (app, j, s) = (call.app, call.j, &call.app.store);
    let jid = j.i("id");
    if j.s("kind") == "review" {
        let _ = std::fs::remove_dir_all(place(jid)); // 큰 일의 검토가 스스로 돌려 본 자리
        return;
    }
    unmark(s, jid);
    let light = route::level(&call.c.engine, &call.c.pick.model) <= LIGHT;
    if !took.out.ok() || !wants(app, j, &took.out.text, light) {
        return;
    }
    let Some(judge) = judge(app, j, light) else { return };
    let who = name(&judge);
    s.update_job_quiet(jid, json!({"step": 3}));
    s.note_quiet(jid, &format!("{} 결과를 직접 돌려 보며 검토해요(시험·빌드·화면).", ga(&who)));
    let most = set()["rounds"].as_i64().unwrap_or(1).clamp(0, 3);
    let mut fixed = 0;
    let seen = loop {
        early::now(s, jid, &took.out.text, early::CHECK);
        let Some(v) = look(call, &judge, &took.out.text, light) else { break None };
        if v.ok != Some(false) || fixed >= most {
            break Some(v);
        }
        fixed += 1;
        s.mark_job(jid, "fix", None);
        early::now(s, jid, &took.out.text, early::FIX);
        s.note_quiet(jid, &format!("직접 돌려 본 검토({who})에서 고칠 것을 찾아, 한 번 고치는 중이에요."));
        if !mended(call, took, &format!("다른 AI({who}){FIX}{}", head(&v.notes, 3000))) {
            break Some(v);
        }
    };
    // 멈춰 둔 일은 무엇을 하다 멈췄는지 남겨, 이어 할 때 확인부터 잇는다
    if matches!(desk(app).halted(jid), Some(Halt::Hold | Halt::Closing)) {
        return;
    }
    early::clear(s, jid);
    if desk(app).halted(jid).is_some() {
        return;
    }
    let Some(v) = seen else { return s.note_quiet(jid, "직접 돌려 보는 검토가 끝까지 가지 못해 건너뛰었어요.") };
    s.note_quiet(jid, &format!("직접 돌려 본 검토({who}): {}", v.line()));
    match v.ok {
        Some(true) => {
            s.mark_job(jid, "pass", None);
            took.stamp = if fixed > 0 { " · 직접 돌려 본 검토를 반영했어요" } else { " · 직접 돌려 본 검토 통과" };
        }
        Some(false) => mark(s, jid),
        None => {}
    }
    took.out.text += &v.tail(&who, fixed > 0);
}

/// 하던 대화로 돌려보내 고친다. 끝까지 못 가면 고치기 앞의 결과를 그대로 둔다.
fn mended(call: &Call<'_>, took: &mut Took, words: &str) -> bool {
    let s = &call.app.store;
    let session = s.job(call.j.i("id")).and_then(|j| j.os("session_id").map(String::from));
    let Some(out) = session.map(|id| call.go(words.into(), Some(id), "followup").out).filter(|o| o.ok() && !o.text.trim().is_empty()) else {
        s.note_quiet(call.j.i("id"), "고치던 AI 가 끝까지 가지 못해 고치기 전 결과로 마무리해요.");
        return false;
    };
    let whole = !handoff::lines_of(&out.text, "요약", 1).is_empty();
    let text = if whole { out.text.clone() } else { format!("{}\n\n{}", took.out.text, out.text) };
    took.out = engines::Outcome { text, ..out };
    true
}

/// 한 번 돌려 본다. 끝까지 못 갔으면 None.
fn look(call: &Call<'_>, judge: &Choice, text: &str, light: bool) -> Option<Verdict> {
    let (app, j) = (call.app, call.j);
    let (jid, at, pick) = (j.i("id"), place(j.i("id")), &judge.pick);
    std::fs::create_dir_all(&at).ok()?;
    let mut ask = review::about(
        app,
        j,
        &name(call.c),
        &format!("\n\n[일한 폴더] {}\n\n[일 AI 가 남긴 결과의 끝부분]\n{}", call.cwd.display(), review::end_of(text, 5000)),
    );
    if light {
        ask += "\n\n[마지막 확인] 이 일은 가벼운 모델이 했다. 원문에서 바란 것이 실제로 그렇게 됐는지, 고치면서 다른 곳이 망가지거나 빠진 것이 없는지 직접 돌려 보고 판정한다. 됐다고 적은 말은 근거로 치지 않는다.";
    }
    let limit = set()["timeout"].as_f64().unwrap_or(900.0).clamp(120.0, 3600.0);
    let req = Req {
        system: guide(&at),
        model: pick.model.clone(),
        effort: pick.effort.clone(),
        cwd: at.clone(),
        tools: Tools::All,
        only: Some(vec![at.clone()]),
        limit: Duration::from_secs_f64(limit),
        job: Some(jid),
        env: env(app, j),
        ..Req::new(Role::Work, ask)
    };
    let (began, d) = (now(), desk(app));
    let stop = d.begin(jid, &pick.engine, (PATIENCE, PATIENCE));
    let mut hear = |ev: Event| {
        d.at(jid, |seat| seat.heard = now());
        if let Event::Limit(v) = ev {
            usage::heard(app, &pick.engine, &v);
        }
    };
    let inside = caged::enter(app, jid);
    let out = judge.engine.run(app, &req, &mut hear, &stop).check(judge.engine.as_ref());
    drop(inside);
    app.store.add_run(Some(jid), "verify", began, &out.spent(began), Some(&pick.engine), Some(out.model.as_deref().unwrap_or(&pick.model)));
    let _ = std::fs::remove_dir_all(&at);
    if out.fail == Some(Fail::Limit) {
        engines::limited(app, judge.engine.as_ref(), &pick.model, &out);
    }
    let mut v = out.ok().then(|| read(&out.text, &wanted(&app.store, j)))?;
    if v.checks.is_empty() && v.ok == Some(true) {
        v.ok = None; // 무엇을 돌려 봤는지 적지 않은 통과는 믿지 않는다
    }
    Some(v)
}

// ---------------------------------------------------------------- 끝내 안 된 것
fn mark(s: &Store, jid: i64) {
    let mut d = s.get(&key(jid));
    if !d.is_object() {
        d = json!({});
    }
    d["bad"] = json!(true);
    s.set(&key(jid), d);
}

fn unmark(s: &Store, jid: i64) {
    let mut d = s.get(&key(jid));
    if d.as_object_mut().is_some_and(|d| d.shift_remove("bad").is_some()) {
        s.set(&key(jid), d);
    }
}

/// 돌려 보니 안 된 것이 남았나(나눈 일이면 그 미션까지). 그러면 사람이 고를 때까지 원본에 합치지 않는다.
pub fn failed(s: &Store, jid: i64) -> bool {
    let bad = |id: i64| s.get(&key(id))["bad"] == true;
    bad(jid) || s.children(jid).iter().any(|k| bad(k.i("id")))
}

//! 직접 돌려 보는 검토(server/verify.py): 끝난 일을 새 대화의 AI 가 시험·빌드·화면으로 직접 돌려 보고 판정한다.
//! 안 되는 것이 있으면 하던 대화로 돌려보내 고치게 하고 다시 돌려 본다. 같은 것이 또 안 되면 그만한다. 판정은 결과 글과 요약 끝에 남고, 끝내 안 된 것은 원본에 합치지 않는다.
//! 돌려 보는 AI 는 상자(engines::cage) 안에서만 돌아 코드와 결과를 고치지 못한다. 가둘 수 없는 컴퓨터에서는 하지 않는다.
//! 설정 "verify": {"off": false, "who": "code"(바뀐 코드와 기준이 있는 일)|"all"(쉬운 코드도), "rounds": 1(많아야 몇 번 고치게 하나, 3까지), "timeout": 900(초)}
mod record;
mod sit;
pub(crate) use record::{blocker, decision, interrupted, line, record};
mod verdict;

use super::choose::{choose, Choice};
use super::desk::{desk, Halt};
use super::turn::{Call, Took};
use super::{early, ga, handoff, missions, review};
use crate::engines::{self, cage};
use crate::prelude::*;
use crate::threads::text::overlap;
use crate::{conf, lastask, models, ports, project, route, ship, toolkit};
pub use sit::{sit, Ask};
use std::path::{Path, PathBuf};
pub use verdict::{read, Check, Found, Verdict, LEFT};

const GUIDE: &str = include_str!("guide.md");
/// 화면 찍기를 쓸 수 있을 때 더 알릴 것
const LOOK: &str = "- 웹 화면은 `node {here}/tools/appshot.mjs 보기 \"주소나 html 파일\" --png {box}/shot.png --steps \"click #버튼; wait 300\"` 이 가장 빠르다(누른 뒤의 화면을 남기고, 콘솔·네트워크 오류와 창 너비 320~1440 에서 겹치거나 잘리는 곳을 한 번에 알려 준다. 너비마다 따로 열지 않고, 사진은 폰과 넓은 화면 한 장씩이면 된다. 쓰는 법은 `-h`). 고치기 전후를 비교하는 사진은 만든 AI 가 이미 찍어 두었으니 다시 찍지 않는다.\n";
/// 계획에서 받은 기준은 많아야 넷. 분담한 결과를 합쳐 볼 조건은 별도로 둔다.
const MOST: usize = 4;
const LINE: usize = 180;
/// 소식 없이 기다려 줄 시간(초). 시험과 빌드가 길 수 있다
const PATIENCE: f64 = 900.0;
/// 안 된 것을 고치게 하는 횟수. 여러 번 돌려보내도 거의 통과하지 못하고 그만큼 사용자가 기다린다. 남은 것은 사용자가 보고 '마저 고치기'로 잇는다
const ROUNDS: i64 = 1;
/// 이 등급까지는 가벼운 모델이라 쉬운 일도 센 모델이 마지막에 확인한다
const LIGHT: i64 = 3;
const AFTER: &str = "\n\n[고친 뒤 다시 확인] 아래는 고치기 전의 결과를 돌려 본 판정이다. 처음부터 모두 다시 돌리지 않는다. 안 됨과 확인 못 함이던 기준, 그리고 이번에 고친 곳과 맞닿은 기준만 직접 돌려 본다. 고친 곳과 상관없는 통과는 앞의 근거를 그대로 옮겨 적는다.";
const FIX: &str = "가 네 결과를 직접 돌려 보고(시험·빌드·화면) 아래를 찾았다. 하나씩 직접 확인해서 맞는 것은 고치고, 틀린 지적은 고치지 않고 까닭을 적는다. 검토를 이유로 설치·업로드를 다시 실행하거나 전달 경로를 바꾸지 않는다. 기기 연결이나 앱 등록 등 외부 조건이 그대로면 앞선 확인을 사용한다. 고친 뒤 같은 것을 다시 돌려 통과를 확인한다. 짚은 곳만 고치지 말고 같은 종류의 잘못이 다른 곳에도 있는지 끝까지 찾아 함께 고친다. 끝맺는 형식은 처음과 똑같이 모두 다시 쓴다. 사용자는 이 답만 본다: 요약과 핵심에는 처음 맡긴 일 전체의 결과를 적고, 이번에 무엇을 고쳤는지는 근거에만 적는다.\n\n[직접 돌려 본 검토에서 나온 것]\n";

// ---------------------------------------------------------------- 통과 기준
pub(super) fn key(job: i64) -> String {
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

/// 마지막 미션과 그 결과를 검토하는 쪽이 같은 조건을 물려받아야 한다.
pub fn combined(s: &Store, j: &Row, check: &str) {
    let mut checks = wanted(s, j);
    let together = format!("합친 결과에서 확인한다. {check}");
    if !checks.contains(&together) {
        checks.push(together);
        s.set(&key(j.i("id")), json!({"checks": checks}));
    }
}

/// 이 일의 통과 기준. 미션이면 큰 일의 것.
pub fn wanted(s: &Store, j: &Row) -> Vec<String> {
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

/// 미리 약속한 검사가 있으면 "바뀐 것"을 빠뜨려도 실제 변경을 찾는다.
/// 기준이 없는 일은 기존의 검토 설정을 따른다. 충돌 처리 등에 검토를 끼워 넣지 않는다.
fn edited(j: &Row) -> bool {
    crate::site::tree::open_now(j).iter().any(|site| {
        let git = crate::site::git::git(&site.dir);
        !git.ok(&["diff", "--quiet", "--no-ext-diff", &site.base, "--"])
            || git.text(&["ls-files", "--others", "--exclude-standard", "--directory"]).as_deref() != Some("")
    })
}

/// 끝난 일을 직접 돌려 볼까. light 는 가벼운 모델이 한 일.
fn wants(app: &A, j: &Row, text: &str, light: bool) -> bool {
    let (set, kind, code) = (set(), j.s("kind"), j.s("need") == "code");
    let (did, planned) = (!handoff::lines_of(text, "바뀐 것", 1).is_empty(), !wanted(&app.store, j).is_empty());
    let granted = ship::granted(j.s("followup")) || lastask::granted(j.s("followup"));
    let never = ["review", "project"].contains(&kind) || kind == "quick" && !light || granted || tried_later(app, j);
    if !on(&set) || never || !(code || planned || light && did) || !missions::brings_home(app, j) {
        return false;
    }
    let did = did || (planned && (code || light) && edited(j));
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

/// 화면에 보일 이름: AI 와 모델.
pub fn name(c: &Choice) -> String {
    models::full(&c.pick.label, &c.pick.model)
}

/// 돌려 보는 AI 의 폴더. 시험과 빌드가 만드는 것이 여기 쌓이고, 끝나면 치운다.
/// 이름에 자료 폴더의 표시를 넣는다: 한 컴퓨터에서 plop 둘이 같은 번호의 일을 보아도 섞이지 않게.
pub fn place(jid: i64) -> PathBuf {
    let own = sha256_hex(conf::data().to_string_lossy().as_bytes());
    std::env::temp_dir().join(format!("plop-trial-{}-{jid}", head(&own, 8)))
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
/// 방금 끝난 차례를 돌려 보고, 안 되는 것은 고치게 한다. 판정은 took 의 글과 도장에 남긴다.
pub fn pass(call: &Call<'_>, took: &mut Took) {
    let (app, j, s) = (call.app, call.j, &call.app.store);
    let jid = j.i("id");
    if j.s("kind") == "review" {
        let _ = std::fs::remove_dir_all(place(jid)); // 큰 일의 검토가 스스로 돌려 본 자리
        return;
    }
    // 끊긴 차례에는 새 판정이 없다. 인계에서 직전 검토와 남은 조건을 읽어야 한다.
    if !took.out.ok() {
        return;
    }
    unmark(s, jid);
    let light = route::level(&call.c.engine, &call.c.pick.model) <= LIGHT;
    if !wants(app, j, &took.out.text, light) {
        return;
    }
    let Some(judge) = judge(app, j, light) else {
        interrupted(s, j, "");
        s.note_quiet(jid, "검토를 맡을 수 있는 AI가 없어 결과를 확인하지 못했어요.");
        return;
    };
    let who = name(&judge);
    s.update_job_quiet(jid, json!({"step": 3}));
    s.note_quiet(jid, &format!("{} 결과를 실행해 보며 검토해요(테스트·빌드·화면).", ga(&who)));
    let most = set()["rounds"].as_i64().unwrap_or(ROUNDS).clamp(0, 3);
    let (mut attempts, mut before): (Vec<String>, String) = Default::default();
    let mut retried = false;
    let seen = loop {
        early::now(s, jid, &took.out.text, early::CHECK);
        let mut v = match look(call, &judge, &took.out.text, light, &before) {
            Ok(v) => v,
            Err(true) if !retried && desk(app).halted(jid).is_none() && !wanted(s, j).is_empty() => {
                retried = true;
                s.note_quiet(jid, "검토가 끊겨서 작성한 결과는 그대로 두고 확인만 한 번 더 해요.");
                continue;
            }
            Err(_) => break None,
        };
        v.for_repair(&took.out.text);
        if v.ok != Some(false)
            || v.waiting
            || v.notes.trim().is_empty()
            || attempts.len() as i64 >= most
            || attempts.iter().any(|before| again(before, &v.notes))
        {
            break Some(v);
        }
        attempts.push(v.notes.clone());
        before = v.rows(&who, false);
        let fixed = attempts.len();
        s.mark_job(jid, "fix", None);
        early::now(s, jid, &took.out.text, early::FIX);
        let nth = if fixed > 1 { format!(" ({fixed}번째)") } else { String::new() };
        s.note_quiet(jid, &format!("실행 검토({who})에서 고칠 점을 찾아 수정하고 있어요{nth}."));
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
    let Some(v) = seen else {
        interrupted(s, j, &who);
        return s.note_quiet(jid, "검토가 중단돼서 기준을 확인하지 못했어요.");
    };
    record(s, jid, &v, &who, &[]);
    s.note_quiet(jid, &format!("실행 검토({who}): {}", v.line()));
    let fixed = attempts.len();
    match v.ok {
        Some(true) => {
            s.mark_job(jid, "pass", None);
            took.stamp = if fixed > 0 { " · 실행 검토 결과를 반영했어요" } else { " · 실행 검토 통과" };
        }
        Some(false) => mark(s, jid, &v),
        None => {}
    }
    took.out.text += &v.tail(&who, fixed > 0);
}

/// 고쳤는데 같은 것을 또 짚었나. 더 맡겨도 나아지지 않는다.
fn again(before: &str, now: &str) -> bool {
    overlap(before, now) >= 0.7 && overlap(now, before) >= 0.7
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

/// 한 번 돌려 본다. before 는 고치기 전의 판정(처음이면 빈 글). 끝까지 못 갔으면 None.
fn look(call: &Call<'_>, judge: &Choice, text: &str, light: bool, before: &str) -> Result<Verdict, bool> {
    let (app, j) = (call.app, call.j);
    let (at, pick) = (place(j.i("id")), &judge.pick);
    std::fs::create_dir_all(&at).map_err(|_| false)?;
    let mut ask = review::about(
        app,
        j,
        &name(call.c),
        &format!("\n\n[일한 폴더] {}\n\n[일 AI 가 남긴 결과의 끝부분]\n{}", call.cwd.display(), review::end_of(text, 5000)),
    );
    if light {
        ask += "\n\n[마지막 확인] 이 일은 가벼운 모델이 했다. 원문에서 바란 것이 실제로 그렇게 됐는지, 고치면서 다른 곳이 망가지거나 빠진 것이 없는지 직접 돌려 보고 판정한다. 됐다고 적은 말은 근거로 치지 않는다.";
    }
    if !before.is_empty() {
        ask += &format!("{AFTER}{}", head(before, 4000));
    }
    let (out, _) = sit(app, j, Ask { by: judge, model: &pick.model, effort: &pick.effort, at: &at, text: ask, times: 1.0 });
    let _ = std::fs::remove_dir_all(&at);
    if let Some(reason) = out.fail {
        return Err(matches!(reason, engines::Fail::Timeout | engines::Fail::Down | engines::Fail::Other));
    }
    let mut v = read(&out.text, &wanted(&app.store, j));
    if v.checks.is_empty() && v.ok == Some(true) {
        v.ok = None; // 무엇을 돌려 봤는지 적지 않은 통과는 믿지 않는다
    }
    Ok(v)
}

// ---------------------------------------------------------------- 끝내 안 된 것
pub fn mark(s: &Store, jid: i64, v: &Verdict) {
    let mut d = s.get(&key(jid));
    if !d.is_object() {
        d = json!({});
    }
    d["bad"] = json!(true);
    d["miss"] = json!(v.checks.iter().find(|c| c.found == Found::Bad).map(|c| head(&one_line(&c.what), 80)));
    s.set(&key(jid), d);
}

pub fn unmark(s: &Store, jid: i64) {
    let mut d = s.get(&key(jid));
    if let Some(obj) = d.as_object_mut() {
        if ["bad", "miss", "decision"].iter().any(|k| obj.contains_key(*k)) {
            for k in ["bad", "miss", "decision"] {
                obj.shift_remove(k);
            }
            s.set(&key(jid), d);
        }
    }
}

/// 돌려 보니 안 된 첫째 기준.
pub fn missed(s: &Store, jid: i64) -> Option<String> {
    let d = s.get(&key(jid));
    d["miss"].as_str().filter(|m| d["bad"] == true && !m.is_empty()).map(String::from)
}

/// 돌려 보니 안 된 것이 남았나(나눈 일이면 그 미션까지). 그러면 사람이 고를 때까지 원본에 합치지 않는다.
pub fn failed(s: &Store, jid: i64) -> bool {
    let bad = |id: i64| s.get(&key(id))["bad"] == true;
    bad(jid) || s.children(jid).iter().any(|k| bad(k.i("id")))
}

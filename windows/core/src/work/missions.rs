//! 미션으로 나눈 일(server/worker.py 의 _make_project·_project_step·_mission_text).
//! 큰 일은 kind=project 로 남아 스스로 돌지 않고, 딸린 mission 들이 차례(after)대로 돈다.
//! 모두 끝나면 다른 AI 가 review 로 한 번 보고, 고칠 것이 있으면 마지막 미션이 한 번만 고친 뒤 마무리한다.
use super::choose::{Choice, NoAi};
use super::desk::desk;
use super::{early, followup, ga, handoff, steps, trial};
use crate::app::A;
use crate::engines;
use crate::route::Pick;
use crate::site::{self, End};
use crate::store::{Finish, NewJob, Row};
use crate::util::*;
use crate::{conf, kin, result};
use serde_json::{json, Value};
use std::path::Path;

/// 검토에서 나온 지적을 반영하라는 이어 하기인가.
pub fn is_fix(followup: &str) -> bool {
    followup.starts_with("다른 AI(") && followup.contains(head(FIX_TEXT, 20).as_str())
}

const FIX_TEXT: &str = "가 네 결과를 검토하고 아래를 지적했다. 하나씩 확인해서 맞는 지적은 결과 파일에 반영하고, 틀린 지적은 반영하지 않는다. 끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약과 핵심에는 처음 맡긴 일 전체의 결과를 적는다(무엇을 고쳤는지는 근거에만).\n\n[검토에서 나온 지적]\n";

/// 나누어 맡길 미션 하나.
#[derive(Clone, Debug, Default)]
pub struct Mission {
    pub title: String,
    pub body: String,
    pub need: Option<String>,
    pub lvl: Option<String>,
    pub uses: Option<String>,
    /// 사람이 이 미션을 맡으라고 정한 AI
    pub want: Option<String>,
    /// 먼저 끝나야 하는 미션의 차례(0부터)
    pub after: Vec<usize>,
}

/// 계획 AI 가 적은 미션 목록([{title, body, need, level, uses, after:[1부터]}])을 다듬는다. 쓸 수 없으면 빈 목록.
pub fn read(v: &Value) -> Vec<Mission> {
    let raw = v.as_array().cloned().unwrap_or_default();
    if !(2..=5).contains(&raw.len()) || raw.iter().any(|m| st(&m["title"]).trim().is_empty()) {
        return vec![];
    }
    let word = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
    let mut out: Vec<Mission> = raw
        .iter()
        .enumerate()
        .map(|(n, m)| {
            // 앞선 미션만 기다린다(돌고 도는 차례를 막는다)
            let mut after: Vec<usize> = m["after"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .map(|a| a as usize)
                .filter(|a| (1..=n).contains(a))
                .map(|a| a - 1)
                .collect();
            after.sort_unstable();
            after.dedup();
            let uses: Vec<&str> = m["uses"].as_array().into_iter().flatten().map(st).filter(|s| !s.is_empty()).collect();
            Mission {
                title: crate::store::step_title(st(&m["title"])),
                body: word(&m["body"]).unwrap_or_else(|| st(&m["title"]).into()),
                need: word(&m["need"]),
                lvl: word(&m["level"]),
                uses: (!uses.is_empty()).then(|| uses.join(",")),
                want: word(&m["who"]),
                after,
            }
        })
        .collect();
    let last = out.len() - 1;
    out[last].after = (0..last).collect(); // 마지막 미션은 앞의 결과를 모두 모은다
    out
}

/// 일 하나를 미션으로 나눈다. 미션이 없으면 그 일 하나를 미션으로 두고 검토만 붙인다.
pub fn split(app: &A, jid: i64, list: &[Mission], with_review: bool) {
    let s = &app.store;
    let Some(j) = s.job(jid) else { return };
    let many = json!({"engine": "", "label": "여러 AI", "by": "project", "why": format!("미션 {}개로 나눠, 미션마다 가장 잘할 AI 에게 맡겼어요.", list.len())});
    s.update_job_quiet(jid, json!({"kind": "project", "pick": if list.is_empty() { Value::Null } else { many }}));
    let base = NewJob {
        entry: j.oi("entry_id"),
        cat: j.s("cat").into(),
        status: "queued".into(),
        parent: Some(jid),
        kind: Some("mission".into()),
        ..Default::default()
    };
    let mut ids: Vec<i64> = vec![];
    for m in list {
        let after = m.after.iter().filter_map(|a| ids.get(*a).copied()).collect();
        ids.push(s.add_job(NewJob {
            raw: m.body.clone(),
            title: m.title.clone(),
            body: Some(m.body.clone()),
            plan: json!(steps::default_plan()),
            need: m.need.clone(),
            lvl: m.lvl.clone(),
            uses: m.uses.clone(),
            want: m.want.clone(),
            after,
            ..base.clone()
        }));
    }
    if list.is_empty() {
        let own = |k: &str| j.os(k).map(String::from);
        ids.push(s.add_job(NewJob {
            raw: j.s("raw").into(),
            title: j.s("title").into(),
            body: own("body"),
            plan: j.v("plan").clone(),
            size: own("size"),
            need: own("need"),
            lvl: own("lvl"),
            uses: own("uses"),
            ..base.clone()
        }));
    }
    if with_review {
        let plan = json!([{"t": "결과 읽어 보기", "who": "다른 AI", "s": "w"}, {"t": "판정 정리", "who": "다른 AI", "s": "w"}]);
        let after = ids.last().copied().into_iter().collect();
        s.add_job(NewJob {
            raw: j.s("raw").into(),
            title: "다른 AI 의 검토".into(),
            body: j.os("body").map(String::from),
            plan,
            kind: Some("review".into()),
            after,
            ..base
        });
    }
    s.changed();
    desk(app).ring();
}

/// 켤 때: 미션은 다 끝났는데 마무리하기 전에 꺼진 것을 마저 한다.
pub fn pick_up(app: &A) {
    for r in app.store.q("SELECT id FROM jobs WHERE kind='project' AND status IN ('running','failed') AND followup IS NULL", []) {
        step(app, r.i("id"));
    }
}

/// 먼저 끝나야 하는 일이 모두 끝났나. 분담한 결과를 합치는 미션은 취소로 대신할 수 없다.
/// 미션은 저를 거느린 일이 아직 차례를 기다리면 함께 기다리고, 그 일을 줄에 세우는 중이면 다 설 때까지 나서지 않는다.
pub fn after_done(app: &A, j: &Row) -> bool {
    let over = |k: Row| k.s("status") == "done" || k.s("status") == "canceled" && !kin::joint::canceled_check(&app.store, &k);
    let done = |j: &Row| kin::turns::wait(&app.store, j.i("id")).is_none() && before(j).iter().all(|id| app.store.job(*id).is_none_or(over));
    let parent = j.oi("parent").and_then(|p| app.store.job(p));
    done(j)
        && parent.is_none_or(|p| match p.s("status") {
            "planning" => false,
            "queued" => done(&p),
            _ => true,
        })
}

/// 먼저 끝나야 하는 일들의 번호.
pub fn before(j: &Row) -> Vec<i64> {
    j.s("after").split(',').filter_map(|a| a.trim().parse().ok()).collect()
}

/// 검토를 맡을 AI. 검토가 아니거나 사람이 정했으면 None(보통 일처럼 고른다). 맡길 AI 가 없으면 Err(까닭).
pub fn reviewer(app: &A, j: &Row) -> Option<Result<Choice, String>> {
    if j.s("kind") != "review" || j.b("followup") || j.b("want") {
        return None;
    }
    let author = makers(app, j.i("parent")).pop().map(|k| k.s("engine").to_string()).unwrap_or_default();
    Some(match super::choose::choose(app, j, &[author]) {
        Ok(mut c) => {
            if !j.b("effort") {
                // 읽고 판정하는 일이라 노력을 따로 올리지 않는다
                c.pick = Pick { effort: String::new(), effort_label: String::new(), effort_step: 0, effort_of: 0, ..c.pick };
            }
            c.pick.by = "review".into();
            c.pick.why = format!("만든 AI 와 다른 AI 가 보도록 {}에게 검토를 맡겼어요.", c.pick.label);
            Ok(c)
        }
        Err(NoAi::Resting(_)) => Err("다른 AI가 모두 한도에 도달해".into()),
        Err(NoAi::None(_)) => Err("검토를 맡길 다른 AI 가 없어".into()),
    })
}

/// 검토 없이 마무리하게 한다.
pub fn skip_review(app: &A, j: &Row, why: &str) {
    let s = &app.store;
    s.update_job_quiet(j.i("id"), json!({"status": "canceled", "finished": now(), "error": "skip"}));
    let pid = j.i("parent");
    let Some(p) = s.job(pid) else { return };
    let line = format!("{why} 검토는 건너뛰었어요.");
    let mut c = council(&p);
    c["review"] = json!({"skipped": line});
    s.update_job_quiet(pid, json!({"council": c}));
    s.note_quiet(pid, &line);
    step(app, pid);
}

fn council(p: &Row) -> Value {
    let c = p.json("council");
    if c.is_object() {
        c
    } else {
        json!({})
    }
}

/// 앞 미션이 합치기를 대신하지 않도록 분담한 일의 마지막 미션은 취소해도 자리를 남긴다.
fn makers(app: &A, pid: i64) -> Vec<Row> {
    app.store
        .children(pid)
        .into_iter()
        .filter(|k| k.s("kind") != "review" && (k.s("status") != "canceled" || kin::joint::canceled_check(&app.store, k)))
        .collect()
}

/// 사람에게 줄 결과를 내는 일인가: 나누지 않은 일이거나 앞의 것을 모으는 마지막 미션.
pub fn brings_home(app: &A, j: &Row) -> bool {
    integrator(app, j) == Some(j.i("id"))
}

pub(super) fn integrator(app: &A, j: &Row) -> Option<i64> {
    if !j.b("parent") {
        return Some(j.i("id"));
    }
    makers(app, j.i("parent")).last().map(|k| k.i("id"))
}

/// 프로젝트의 다음 걸음: 미션이 멈췄으면 함께 멈추고, 다 끝났으면 검토를 읽고 마무리한다.
pub fn step(app: &A, pid: i64) {
    let ready = {
        let d = desk(app);
        let _one = d.step.lock();
        decide(app, pid)
    };
    // 끝맺는 조각은 오래 걸릴 수 있어 자물쇠 밖에서 부른다
    if let Some((p, last, council)) = ready {
        close(app, &p, &last, &council);
    }
}

/// 마무리할 때가 됐으면 (프로젝트, 마지막 미션, 검토 기록).
fn decide(app: &A, pid: i64) -> Option<(Row, Row, Value)> {
    let s = &app.store;
    let p = s.job(pid).filter(|p| p.s("kind") == "project" && ["running", "failed"].contains(&p.s("status")) && !p.b("followup"))?;
    let mut makers = makers(app, pid);
    let Some(mut last) = makers.pop() else {
        s.update_job(pid, json!({"status": "canceled", "finished": now()})); // 미션을 모두 그만뒀다
        return None;
    };
    let mut c = council(&p);
    if c["review"]["fix"] == "w" && last.s("status") == "failed" {
        // 고치다 멈췄으면 고치기 전 결과로 마무리한다
        s.update_job_quiet(last.i("id"), json!({"status": "done", "error": null}));
        last.set("status", "done");
        c["review"]["fix"] = json!("f");
    }
    let all: Vec<&Row> = makers.iter().chain([&last]).collect();
    if let Some(bad) = all.iter().find(|k| k.s("status") == "failed") {
        if p.s("status") != "failed" {
            let why = bad.os("error").unwrap_or("문제가 생겨 멈췄어요.");
            s.update_job(pid, json!({"status": "failed", "error": format!("미션 「{}」: {why}", bad.s("title"))}));
        }
        return None;
    }
    if p.s("status") == "failed" {
        s.update_job(pid, json!({"status": "running", "error": null}));
    }
    if makers.iter().any(|k| k.s("status") != "done") {
        return None;
    }
    if last.s("status") != "done" {
        if kin::joint::canceled_check(s, &last) {
            for k in s.children(pid).iter().filter(|k| k.s("kind") == "review") {
                s.update_job_if(k.i("id"), "queued", json!({"status":"canceled", "finished":now(), "hold":null}));
            }
            s.update_job(pid, json!({"status": "canceled", "finished": now()}));
        }
        return None;
    }
    let judge = s.children(pid).into_iter().find(|k| k.s("kind") == "review" && k.s("status") != "canceled");
    let settled = judge.is_none_or(|r| judged(app, &p, &last, &r, &mut c));
    settled.then_some((p, last, c))
}

/// 검토를 읽는다. 아직 기다려야 하면(검토 중, 고치는 중) false.
fn judged(app: &A, p: &Row, last: &Row, r: &Row, c: &mut Value) -> bool {
    let (s, pid) = (&app.store, p.i("id"));
    if ["planning", "queued", "running"].contains(&r.s("status")) {
        if r.s("status") == "running" && p.i("step") < 3 {
            s.update_job(pid, json!({"step": 3}));
        }
        early::show(s, p, last, early::CHECK);
        return false;
    }
    let who = engines::get(r.s("engine")).map(|e| e.label()).or(r.v("pick")["label"].as_str().map(String::from)).unwrap_or_else(|| "다른 AI".into());
    if r.s("status") == "failed" {
        trial::interrupted(s, p, &who);
        let line = format!("검토하던 {} 멈춰서 결과를 확인하지 못했어요.", ga(&who));
        s.note_quiet(pid, &line);
        c["review"] = json!({"skipped": line});
        return true;
    }
    if !truthy(&c["review"]["by"]) {
        let mut review = trial::judged(s, p, r.s("result_text"));
        review.for_repair(last.s("result_text"));
        trial::unmark(s, pid);
        trial::record(s, pid, &review, &who, &[]);
        if review.waiting {
            trial::mark(s, pid, &review);
            c["review"] = json!({"by": who, "ok": false, "notes":head(&review.notes,1500)});
            s.note_quiet(pid, &format!("{who} 검토: {}", review.line()));
            return true;
        }
        let trial::Verdict { ok, notes, .. } = review;
        c["review"] = json!({"by": who, "ok": ok, "notes": head(&notes, 1500)});
        if ok == Some(false) && !notes.is_empty() {
            c["review"]["fix"] = json!("w");
            s.mark_job(last.i("id"), "fix", None);
            s.update_job_quiet(pid, json!({"council": c.clone()}));
            early::show(s, p, last, early::FIX);
            s.note_quiet(pid, &format!("{who} 검토에서 고칠 것을 찾아, 한 번 고치는 중이에요."));
            s.update_job(
                last.i("id"),
                json!({"status": "queued", "step": 1, "error": null, "followup": format!("다른 AI({who}){FIX_TEXT}{}", head(&notes, 3000))}),
            );
            desk(app).ring();
            return false;
        }
        let line = match ok {
            Some(true) => "통과",
            None => "판정을 알 수 없어 그대로 마무리",
            Some(false) => "고칠 것 없음",
        };
        s.note_quiet(pid, &format!("{who} 검토: {line}"));
        if ok == Some(true) {
            s.mark_job(last.i("id"), "pass", None);
        }
    }
    if c["review"]["fix"] == "w" {
        // 마지막 미션이 고친 뒤 실행 검토까지 통과한 때에만 이전 판의 실패를 거둔다.
        let latest = trial::decision(&s.get(&format!("verify:{}", last.i("id"))));
        if latest["state"] == "pass" {
            trial::unmark(s, pid);
            let mut data = s.get(&format!("verify:{pid}"));
            if !data.is_object() {
                data = json!({});
            }
            data["decision"] = latest;
            s.set(&format!("verify:{pid}"), data);
        }
        c["review"]["fix"] = json!("d");
    }
    true
}

/// 마지막 미션의 결과로 프로젝트를 끝낸다.
fn close(app: &A, p: &Row, last: &Row, c: &Value) {
    let (s, pid) = (&app.store, p.i("id"));
    let site = match site::settle(app, p, last.s("result_text")) {
        End::Done(d) => d,
        End::Again(words) => {
            // 고친 것이 다른 작업과 겹쳤다. 마지막 미션이 풀고 나면 다시 여기로 온다
            s.update_job(last.i("id"), json!({"status": "queued", "step": 1, "error": null, "followup": words}));
            return desk(app).ring();
        }
    };
    let words = site.words(last.s("result_text"));
    let text = words.as_str();
    let mut summary = last.os("summary").unwrap_or("끝났어요.").to_string();
    if !text.is_empty() {
        let d = result::digest(p, text);
        if truthy(&d.report) {
            s.update_job_quiet(pid, json!({"report": d.report}));
        }
        summary = d.fin.summary.unwrap_or(summary);
    }
    early::clear(s, pid);
    let rv = &c["review"];
    if rv["fix"] == "d" {
        summary = format!("{} · {} 검토를 반영함", head(&summary, 250), st(&rv["by"]));
    } else if truthy(&rv["by"]) && rv["ok"] == true {
        summary = format!("{} · {} 검토 통과", head(&summary, 250), st(&rv["by"]));
    }
    s.update_job_quiet(
        pid,
        json!({"engine": last.v("engine"), "model": last.v("model"), "session_id": last.v("session_id"), "council": if truthy(c) { c.clone() } else { Value::Null }}),
    );
    let path = last.os("path").map(|p| result::files::relative(Path::new(&site.words(p))));
    if s.finish_job(pid, Finish { summary: Some(site.summary(head(&summary, 300))), path, text: Some(text.into()) }) {
        followup::hand_down(app, pid);
    }
}

/// 멈추거나 그만둔 프로젝트를 다시: 끝나지 않은 미션만 다시 줄에 세운다. 세울 것이 없으면 false.
pub fn retry(app: &A, pid: i64) -> bool {
    let s = &app.store;
    let again: Vec<Row> = s
        .children(pid)
        .into_iter()
        .filter(|k| ["failed", "canceled"].contains(&k.s("status")) && !(k.s("kind") == "review" && k.s("error") == "skip"))
        .collect();
    if again.is_empty() {
        return false;
    }
    for k in again {
        let follow = (k.b("session_id") && k.s("kind") != "review").then_some(followup::AGAIN);
        s.update_job_quiet(k.i("id"), json!({"status": "queued", "step": 1, "error": null, "finished": null, "followup": follow}));
    }
    early::clear(s, pid);
    s.update_job(pid, json!({"status": "running", "step": 2, "error": null, "finished": null}));
    desk(app).ring();
    true
}

/// 설정을 바꿀 일 하나: 보통 일은 그 일, 미션이 하나뿐인 프로젝트는 그 미션. 여럿이면 None.
pub fn only_one(app: &A, j: &Row) -> Option<Row> {
    if j.s("kind") != "project" {
        return Some(j.clone());
    }
    let mut kids = makers(app, j.i("id"));
    if kids.len() == 1 {
        kids.pop()
    } else {
        None
    }
}

/// 프로젝트에 보탠 말을 아직 시작하지 않은 미션에도 넣는다.
pub fn add_words(app: &A, pid: i64, words: &str) {
    for k in makers(app, pid).iter().filter(|k| ["planning", "queued"].contains(&k.s("status"))) {
        app.store.update_job_quiet(k.i("id"), json!({"body": format!("{}{words}", k.os("body").unwrap_or(k.s("raw")))}));
    }
}

/// 미션 하나에 덧붙이는 말: 어떤 큰 일의 몇 번째 몫인지, 앞선 미션이 남긴 결과.
pub fn brief(app: &A, j: &Row) -> String {
    let kids = makers(app, j.i("parent"));
    let Some(p) = app.store.job(j.i("parent")).filter(|_| kids.len() > 1) else { return String::new() };
    let mut out = format!("\n\n[이 일은 큰 일의 한 부분(미션)이다]\n큰 일: {}\n사용자가 쓴 원문: {}\n미션 목록:", p.s("title"), p.s("raw"));
    for (n, k) in kids.iter().enumerate() {
        out += &format!("\n  {}. {}{}", n + 1, k.s("title"), if k.i("id") == j.i("id") { "  ← 네가 맡은 미션" } else { "" });
    }
    let after = before(j);
    let prev: Vec<&Row> = kids.iter().filter(|k| after.contains(&k.i("id")) && k.s("status") == "done").collect();
    if !prev.is_empty() {
        out += "\n\n[앞선 미션이 남긴 결과] (필요한 파일은 직접 읽는다)";
    }
    for k in prev {
        let baton = if conf::get()["baton"] == false { String::new() } else { handoff::baton(k.i("id")) };
        out += &if baton.is_empty() { format!("\n{}", result_line(k)) } else { format!("\n{baton}") };
    }
    out + if kids.last().is_some_and(|k| k.i("id") == j.i("id")) {
        "\n\n너는 마지막 미션이다. 앞선 미션의 결과 파일을 읽고, 사용자에게 줄 하나의 결과물로 모아 만든다. 끝맺는 \"요약:\" 은 큰 일 전체를 두고 쓰고, \"파일:\" 에는 그 하나의 결과물을 적는다."
    } else {
        "\n\n네 미션만 한다. 다른 미션의 몫은 하지 않는다. 결과는 다음 미션이 읽을 수 있게 파일로 남기고 \"파일:\" 줄에 적는다."
    }
}

/// 미션 하나의 결과 한 줄.
pub fn result_line(k: &Row) -> String {
    format!("- {}: {} (파일: {})", k.s("title"), k.os("summary").unwrap_or("끝남"), k.os("path").unwrap_or("없음"))
}

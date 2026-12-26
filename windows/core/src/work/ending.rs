//! 일을 끝맺는다: 마지막 글을 결과로 다듬어 끝내거나, 왜 멈췄는지 쉬운 말로 적는다(server/worker.py 의 _run_one 끝부분).
use super::choose::Choice;
use super::turn::Took;
use super::{followup, handoff, offline, quick, review};
use crate::app::A;
use crate::conf;
use crate::engines::{self, Fail};
use crate::result;
use crate::site::Done;
use crate::store::{NewAsk, Row};
use crate::talk::hand;
use crate::toolkit;
use crate::util::*;
use serde_json::json;

/// 요약과 결과 글을 저장하는 길이
const SUMMARY_MAX: usize = 300;
const TEXT_MAX: usize = 20000;
const NAME_MAX: usize = 40;

pub fn finish(app: &A, j: &Row, took: &Took, site: &Done) {
    let words = site.words(&took.out.text);
    let (s, jid, text) = (&app.store, j.i("id"), words.as_str());
    offline::forget(s, jid);
    let quick = j.s("kind") == "quick";
    if !quick {
        s.update_job(jid, json!({"step": 3}));
    }
    let mut d = result::digest(j, text);
    keep_plans(app, &d.plans);
    if quick {
        return quick::finish(app, j, text);
    }
    if let Some(lost) = &d.lost {
        s.note_quiet(jid, &format!("결과 파일이라고 한 경로를 찾지 못했어요: {lost}"));
    }
    if let Some(m) = handoff::lines_of(text, "못 한 것", 1).first() {
        s.note_quiet(jid, &format!("못 한 것: {}", head(m, 200)));
    }
    s.update_job_quiet(jid, json!({"followup": null}));
    d.fin.text = Some(tail(text, TEXT_MAX));
    if j.s("kind") == "review" {
        // 검토는 판정만 남긴다. 프로젝트가 읽고 다음 걸음을 정한다
        d.fin.path = None;
        d.fin.summary = Some(review::verdict_line(text).unwrap_or_else(|| d.fin.summary.unwrap_or_default()));
        s.finish_job(jid, d.fin);
        return;
    }
    result::shots::add_films(&app.store, jid, &mut d.report);
    if truthy(&d.report) {
        s.update_job_quiet(jid, json!({"report": d.report}));
    }
    rename(app, j, text);
    for t in &d.mine {
        let id = s.add_mine(t, Some(j.s("title")), Some(jid), None);
        s.x("UPDATE mine SET kind='check' WHERE id=?", [id]);
    }
    s.mark_job(jid, "done", None);
    let summary = head(d.fin.summary.as_deref().unwrap_or("끝났어요."), SUMMARY_MAX);
    if conf::get()["baton"] != false {
        handoff::write_baton(app, j, &summary, d.fin.path.as_deref(), text);
    }
    let wrong = toolkit::told(jid).map(|line| format!("\n{line}")).unwrap_or_default();
    d.fin.summary = Some(site.summary(summary + took.stamp) + &wrong);
    s.finish_job(jid, d.fin);
}

/// 사용자가 적어 달라고 한 일정. 때를 못 읽은 것도 잃지 않게 적어 둔다.
fn keep_plans(app: &A, plans: &[[String; 3]]) {
    for [what, note, when] in plans {
        if crate::schedule::plan(app, what, when).is_none() {
            hand::keep(app, &one_line(&format!("{what} {note} {when}")));
        }
    }
}

/// 이어 시킨 말로 하는 일이 달라졌으면 AI 가 끝에 적은 이름으로 바꾼다.
fn rename(app: &A, j: &Row, text: &str) {
    if !followup::renames(j) {
        return;
    }
    let said = handoff::lines_of(text, "제목", usize::MAX).pop().unwrap_or_default();
    let name = head(said.trim_matches(['`', '"', '\'', '「', '」', ' ']), NAME_MAX);
    if name.is_empty() || name == j.s("title") || ["없음", "그대로", "같음"].iter().any(|w| name.starts_with(w)) {
        return;
    }
    app.store.update_job_quiet(j.i("id"), json!({"title": name}));
    app.store.note_quiet(j.i("id"), &format!("이어 시킨 일에 맞춰 이름을 바꿨어요: {} → {name}", j.s("title")));
}

/// 멈춘 것으로 적는다. 화면과 알림은 저장소가 보낸다.
pub fn fail(app: &A, j: &Row, error: &str, text: &str) {
    let kept = tail(text, 4000);
    let mut f = json!({"status": "failed", "error": error, "finished": now(), "followup": null});
    if !kept.is_empty() {
        f["result_text"] = json!(kept);
    }
    app.store.update_job(j.i("id"), f);
    let more = if text.trim().is_empty() { String::new() } else { format!("{}\n\n", text.trim()) };
    quick::say(app, j, &format!("{more}{error}"), quick::End::Failed);
}

/// 왜 멈췄는지 쉬운 한 문장. 로그인이 풀린 것이면 카드로도 알린다.
pub fn reason(app: &A, j: &Row, c: &Choice, took: &Took, fail: Fail) -> String {
    let label = &c.pick.label;
    match fail {
        Fail::Login => {
            app.store.add_ask(NewAsk {
                kind: pc!("PC에서 직접").into(),
                title: format!("{} 에서 {label} 로그인이 필요해요", pc!("PC")),
                what: engines::login_text(app, c.engine.as_ref()),
                from: j.s("title").into(),
                job: Some(j.i("id")),
                blocking: false,
                timeout: None,
                ..Default::default()
            });
            engines::login_text(app, c.engine.as_ref())
        }
        Fail::Down if took.out.is_cut() => engines::down_text(c.engine.as_ref(), &took.out),
        Fail::Down if took.silent.is_some() => {
            format!("{label} 가 {}분 동안 아무 소식 없이 멈춰 있어서 끊었어요. '다시'를 누르면 이어서 해요.", took.silent.unwrap_or(0))
        }
        Fail::Down if took.mute || took.acted => format!("{} 답 없이 멈췄어요. '다시'를 누르면 이어서 해요.", super::ga(label)),
        Fail::Down => engines::down_text(c.engine.as_ref(), &took.out),
        Fail::Timeout => "너무 오래 걸려서 멈췄어요.".into(),
        _ if now() - took.began >= took.limit.as_secs_f64() - 5.0 => "너무 오래 걸려서 멈췄어요.".into(),
        _ => format!("작업이 끝까지 가지 못했어요.{}", why_line(&took.out.text)),
    }
}

/// AI 가 남긴 짧은 오류 글이 있으면 그 첫 줄만 덧붙인다. 진행 표시([단계 1])는 까닭이 아니다.
fn why_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("[단계")).unwrap_or("");
    if line.is_empty() || line.chars().count() > 160 {
        String::new()
    } else {
        format!(" ({line})")
    }
}

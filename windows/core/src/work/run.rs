//! 일 하나를 끝까지 데려간다: 맡은 AI 가 안 되면 다음 AI 에게 넘기고, 모두 한도면 풀릴 때까지 쉬게 한다(server/worker.py 의 _run).
use super::choose::{choose, soonest, Choice, NoAi};
use super::desk::{desk, Halt};
use super::finish::{self, Way};
use super::turn::{self, Before, Took};
use super::{ending, folders, ga, handoff, offline, quick, rest, steps};
use crate::app::A;
use crate::engines::{self, Fail};
use crate::store::Row;
use crate::util::*;
use crate::{kin, route, site};
use serde_json::{json, Value};

pub const AFTER_LIMIT: &str = "사용 한도 때문에 멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘.";
const LOST_FOLDER: &str = "작업 폴더가 이동했거나 바뀌었어요. ‘폴더 찾기’에서 다시 골라 주세요.";

pub fn run(app: &A, jid: i64, first: Result<Choice, NoAi>) {
    let mut tried: Vec<String> = vec![];
    let mut before: Option<Before> = None;
    let mut next = first;
    loop {
        let Some(j) = app.store.job(jid).filter(|j| j.s("status") == "running") else { return };
        if folders::missing(app, &j) {
            return ending::fail(app, &j, LOST_FOLDER, "");
        }
        if let Err(why) = kin::joint::prepare(app, &j) {
            return ending::fail(app, &j, why, "");
        }
        let c = match next {
            Ok(c) => c,
            Err(why) => return nobody(app, &j, why),
        };
        note_pick(app, &j, &c, before.as_ref());
        let more = choose(app, &j, &[tried.as_slice(), std::slice::from_ref(&c.pick.engine)].concat()).is_ok();
        let long = finishes(app, &j, &c);
        let way = if long { finish::drive(app, &j, &c, before.as_ref(), more) } else { Way::Took(Box::new(turn::take(app, &j, &c, before.as_ref(), more))) };
        if app.closing() {
            return; // 저장소를 그대로 두어 다시 켤 때 잇는다
        }
        // 도는 동안 바뀐 것(대화 번호, 단계)까지 다시 읽는다. 쉬려고 줄에 세운 사이에 그만둔 일도 있다
        let out = matches!(way, Way::Out);
        let Some(j) = app.store.job(jid).filter(|j| j.s("status") == "running" || out && j.s("status") == "queued") else { return };
        if let Some(halt) = desk(app).halted(jid) {
            return halted(app, &j, halt);
        }
        let took = match way {
            Way::Took(took) => *took,
            Way::Out => return,
            Way::Same(other) => {
                (next, before) = (Ok(*other), None);
                continue;
            }
            Way::Other(b) => {
                tried.push(c.pick.engine.clone());
                (next, before) = (choose(app, &j, &tried), Some(b));
                continue;
            }
        };
        if took.out.ok() {
            return match site::settle(app, &j, &took.out.text) {
                site::End::Done(done) => ending::finish(app, &j, &took, &done),
                site::End::Again(words) => overlapped(app, &j, &took, &words),
            };
        }
        let fail = took.out.fail.unwrap_or(Fail::Other);
        if took.out.is_cut() {
            return give_up(app, &j, &c, &took, fail, before.as_ref()); // 다른 AI 도 닿지 못한다. 연결되면 하던 데서 이어 한다
        }
        if fail == Fail::Limit {
            engines::limited(app, c.engine.as_ref(), &c.pick.model, &took.out);
            if let Some(other) = other_model(app, &j, &c, &took, &tried) {
                (next, before) = (Ok(other), None);
                continue;
            }
        }
        tried.push(c.pick.engine.clone());
        let crossing = matches!(fail, Fail::Limit | Fail::Login | Fail::Down) || c.engine.kind() != "claude_code";
        next = choose(app, &j, &tried); // 도는 사이 쉬게 된 AI 를 빼고 다시 고른다
        if next.is_err() || !crossing {
            return give_up(app, &j, &c, &took, fail, before.as_ref());
        }
        before = Some(hand_over(app, &j, &c, &took, fail));
    }
}

/// 다 될 때까지 확인하고 고치며 할까. 맡을 만큼 센 AI 가 아니면 알리고 보통 일로 한다.
fn finishes(app: &A, j: &Row, c: &Choice) -> bool {
    let (on, strong) = (finish::on(j), route::finishes(&c.pick.model));
    if on && !strong {
        app.store.note_quiet(j.i("id"), "지금 완주를 맡을 수 있는 AI가 없어서 일반 작업으로 진행해요.");
    }
    on && strong
}

/// 고친 것이 다른 작업과 겹쳤다. 같은 AI 가 하던 대화에서 겹침을 풀게 다시 줄에 세운다.
fn overlapped(app: &A, j: &Row, took: &Took, words: &str) {
    keep_text(app, j, took.words());
    app.store.update_job(j.i("id"), json!({"status": "queued", "step": 1, "error": null, "followup": words}));
}

/// 그 모델만의 한도였으면 같은 AI 의 다른 모델이 새 대화로 이어받는다. 이을 모델이 없으면 None.
fn other_model(app: &A, j: &Row, c: &Choice, took: &Took, tried: &[String]) -> Option<Choice> {
    if engines::resting(app, &c.pick.engine).is_some() {
        return None;
    }
    let next = choose(app, j, tried).ok().filter(|n| n.pick.engine == c.pick.engine && n.pick.model != c.pick.model)?;
    let jid = j.i("id");
    leave(app, j, c, took, Fail::Limit);
    let followup = if took.resumed { j.v("followup").clone() } else { Value::Null };
    app.store.update_job_quiet(jid, json!({"session_id": null, "followup": followup}));
    Some(next)
}

/// 맡은 AI 와 까닭을 일에 적는다.
fn note_pick(app: &A, j: &Row, c: &Choice, before: Option<&Before>) {
    let old = j.v("pick");
    let mut pick = json!(c.pick);
    if let Some(b) = before {
        pick["by"] = json!("handoff");
        pick["why"] = json!(format!("{} {} {} 이어받았어요.", ga(&b.label), b.why, ga(&c.pick.label)));
    }
    // 넘겨받은 AI 라는 표시는 이어 하기에도 남는다: 다음에 시킬 때 다시 고르게
    if before.is_some() || (c.pick.by == "resume" && truthy(&old["fell"])) {
        pick["fell"] = json!(true);
    }
    app.store.update_job_quiet(j.i("id"), json!({"pick": pick}));
}

fn nobody(app: &A, j: &Row, why: NoAi) {
    let jid = j.i("id");
    match why {
        NoAi::Resting(until) => back_in_line(app, j, until),
        NoAi::None(why) => {
            let any = engines::all().iter().any(|e| e.available());
            let error = if any { why } else { engines::missing_text() };
            ending::fail(app, j, &error, "");
            if !any {
                // 대화에는 "일로 맡겼어요"만 남아 있어, 처음 쓰는 사람은 까닭을 볼 곳이 없다
                let t = app.store.add_talk("hub", &error, true, json!({"job": jid}));
                app.store.set_talk(t, &error, true, true, None);
            }
        }
    }
}

/// 도는 중에 밖에서 멈춘 일. 바뀐 요청이나 바뀐 설정, 멈춰 둔 것은 자리를 비운 뒤(queue::after) 다시 줄에 세운다.
fn halted(app: &A, j: &Row, halt: Halt) {
    if halt != Halt::Cancel {
        return;
    }
    let jid = j.i("id");
    if super::has_result(j) && j.b("followup") {
        // 앞 결과는 그대로이므로 이어 시킨 것만 그만둔다
        let at = app.store.one("SELECT at FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", [jid]).map_or_else(now, |r| r.f("at"));
        let plan = app.store.drop_pending_followup_plan(j);
        app.store.update_job(jid, json!({"status": "done", "step": 4, "followup": null, "error": null, "hold": null, "finished": at, "plan": plan}));
        app.store.note(jid, "이어서 시킨 일을 그만두고 앞 결과를 그대로 두었어요.");
        crate::drafts::undone(&app.store, jid);
        return;
    }
    app.store.update_job(jid, json!({"status": "canceled", "finished": now(), "followup": null, "hold": null}));
    crate::lastask::forget(app, j, super::GAVE_UP);
    quick::say(app, j, "그만뒀어요.", quick::End::Canceled);
}

/// 다음 AI 에게 넘긴다: 까닭을 적고 넘김 파일을 남긴다.
fn hand_over(app: &A, j: &Row, c: &Choice, took: &Took, fail: Fail) -> Before {
    let jid = j.i("id");
    let broke = took.out.unpaid();
    let (long, short) = match fail {
        _ if broke => ("충전 잔액이 없어요", "한도에 도달해"),
        Fail::Limit => ("사용 한도에 도달했어요", "한도에 도달해"),
        Fail::Login => ("로그인이 풀렸어요", "로그인이 풀려"),
        Fail::Down if took.mute => ("답 없이 멈췄어요", "답 없이 멈춰"),
        Fail::Down => ("응답이 없어요", "응답이 없어"),
        _ => ("끝까지 하지 못했어요", "끝까지 하지 못해"),
    };
    app.store.note_quiet(jid, &format!("{}: {long}. 다음 AI가 이어서 해요.", c.pick.label));
    steps::failed(app, jid, fail, broke);
    if j.s("kind") != "review" {
        if !matches!(fail, Fail::Limit | Fail::Login | Fail::Down) {
            app.store.mark_job(jid, "failed", None);
        }
        leave(app, j, c, took, fail);
    }
    keep_text(app, j, took.words());
    Before { label: c.pick.label.clone(), fail, why: short }
}

fn leave(app: &A, j: &Row, c: &Choice, took: &Took, fail: Fail) {
    let empty = fail == Fail::Down && (took.mute || took.out.text.trim().is_empty());
    let word = match fail {
        _ if took.out.unpaid() => "billing",
        _ if empty && took.silent.is_none() && !took.out.is_cut() => "empty",
        f => f.name(),
    };
    let broken = handoff::Broken {
        label: &c.pick.label,
        model: &c.pick.model,
        fail: word,
        err: &took.out.why,
        text: took.words(),
        began: took.began,
        // 한도와 끊긴 인터넷은 풀린 뒤 같은 대화를 이어도 된다
        dead: j.os("session_id").filter(|_| fail != Fail::Limit && !took.out.is_cut()),
    };
    handoff::leave(app, j.i("id"), &broken);
}

/// 여기까지 한 말을 남긴다. 이번에 한 말이 없으면 앞서 남긴 것을 그대로 둔다. 완주는 나온 판을 기록에 담아 둔다.
fn keep_text(app: &A, j: &Row, text: &str) {
    if text.trim().is_empty() || finish::on(j) {
        return;
    }
    let skip = text.chars().count().saturating_sub(4000);
    let tail: String = text.chars().skip(skip).collect();
    app.store.update_job_quiet(j.i("id"), json!({"result_text": tail}));
}

/// 넘길 AI 가 없다. 한도 때문이면 풀릴 때까지 쉬고, 아니면 까닭을 적고 멈춘다.
fn give_up(app: &A, j: &Row, c: &Choice, took: &Took, fail: Fail, before: Option<&Before>) {
    let jid = j.i("id");
    let limited = before.is_some_and(|b| b.fail == Fail::Limit);
    if let Some((name, until)) = soonest(app, &route::Want::of_job(app, j)).filter(|_| fail == Fail::Limit || limited) {
        app.store.note_quiet(jid, &rest_line(c, took, fail, &name, until, before));
        keep_text(app, j, took.words());
        if j.s("kind") != "review" {
            leave(app, j, c, took, Fail::Limit);
        }
        return back_in_line(app, j, until);
    }
    if !matches!(fail, Fail::Login | Fail::Down) && j.s("kind") != "review" {
        app.store.mark_job(jid, "failed", None);
    }
    if j.s("kind") != "review" && fail != Fail::Login {
        leave(app, j, c, took, fail);
    }
    steps::failed(app, jid, fail, false);
    ending::fail(app, j, &ending::reason(app, j, c, took, fail), took.words());
    offline::record(app, jid, took, fail, before.is_none());
}

/// 풀리는 때까지 줄에서 기다리게 한다.
fn back_in_line(app: &A, j: &Row, until: f64) {
    let jid = j.i("id");
    let followup = match (j.os("followup"), j.b("session_id")) {
        (Some(f), _) => json!(f),
        (None, true) => json!(AFTER_LIMIT),
        _ => Value::Null,
    };
    app.store.update_job(jid, json!({"status": "queued", "step": 1, "error": null, "followup": followup}));
    rest::put(&app.store, jid, until);
    quick::waiting(app, j, until);
}

/// 왜 멈췄고 언제 이어서 하는지 한 줄.
fn rest_line(c: &Choice, took: &Took, fail: Fail, first: &str, until: f64, before: Option<&Before>) -> String {
    let when = fmt("%m월 %d일 %H:%M", until);
    let label = &c.pick.label;
    if took.out.unpaid() {
        return format!("{label} 충전 잔액이 없어 멈췄어요. {when}쯤 다시 해 봐요.");
    }
    if fail == Fail::Limit {
        return format!("{label} 사용 한도에 도달해 멈췄어요. {when}쯤 자동으로 이어서 해요.");
    }
    let first = engines::get(first).map(|e| e.label()).or(before.map(|b| b.label.clone())).unwrap_or_else(|| "앞 AI".into());
    format!("{label}에서 끝내지 못해 멈췄어요. {first} 한도가 풀리는 {when}쯤 자동으로 이어서 해요.")
}

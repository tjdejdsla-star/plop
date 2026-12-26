//! 메신저로 묻고 받는 것(server/schedule.py _ask_missed, _inbox, _forward, _ask_timeout, _wrap_quiet).
use super::row::{self, Booked};
use super::run::{self, AGENT, LABEL};
use super::when::say;
use super::{history, marks, talked};
use crate::prelude::*;
use crate::store::NewMsg;
use crate::{rules, talk, work};
use regex::Regex;
use rusqlite::params_from_iter;
use std::sync::LazyLock;

/// 놓친 예약을 "지금 할까요?"로 물어 두는 시간
const ASK_TTL: f64 = 7.0 * 86400.0;
/// 사람 없이 도는 차례가 물음에 이만큼 답을 못 받으면 그 차례를 건너뛴다
const ASK_SKIP: f64 = 1800.0;
const SEEN_KEY: &str = "sched_inbox";
const REPLIES_KEY: &str = "sched:talks";
const NOW: &str = "지금 하기";
const PASS: &str = "넘어가기";

fn tell(s: &Store, text: &str, kind: &str, level: Option<i64>) {
    s.msg_send(NewMsg { agent: AGENT.into(), text: text.into(), kind: kind.into(), label: Some(LABEL.into()), level, ..Default::default() });
}

/// 때를 놓친 한 번짜리: 그냥 버리지도, 뒤늦게 멋대로 하지도 않고 묻는다.
pub fn ask_missed(app: &A, b: &Booked, planned: f64) {
    let text = format!("{}에 하기로 한 \"{}\"을 {} 꺼져 있어 못 했어요. 지금 할까요?", say::time(planned, now()), rules::tidy(&b.text), pc!("PC 가"));
    let ask = app.store.msg_send(NewMsg {
        agent: AGENT.into(),
        text,
        kind: "ask".into(),
        options: json!([NOW, PASS]),
        wait: true,
        ttl: Some(ASK_TTL),
        label: Some(LABEL.into()),
        ..Default::default()
    });
    row::set_missed(&app.store, b.id, ask);
}

/// 메신저에서 plop 에게 쓴 말과 누른 보기를 받는다.
pub fn read(app: &A) {
    let s = &app.store;
    let after = int(&s.get(SEEN_KEY));
    for m in s.q("SELECT id, text, reply_to FROM msgs WHERE agent=? AND dir='out' AND id>? ORDER BY id LIMIT 20", (AGENT, after)) {
        s.set(SEEN_KEY, m.i("id")); // 같은 말이 두 번 일이 되지 않게 자리를 먼저 올린다
        let text = m.s("text").trim();
        let asked = m.oi("reply_to");
        match asked.and_then(|ask| row::missed(s).into_iter().find(|b| b.made["ask"] == ask)) {
            Some(b) => answered(app, &b, text),
            None if asked.is_some_and(|ask| s.n("SELECT COUNT(*) FROM msgs WHERE id=? AND kind='ask'", [ask]) > 0) => {} // 다른 조각이 낸 물음의 답
            None if !text.is_empty() => heard(app, text),
            None => {}
        }
    }
}

fn answered(app: &A, b: &Booked, text: &str) {
    let s = &app.store;
    if text.starts_with("지금") {
        run::fire(app, b, 0.0, true);
        row::finish(s, b.id, None);
        tell(s, &format!("\"{}\"을 지금 시작했어요.", rules::tidy(&b.text)), "", Some(5));
    // 내 답에 대한 대답이라 울리지 않는다
    } else {
        row::set_status(s, b, "cancelled", Some("놓친 뒤 넘어감"));
        tell(s, "넘어갔어요.", "", Some(5));
    }
}

fn heard(app: &A, text: &str) {
    let s = &app.store;
    let got = talked::handle(app, text, row::From { src: "hub", ..Default::default() });
    let rest = match got {
        Some(got) => {
            tell(s, &got.say, "", Some(5));
            got.rest
        }
        None => text.to_string(),
    };
    if rest.is_empty() {
        return;
    }
    let line = talk::Line { text: rest, src: "hub".into(), mode: "auto".into(), want: None, att: String::new(), here: json!({}) };
    match talk::take(app, line) {
        Ok(_) => tell(s, "받았어요. 대화와 일 목록에서 이어 갈게요.", "", Some(5)),
        Err(_) => tell(s, "방금 보낸 말을 받지 못했어요. 한 번 더 보내 주세요.", "", Some(4)),
    }
}

/// 예약한 물음의 답 자리를 적어 둔다. 껐다 켜도 남게 저장소에 둔다.
pub fn wait_reply(s: &Store, reply: i64, id: i64) {
    let mut all = s.get(REPLIES_KEY).as_object().cloned().unwrap_or_default();
    all.insert(reply.to_string(), json!(id));
    s.set(REPLIES_KEY, Value::Object(all));
}

/// 기다리던 답이 다 쓰였는지 살핀다. 답이 맺히면 대화가 바로 알려 주지만, 그사이 껐다 켰을 수 있다.
pub fn forward(app: &A) {
    for reply in app.store.get(REPLIES_KEY).as_object().into_iter().flatten().filter_map(|(k, _)| k.parse().ok()) {
        replied(app, reply);
    }
}

/// 예약한 말의 답이 맺혔다. 일로 맡겼으면 그 차례에 잇고, 대답이면 메신저로도 보낸다. 그래야 휴대폰에 알림이 간다.
pub fn replied(app: &A, reply: i64) {
    let s = &app.store;
    let mut all = s.get(REPLIES_KEY).as_object().cloned().unwrap_or_default();
    let Some(id) = all.get(&reply.to_string()).map(int) else { return };
    let r = s.one("SELECT text, done, failed FROM talk WHERE id=?", [reply]);
    if r.as_ref().is_some_and(|r| !r.b("done")) {
        return;
    }
    all.remove(&reply.to_string());
    s.set(REPLIES_KEY, Value::Object(all));
    let (Some(r), Some(b)) = (r, row::one(s, id)) else { return };
    let handed = talk::handed(s, reply);
    if !handed.jobs.is_empty() {
        run::tie(app, &b, reply, &handed.jobs);
    }
    // 받아 말하는 한 줄("바로 시작할게요")은 알리지 않는다. 끝나면 그 일이 알린다
    if !handed.whole && !r.s("text").is_empty() {
        tell(s, &format!("예약한 것: {}\n\n{}", b.text, head(r.s("text"), 6000)), if r.b("failed") { "alert" } else { "report" }, None);
    }
}

/// 사람 없이 도는 되풀이 차례가 물음에 오래 답을 못 받으면 그 차례만 건너뛴다.
pub fn give_up(app: &A) {
    let s = &app.store;
    let jobs = marks::recent(app, 100);
    if jobs.is_empty() {
        return;
    }
    let ids: Vec<String> = jobs.iter().map(|(j, _)| j.to_string()).collect();
    let m = vec!["?"; ids.len()].join(",");
    let sql = format!(
        "SELECT a.id ask, a.job_id job, j.parent parent FROM asks a JOIN jobs j ON j.id=a.job_id WHERE a.status='pending' AND a.created<?
         AND (a.job_id IN ({m}) OR j.parent IN ({m})) AND j.status IN ('planning','queued','running')"
    );
    let args = std::iter::once((now() - ASK_SKIP).to_string()).chain(ids.iter().cloned()).chain(ids.iter().cloned());
    for r in s.q(&sql, params_from_iter(args)) {
        let of = |job: i64| jobs.iter().find(|(j, _)| *j == job).copied();
        let Some((job, id)) = of(r.i("job")).or_else(|| of(r.i("parent"))) else { continue };
        let Some(b) = row::one(s, id).filter(|b| b.rule.repeats()) else { continue };
        s.decide(r.i("ask"), false, Some("예약한 일이라 답을 기다리지 않고 이번 차례를 건너뜀"));
        work::cancel(app, job);
        let note = format!("물음에 {}분 동안 답이 없어 이번 차례를 건너뜀", (ASK_SKIP / 60.0) as i64);
        row::set_note(s, b.id, &note);
        history::log(s, b.id, &note, &json!({"jobs": [job]}), false, true);
        s.changed();
    }
}

/// 조용한 예약의 결과가 "변화 없음"이면 알리지 않는다. 막았으면 true.
pub fn hush(app: &A, kind: &str, text: &str, extra: &Value) -> bool {
    static SAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(변화\s*없음|(달라진|바뀐)\s*(것|게|점)\s*(이\s*)?없)").unwrap());
    let same = |t: &str| SAME.is_match(t.trim().trim_start_matches(['#', '*', '-', '>', ' ']));
    let s = &app.store;
    let Some(job) = extra["id"].as_i64().filter(|_| kind == "done") else { return false };
    let Some(b) = marks::of_job(app, job).and_then(|id| row::one(s, id)).filter(|b| b.quiet) else { return false };
    let summary = s.one("SELECT summary FROM done WHERE job_id=? ORDER BY rowid DESC LIMIT 1", [job]);
    if !same(text) && !summary.is_some_and(|r| same(r.s("summary"))) {
        return false;
    }
    row::set_note(s, b.id, "달라진 것이 없어 알리지 않음");
    true
}

//! 알림 고르기(server/notice.py): 조용한 시간, 무엇을 폰으로 보낼지, 조용히 둔 프로젝트와 스레드. 값은 설정의 notify 에 있다.
//!
//! 등급: 1 답 기다림, 2 때 됨, 3 문제, 4 끝남, 5 조용한 보고, 6 소식. 1과 2는 조용한 시간에도 늘 보낸다.
//! 이 폴더는 고르기와 읽음만 안다. 보낼지 정하고 보내는 일은 push/ 가 한다.
pub mod presence;
pub mod seen;

use crate::prelude::*;
use std::sync::LazyLock;

pub const PIECE: Piece = Piece { name: "notice", routes, state, ..Piece::NONE };

const QUIET: &str = "23:00-07:00";
const QUIET_CHOICES: [&str; 4] = ["", "22:00-07:00", "23:00-07:00", "00:00-08:00"];
const PUSH_CHOICES: [&str; 3] = ["away", "always", "off"];
const SOUND_CHOICES: [&str; 3] = ["all", "ask", "off"];
const NEWS_VIEWS: [&str; 4] = ["alerts", "group", "brief", "off"];
static SPAN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^([01]\d|2[0-3]):([0-5]\d)-([01]\d|2[0-3]):([0-5]\d)$").expect("고정된 꼴"));

// ---------------------------------------------------------------- 조용한 시간
pub fn quiet_text() -> String {
    let v = &conf::get()["notify"]["quiet"];
    let text = if v.is_null() { QUIET } else { st(v) };
    if SPAN.is_match(text) {
        text.into()
    } else {
        String::new()
    }
}

pub fn quiet_at(at: f64) -> bool {
    within(&quiet_text(), &hm(at))
}

/// 자정을 넘는 시간("23:00-07:00")도 본다. 글자 차례가 곧 시각 차례다.
fn within(span: &str, hm: &str) -> bool {
    match span.split_once('-') {
        Some((a, b)) if a < b => a <= hm && hm < b,
        Some((a, b)) => hm >= a || hm < b,
        None => false,
    }
}

// ---------------------------------------------------------------- 고르기
/// 모르는 값은 기본으로 읽는다.
pub struct Prefs {
    pub done: String,
    pub problem: String,
    pub news: String,
    pub hide: bool,
    pub sound: String,
    pub outside: bool,
    /// 같은 일의 확인 카드는 10분에 한 번만 울리기
    pub ask_once: bool,
    pub news_view: String,
    pub fold: bool,
    pub projects: Vec<String>,
    pub threads: Vec<i64>,
    /// 내 차례만 받기로 한 기기
    pub only_mine: Vec<String>,
}

pub fn prefs() -> Prefs {
    let c = conf::get();
    let n = &c["notify"];
    let one_of = |k: &str, all: &[&str], or: &str| all.iter().find(|x| n[k] == **x).unwrap_or(&or).to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    Prefs {
        done: one_of("done", &PUSH_CHOICES, "away"),
        problem: one_of("problem", &PUSH_CHOICES, "away"),
        news: one_of("news", &PUSH_CHOICES, "away"),
        hide: truthy(&n["hide"]),
        sound: one_of("sound", &SOUND_CHOICES, "all"),
        outside: n["outside"] != false,
        ask_once: n["ask_once"] != false,
        news_view: one_of("news_view", &NEWS_VIEWS, "alerts"),
        fold: n["fold"] != false,
        projects: list(&n["mute"]["projects"]).iter().map(st).filter(|s| !s.trim().is_empty()).map(String::from).take(100).collect(),
        threads: list(&n["mute"]["threads"]).iter().map(int).filter(|n| *n > 0).take(200).collect(),
        only_mine: n["take"].as_object().into_iter().flatten().filter(|(_, v)| *v == "me").map(|(k, _)| k.clone()).collect(),
    }
}

/// 알림이 어느 프로젝트와 스레드의 것인가. 스레드가 적혀 있지 않으면 끝남과 멈춤은 일 번호, 물음은 물음 번호로 찾는다.
pub fn place(s: &Store, kind: &str, extra: &Value) -> (Option<String>, Option<i64>) {
    let name = |r: &Row| ["project", "cand", "topic"].iter().find_map(|k| r.os(k)).map(String::from);
    if let Some(r) = s.one("SELECT id, project, cand FROM threads WHERE id=?", [int(&extra["thread"])]) {
        return (name(&r), r.oi("id"));
    }
    let id = || extra["id"].as_i64();
    let job = match kind {
        "ask" => id().and_then(|a| s.one("SELECT job_id FROM asks WHERE id=?", [a])).and_then(|r| r.oi("job_id")),
        "done" | "failed" => id(),
        _ => extra["job"].as_i64(),
    };
    let Some(job) = job else { return (None, None) };
    if let Some(r) = s.one("SELECT t.id, t.project, t.cand FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=?", [job]) {
        return (name(&r), r.oi("id"));
    }
    (s.one("SELECT topic FROM jobs WHERE id=?", [job]).and_then(|r| name(&r)), None)
}

impl Prefs {
    /// 그 등급을 언제 알릴지 고른 값(away·always·off). 내 차례와 조용한 보고는 고르는 칸이 없다.
    pub fn when(&self, level: i64) -> Option<&str> {
        match level {
            3 => Some(&self.problem),
            4 => Some(&self.done),
            6 => Some(&self.news),
            _ => None,
        }
    }

    /// 조용히 둔 곳의 알림인가. 내 차례(등급 1과 2)는 조용히 두지 않는다.
    pub fn muted(&self, level: i64, (project, thread): &(Option<String>, Option<i64>)) -> bool {
        level > 2 && (thread.is_some_and(|t| self.threads.contains(&t)) || project.as_ref().is_some_and(|p| self.projects.contains(p)))
    }
}

// ---------------------------------------------------------------- 화면
pub fn now_state(app: &A) -> Value {
    let p = prefs();
    json!({"quiet": quiet_at(now()), "span": quiet_text(), "push": crate::push::status(app), "done": p.done, "problem": p.problem, "news": p.news,
        "hide": p.hide, "news_view": p.news_view, "fold": p.fold, "mute": {"projects": p.projects, "threads": p.threads},
        "viewing": presence::viewing(app), "sound": p.sound, "outside": p.outside, "ask_once": p.ask_once, "ai_hook": crate::terminal_ai::state(app)})
}

fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("notice".into(), now_state(app));
}

fn routes(r: &mut Router) {
    r.post("/notify/settings", r_settings);
    r.post("/notify/mute", r_mute);
    r.post("/push/device", r_device);
    r.get("/push/device", r_device_get);
}

/// 고른 값 하나를 확인한다. 받을 수 없으면 까닭.
fn check(k: &str, v: &Value) -> Result<(), Bad> {
    let one_of = |all: &[&str]| all.iter().any(|x| v == *x);
    match k {
        "news_view" if !one_of(&NEWS_VIEWS) => bad(400, "news_view 는 group·brief·off 가운데 하나여야 해요."),
        "sound" if !one_of(&SOUND_CHOICES) => bad(400, "sound 는 all·ask·off 가운데 하나여야 해요."),
        "quiet" if !one_of(&QUIET_CHOICES) => bad(400, "quiet 은 '', '22:00-07:00', '23:00-07:00', '00:00-08:00' 가운데 하나여야 해요."),
        "done" | "problem" | "news" if !one_of(&PUSH_CHOICES) => bad(400, format!("{k} 는 away·always·off 가운데 하나여야 해요.")),
        "fold" | "outside" | "hide" | "ask_once" if !v.is_boolean() => bad(400, format!("{k} 는 true 나 false 여야 해요.")),
        _ => Ok(()),
    }
}

fn save(app: &A, part: Value) -> Result<(), Bad> {
    conf::patch("notify", part).map_err(|e| Bad::new(500, e))?;
    app.store.changed();
    Ok(())
}

/// 이름이 바뀐 프로젝트를 조용히 둔 것도 새 이름으로 옮긴다.
pub fn project_renamed(from: &str, to: &str) -> Result<(), String> {
    let p = prefs();
    if !p.projects.iter().any(|x| x == from) {
        return Ok(());
    }
    let mut projects: Vec<String> = p.projects.into_iter().filter(|x| x != from && x != to).collect();
    projects.push(to.into());
    conf::patch("notify", json!({"mute": {"projects": projects, "threads": p.threads}}))
}

fn r_settings(app: &A, rq: &Rq) -> Res {
    const KEYS: [&str; 10] = ["quiet", "done", "problem", "news", "hide", "sound", "outside", "news_view", "fold", "ask_once"];
    let mut b = rq.body()?;
    b.retain(|k, _| KEYS.contains(&k.as_str()));
    if b.is_empty() {
        return bad(400, "quiet·done·problem·news·hide·sound·outside·news_view·fold·ask_once 가운데 하나는 있어야 해요.");
    }
    b.iter().try_for_each(|(k, v)| check(k, v))?;
    save(app, Value::Object(b))?;
    Ok(now_state(app).into())
}

fn r_mute(app: &A, rq: &Rq) -> Res {
    let b = rq.json()?;
    let on = match &b["on"] {
        Value::Null => true,
        Value::Bool(on) => *on,
        _ => return bad(400, "on 은 true 나 false 여야 해요."),
    };
    let given = |k: &str| !b[k].is_null() && b[k] != "";
    let p = prefs();
    let (mut projects, mut threads) = (p.projects, p.threads);
    if given("project") {
        let name = head(&one_line(b["project"].as_str().map(String::from).unwrap_or_else(|| b["project"].to_string()).as_str()), 60);
        projects.retain(|x| *x != name);
        projects.extend(on.then_some(name));
    } else if given("thread") {
        let n = int(&b["thread"]);
        if n <= 0 {
            return bad(400, "thread 는 줄 번호여야 해요.");
        }
        threads.retain(|x| *x != n);
        threads.extend(on.then_some(n));
    } else {
        return bad(400, "project 나 thread 가 있어야 해요.");
    }
    save(app, json!({"mute": {"projects": projects, "threads": threads}}))?;
    Ok(now_state(app).into())
}

/// 이 기기는 내 차례만 받기.
fn r_device(app: &A, rq: &Rq) -> Res {
    let b = rq.json()?;
    let id = head([&b["device"], &b["token"]].into_iter().map(st).find(|s| !s.is_empty()).unwrap_or("").trim(), 200);
    if id.is_empty() {
        return bad(400, "device 가 없어요.");
    }
    let take = st(&b["take"]);
    if !["all", "me"].contains(&take) {
        return bad(400, "take 는 all 이나 me 여야 해요.");
    }
    let mut mine = prefs().only_mine;
    mine.retain(|x| *x != id);
    mine.extend((take == "me").then(|| id.clone()));
    let kept: Map<String, Value> = mine.iter().rev().take(20).rev().map(|k| (k.clone(), "me".into())).collect();
    save(app, json!({"take": kept}))?;
    Ok(json!({"ok": true, "device": id, "take": take}).into())
}

fn r_device_get(_: &A, rq: &Rq) -> Res {
    let id = head(rq.q("device").unwrap_or("").trim(), 200);
    if id.is_empty() {
        return bad(400, "device 가 없어요.");
    }
    let take = if prefs().only_mine.contains(&id) { "me" } else { "all" };
    Ok(json!({"device": id, "take": take}).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_time_may_cross_midnight() {
        for (span, hm, want) in [
            ("23:00-07:00", "23:00", true),
            ("23:00-07:00", "06:59", true),
            ("23:00-07:00", "07:00", false),
            ("00:00-08:00", "03:00", true),
            ("00:00-08:00", "08:00", false),
            ("", "03:00", false),
        ] {
            assert_eq!(within(span, hm), want, "{span} {hm}");
        }
    }

    #[test]
    fn wrong_choices_are_refused_with_a_reason() {
        assert!(check("done", &json!("always")).is_ok());
        assert_eq!(check("done", &json!("loud")).unwrap_err().msg, "done 는 away·always·off 가운데 하나여야 해요.");
        assert!(check("hide", &json!(1)).is_err() && check("quiet", &json!("01:00-02:00")).is_err());
        assert!(check("quiet", &json!("")).is_ok());
    }

    #[test]
    fn each_level_has_its_own_choice_and_my_turn_has_none() {
        let mut p = prefs();
        (p.problem, p.done, p.news) = ("away".into(), "off".into(), "always".into());
        assert_eq!([1, 2, 3, 4, 5, 6].map(|level| p.when(level)), [None, None, Some("away"), Some("off"), None, Some("always")]);
    }

    #[test]
    fn my_turn_is_never_muted() {
        let mut p = prefs();
        (p.projects, p.threads) = (vec!["여행".into()], vec![3]);
        assert!(p.muted(4, &(Some("여행".into()), None)) && p.muted(3, &(None, Some(3))));
        assert!(!p.muted(1, &(Some("여행".into()), Some(3))) && !p.muted(4, &(Some("집".into()), Some(4))) && !p.muted(4, &(None, None)));
    }

    #[test]
    fn an_alert_finds_its_thread_through_its_job() {
        let s = crate::store::memory_store();
        crate::threads::tables(&s);
        let job = s.add_job(crate::store::NewJob { title: "일".into(), ..Default::default() });
        let thread = crate::threads::open(&s, Some("여행"), "표 찾기");
        crate::threads::attach(&s, "job", job, thread);
        assert_eq!(place(&s, "done", &json!({"id": job})), (Some("여행".into()), Some(thread)));
        assert_eq!(place(&s, "turn", &json!({"id": 99, "thread": thread})), (Some("여행".into()), Some(thread)));
        assert_eq!(place(&s, "msg", &json!({"id": 1})), (None, None));
    }
}

//! 알림 하나를 폰으로 보낼지, 무엇을 보일지 정한다(server/channels/apns.py 의 plan, words). 바깥에 묻지 않는 셈만 한다.
use super::gate::{self, Gate, OUTSIDE};
use crate::link::mail::Note;
use crate::notice::Prefs;
use crate::prelude::*;
use std::collections::{BTreeMap, HashSet};

/// 끝난 일이 이 시간 안에 이만큼 모이면 한 장으로 합친다.
const BATCH: (f64, usize) = (120.0, 3);

/// 저장소가 알린 것. kind: ask, turn(스레드가 내 차례), done, failed, msg, clear, test, night(밤사이 모은 것)
#[derive(Debug, PartialEq)]
pub struct Event {
    pub kind: String,
    pub title: String,
    pub text: String,
    pub extra: Value,
}

impl Event {
    pub fn level(&self) -> i64 {
        let given = int(&self.extra["level"]);
        if given > 0 {
            given
        } else if self.kind == "msg" {
            6
        } else {
            4
        }
    }
}

/// 알릴 때의 형편.
pub struct Around {
    pub now: f64,
    /// 이 PC 를 한동안 만지지 않았나
    pub away: bool,
    /// 누가 화면을 보고 있나
    pub watching: bool,
    pub quiet: bool,
    /// 어느 프로젝트와 스레드의 일인가
    pub place: (Option<String>, Option<i64>),
    /// 확인 카드를 같은 일로 묶는 열쇠(again.rs)
    pub same: Option<String>,
    /// 같은 일로 조금 앞에 울려서, 소리 없이 앞 알림만 바꿔 쓴다
    pub hush: bool,
    pub prefs: Prefs,
}

/// 앞서 보낸 것의 기억. 다시 켜면 비운다.
#[derive(Default)]
pub struct Memory {
    gate: Gate,
    /// 조금 앞에 끝난 일들(때, 제목)
    finished: Vec<(f64, String)>,
    /// 조용한 시간에 모아 둔 것: 종류 → 수
    held: BTreeMap<String, usize>,
    /// 곧 닫힌다고 알린 허용 카드
    pub warned: HashSet<i64>,
    pub was_quiet: bool,
    /// 켜진 뒤 기다리는 카드를 살핀 적이 있나
    pub looked: bool,
}

/// 보내기로 한 것.
pub struct Letter {
    pub note: Note,
    pub level: i64,
    pub key: String,
}

/// 보내지 않은 까닭. 기록에 남는다.
#[derive(Debug, PartialEq)]
pub struct Skip {
    pub why: &'static str,
    pub key: Option<String>,
}

fn no<T>(why: &'static str) -> Result<T, Skip> {
    Err(Skip { why, key: None })
}

/// 잠금 화면에 보일 한 줄.
fn line(s: &str, n: usize) -> String {
    cut(&one_line(s.lines().next().unwrap_or("")), n)
}

impl Memory {
    /// 조용한 시간이 끝났다. 모아 둔 것이 있으면 한 장.
    pub fn night(&mut self) -> Option<Event> {
        let held = std::mem::take(&mut self.held);
        let of = |k: &str| held.get(k).copied().unwrap_or(0);
        let rest = held.values().sum::<usize>() - of("done") - of("failed");
        let parts: Vec<String> = [("끝난 일", of("done")), ("멈춘 일", of("failed")), ("다른 소식", rest)]
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| format!("{k} {n}개"))
            .collect();
        let extra = json!({"level": 4, "nid": "night", "open": "projects"});
        (!parts.is_empty()).then(|| Event { kind: "night".into(), title: "밤사이 소식".into(), text: format!("밤사이 {}", parts.join(" · ")), extra })
    }

    /// 짧은 사이에 끝난 일이 많으면 한 장으로 묶은 (제목, 본문).
    fn batch(&mut self, title: &str, at: f64) -> Option<(String, String)> {
        self.finished.retain(|(was, _)| at - was < BATCH.0);
        self.finished.push((at, line(title, 40)));
        let n = self.finished.len();
        let last: Vec<&str> = self.finished[n.saturating_sub(3)..].iter().map(|(_, t)| t.as_str()).collect();
        (n >= BATCH.1).then(|| (format!("끝난 일 {n}개"), last.join(" · ")))
    }
}

/// 보낼 것을 정한다. 보내지 않으면 까닭.
pub fn plan(m: &mut Memory, ev: &Event, a: &Around) -> Result<Letter, Skip> {
    let level = ev.level();
    match ev.kind.as_str() {
        "clear" => return clear(ev),
        "night" => return Ok(Letter { note: write(ev, a, "night", None), level, key: String::new() }),
        _ => may_ring(ev, a)?,
    }
    let (from, text) = if ev.kind == "msg" { (st(&ev.extra["agent"]), &ev.text) } else { (ev.kind.as_str(), &ev.title) };
    let key = a.same.clone().unwrap_or_else(|| gate::key(a.place.1, from, text, a.now));
    let skip = |why| Skip { why, key: Some(key.clone()) };
    let asked = gate::Ask { kind: &ev.kind, level, extra: &ev.extra, text: &ev.text, at: a.now, all_news: a.prefs.news == "always" };
    m.gate.check(&key, &asked).map_err(skip)?;
    chosen(m, ev, a).map_err(skip)?;
    let batch = if ev.kind == "done" { m.batch(&ev.title, a.now) } else { None };
    m.gate.mark(&key, &ev.kind, level, a.now);
    Ok(Letter { note: write(ev, a, &key, batch), level, key })
}

/// 한쪽에서 확인한 알림을 폰에서도 지운다.
fn clear(ev: &Event) -> Result<Letter, Skip> {
    let nids: Vec<String> = ev.extra["nids"].as_array().into_iter().flatten().map(|n| head(st(n), 64)).take(20).collect();
    if nids.is_empty() {
        return no("지울 것 없음");
    }
    let data = json!({"clear": nids}).as_object().cloned().unwrap_or_default();
    Ok(Letter { note: Note { silent: true, level: Some("passive"), data, ..Note::default() }, level: 0, key: String::new() })
}

/// 지금 폰을 울려도 되는 알림인가.
fn may_ring(ev: &Event, a: &Around) -> Result<(), Skip> {
    let level = ev.level();
    match () {
        _ if ev.kind == "test" => Ok(()),
        _ if a.prefs.muted(level, &a.place) => no("음소거"),
        _ if a.watching => no("화면 보는 중"),
        _ if truthy(&ev.extra["quick"]) || level == 5 && !truthy(&ev.extra["rewrite"]) => no("조용한 보고"),
        _ if ev.kind == "msg" && level >= 3 && !a.prefs.outside && OUTSIDE.contains(&st(&ev.extra["agent"])) => no("밖 AI 알림 끔"),
        _ => Ok(()),
    }
}

/// 설정에서 고른 대로. 조용한 시간의 것은 모아 두었다가 아침에 한 장으로 보낸다.
fn chosen(m: &mut Memory, ev: &Event, a: &Around) -> Result<(), &'static str> {
    let Some(pick) = a.prefs.when(ev.level()) else { return Ok(()) };
    match pick {
        "off" => Err("설정에서 끔"),
        "away" if !a.away => Err(pc!("PC 쓰는 중")),
        _ if a.quiet => {
            *m.held.entry(ev.kind.clone()).or_default() += 1;
            Err("조용한 시간")
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- 글
/// 잠금 화면에 보일 제목과 본문. 명령 원문과 경로는 쓰지 않는다.
fn words(ev: &Event) -> (String, String) {
    let title = |n| line(&ev.title, n);
    match ev.kind.as_str() {
        "ask" => {
            let say = line(st(&ev.extra["say"]), 160);
            let or = if truthy(&ev.extra["mac"]) { pc!("PC 앞에서 직접 해야 하는 일이에요") } else { "허용하거나 거절해 주세요" };
            let say = if say.is_empty() { or.into() } else { say };
            let name = if truthy(&ev.extra["closing"]) { "5분 뒤 닫혀요" } else { "내 차례예요" };
            // 폰이 받는 칸은 제목과 본문 둘뿐이라 무엇을 묻는지는 본문 첫 줄에 둔다
            (name.into(), [title(60), say].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))
        }
        "done" => {
            let text = line(&ev.text, 100);
            ("끝났어요".into(), if text.is_empty() { title(60) } else { format!("{} · {text}", title(60)) })
        }
        "failed" => ("멈춘 일이 있어요".into(), title(120)),
        "test" => ("테스트 알림이에요".into(), "아이폰 푸시가 제대로 와요".into()),
        "night" => (ev.title.clone(), ev.text.clone()),
        _ => (if ev.title.is_empty() { "플롭".into() } else { title(60) }, line(&ev.text, 180)),
    }
}

/// 잠금 화면엔 내용 가리기. 무엇이 왔는지만 보인다.
pub fn hidden(kind: &str, title: String) -> (String, String) {
    let (a, b) = match kind {
        "ask" => ("내 차례예요", "plop 에서 확인해 주세요"),
        "done" if title.starts_with("끝난 일 ") => return (title, String::new()),
        "done" => ("끝났어요", ""),
        "failed" => ("멈춘 일이 있어요", ""),
        "test" => ("테스트 알림이에요", ""),
        _ => ("plop", "새 소식이 있어요"),
    };
    (a.into(), b.into())
}

/// 폰 앱이 미리 알려 둔 단추 묶음의 이름. 앱에 적힌 이름이라 바꾸지 않는다.
fn buttons(ev: &Event) -> Option<&'static str> {
    match ev.kind.as_str() {
        // 마지막 확인은 적힌 것을 다 보고 답한다
        "ask" => (!truthy(&ev.extra["mac"]) && ev.extra["kind"] != crate::lastask::KIND && ev.extra["kind"] != crate::choice::KIND).then_some("HUB_ASK"),
        "failed" => Some("HUB_FAILED"),
        "done" => Some("HUB_DONE"),
        "msg" if truthy(&ev.extra["waiting"]) => Some("HUB_MSG_TEXT_ONLY"),
        "msg" if ev.level() == 2 => Some("HUB_REMIND"),
        _ => None,
    }
}

/// 앱에 들어 있는 소리. 등급마다 다르다.
fn sound(level: i64, chosen: &str) -> Option<&'static str> {
    let name = match level {
        1 => "plop-n1.caf",
        2 => "plop-n2.caf",
        3 => "plop-n3.caf",
        4 => "plop-n4.caf",
        6 => "default",
        _ => return None,
    };
    (chosen == "all" || chosen == "ask" && level <= 2).then_some(name)
}

/// 폰이 알림을 쌓는 묶음.
fn pile(ev: &Event) -> String {
    match (ev.kind.as_str(), ev.level()) {
        ("msg", 1) => format!("agent-{}", line(&ev.title, 40)),
        ("msg", 4 | 6) => "news".into(),
        ("night", _) => "report".into(),
        (_, level) => ["report", "ask", "remind", "trouble", "done", "report", "news"].get(level as usize).unwrap_or(&"report").to_string(),
    }
}

/// 같은 값이면 폰의 앞 알림을 바꾼다. Apple 로 가는 머리글에 들어가므로 영문과 숫자만, 64자까지.
fn tag(key: &str, nid: &str) -> String {
    let name = if key.starts_with("t:") || key.starts_with("j:") { key } else { nid };
    if name.is_ascii() && name.len() <= 64 {
        name.into()
    } else {
        sha256_hex(name.as_bytes())[..32].into()
    }
}

/// `to` 를 모르는 앞 판의 앱에 줄 자리. 그 앱은 모르는 자리를 받으면 첫 화면만 열므로, 글이면 보낸 이(번호는 msgID 로 간다)를 적는다.
fn older(to: &str, agent: &str) -> String {
    let known = ["ask", "thread", "job", "done", "set", "keys", "projects", "talk"].contains(&to.split(':').next().unwrap_or(""));
    match agent {
        _ if known || to.is_empty() => to.into(),
        "" => "talk".into(),
        _ => format!("agent:{agent}"),
    }
}

fn write(ev: &Event, a: &Around, key: &str, batch: Option<(String, String)>) -> Note {
    let (level, many) = (ev.level(), batch.is_some());
    let (title, body) = batch.unwrap_or_else(|| words(ev));
    let (title, body) = if a.prefs.hide && ev.kind != "night" { hidden(&ev.kind, title) } else { (title, body) };
    let (project, thread) = &a.place;
    let nid = if many { "done-batch" } else { st(&ev.extra["nid"]) };
    // 묶은 것은 마지막 일의 스레드를 연다. 앱의 왼쪽 목록에 다른 스레드의 점이 함께 보인다
    let to = if many { thread.map_or("projects".into(), |t| format!("thread:{t}")) } else { st(&ev.extra["open"]).to_string() };
    let old = older(&to, st(&ev.extra["agent"]));
    let mut data = json!({"level": level, "nid": nid, "open": old});
    let mut put = |k: &str, v: Value| {
        if !v.is_null() {
            data[k] = v;
        }
    };
    put("to", json!((old != to).then_some(to)));
    put("project", json!(project.as_ref().map(|p| head(p, 60))));
    if !many {
        put("threadID", json!(thread));
        let id = ev.extra["id"].clone();
        match ev.kind.as_str() {
            "ask" => put("askID", id),
            "done" | "failed" => put("jobID", id),
            "msg" => {
                put("msgID", id);
                put("agent", ev.extra["agent"].clone());
            }
            _ => {}
        }
    }
    put("category", json!(buttons(ev)));
    if ev.kind == "ask" && buttons(ev).is_some() && ev.extra["two"] == true {
        put("category2", json!("HUB_ASK_TWO")); // 이번만이 따로 없는 카드. 이 이름을 모르는 앱은 위의 것을 쓴다
    }
    put("sound", json!(sound(level, &a.prefs.sound).filter(|_| !a.hush)));
    Note {
        title,
        body,
        level: Some(if level == 5 || a.hush { "passive" } else { "active" }),
        thread: Some(pile(ev)),
        collapse: Some(tag(if many { "" } else { key }, nid)),
        data: data.as_object().cloned().unwrap_or_default(),
        ..Note::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: &str, title: &str, text: &str, extra: Value) -> Event {
        Event { kind: kind.into(), title: title.into(), text: text.into(), extra }
    }

    fn done(id: i64) -> Event {
        ev("done", &format!("일 {id}"), "다 했어요", json!({"id": id, "level": 4, "open": format!("done:{id}"), "nid": format!("done-{id}")}))
    }

    /// 자리를 비운 낮.
    fn out(now: f64, thread: Option<i64>) -> Around {
        let prefs = Prefs {
            done: "away".into(),
            problem: "away".into(),
            news: "away".into(),
            hide: false,
            sound: "all".into(),
            outside: true,
            ask_once: true,
            news_view: "alerts".into(),
            fold: true,
            projects: vec![],
            threads: vec![],
            only_mine: vec![],
        };
        Around { now, away: true, watching: false, quiet: false, place: (None, thread), same: None, hush: false, prefs }
    }

    fn why(m: &mut Memory, ev: &Event, a: &Around) -> &'static str {
        plan(m, ev, a).err().map(|s| s.why).unwrap_or("보냄")
    }

    #[test]
    fn a_finished_job_tells_its_name_and_where_to_open() {
        let a = Around { place: (Some("여행".into()), Some(3)), ..out(1000.0, None) };
        let l = plan(&mut Memory::default(), &done(7), &a).unwrap();
        assert_eq!((l.note.title.as_str(), l.note.body.as_str()), ("끝났어요", "일 7 · 다 했어요"));
        assert_eq!((l.note.collapse.as_deref(), l.note.thread.as_deref()), (Some("t:3"), Some("done")));
        let want = json!({"level": 4, "nid": "done-7", "open": "done:7", "project": "여행", "threadID": 3, "jobID": 7, "category": "HUB_DONE", "sound": "plop-n4.caf"});
        assert_eq!(Value::Object(l.note.data), want);
    }

    #[test]
    fn a_question_shows_what_is_asked_but_not_the_command() {
        let e = ev("ask", "파일을 지워도 될까요", "rm -rf x", json!({"id": 5, "level": 1, "open": "ask:5", "nid": "ask-5", "say": "임시 파일을 지워요"}));
        let l = plan(&mut Memory::default(), &e, &out(0.0, None)).unwrap();
        assert_eq!((l.note.title.as_str(), l.note.body.as_str()), ("내 차례예요", "파일을 지워도 될까요\n임시 파일을 지워요"));
        assert_eq!((l.note.collapse.as_deref(), &l.note.data["askID"], &l.note.data["category"]), (Some("ask-5"), &json!(5), &json!("HUB_ASK")));
        let again = Around { same: Some("j:9".into()), hush: true, ..out(0.0, None) };
        let l = plan(&mut Memory::default(), &e, &again).unwrap();
        assert_eq!(
            (l.note.level, l.note.collapse.as_deref(), l.note.data.get("sound")),
            (Some("passive"), Some("j:9"), None),
            "같은 일이면 소리 없이 앞 알림을 바꾼다"
        );
        let hide = Around { prefs: Prefs { hide: true, ..out(0.0, None).prefs }, ..out(0.0, None) };
        assert_eq!(plan(&mut Memory::default(), &e, &hide).unwrap().note.body, "plop 에서 확인해 주세요");
    }

    #[test]
    fn a_thread_waiting_for_me_opens_that_thread() {
        let e = ev("turn", "제주 숙소", "어느 곳이 좋은지 골라 주세요", json!({"id": 7, "level": 1, "thread": 3, "open": "thread:3", "nid": "turn-3"}));
        let l = plan(&mut Memory::default(), &e, &Around { away: false, ..out(0.0, Some(3)) }).unwrap();
        assert_eq!((l.note.title.as_str(), l.note.body.as_str()), ("제주 숙소", "어느 곳이 좋은지 골라 주세요"));
        assert_eq!((l.note.collapse.as_deref(), l.note.thread.as_deref()), (Some("t:3"), Some("ask")));
        assert_eq!(Value::Object(l.note.data), json!({"level": 1, "nid": "turn-3", "open": "thread:3", "threadID": 3, "sound": "plop-n1.caf"}));
    }

    #[test]
    fn nothing_rings_while_someone_is_watching_or_using_the_pc() {
        let m = &mut Memory::default();
        assert_eq!(why(m, &done(1), &Around { watching: true, ..out(0.0, None) }), "화면 보는 중");
        assert_eq!(why(m, &done(1), &Around { away: false, ..out(0.0, None) }), pc!("PC 쓰는 중"));
        let ask = ev("ask", "질문", "", json!({"id": 1, "level": 1}));
        assert_eq!(why(m, &ask, &Around { away: false, quiet: true, ..out(0.0, None) }), "보냄");
        let test = ev("test", "", "", json!({"level": 2}));
        assert_eq!(why(m, &test, &Around { watching: true, ..out(0.0, None) }), "보냄");
        assert_eq!(why(m, &ev("msg", "비서", "조용히", json!({"level": 5, "agent": "x"})), &out(0.0, None)), "조용한 보고");
    }

    #[test]
    fn quiet_hours_are_gathered_into_one_note() {
        let mut m = Memory::default();
        let night = Around { quiet: true, ..out(0.0, None) };
        assert_eq!(why(&mut m, &done(1), &night), "조용한 시간");
        assert_eq!(why(&mut m, &done(2), &night), "조용한 시간");
        assert_eq!(why(&mut m, &ev("failed", "일", "", json!({"id": 3, "level": 3})), &night), "조용한 시간");
        let e = m.night().unwrap();
        assert_eq!(e.text, "밤사이 끝난 일 2개 · 멈춘 일 1개");
        let l = plan(&mut m, &e, &out(0.0, None)).unwrap();
        assert_eq!((l.note.title.as_str(), l.note.collapse.as_deref(), &l.note.data["open"]), ("밤사이 소식", Some("night"), &json!("projects")));
        assert_eq!(m.night(), None);
    }

    #[test]
    fn an_older_app_still_gets_a_place_it_knows() {
        let open = |to: &str| {
            let e = ev("msg", "plop", "글", json!({"id": 9, "level": 2, "agent": "plop", "open": to}));
            let d = plan(&mut Memory::default(), &e, &out(0.0, None)).unwrap().note.data;
            (d["open"].clone(), d.get("to").cloned())
        };
        assert_eq!(open("thread:3"), (json!("thread:3"), None));
        assert_eq!(open("set:ai"), (json!("set:ai"), None));
        assert_eq!(open("memo:m5"), (json!("agent:plop"), Some(json!("memo:m5"))));
        assert_eq!(open("msg:9"), (json!("agent:plop"), Some(json!("msg:9"))));
    }

    #[test]
    fn many_results_at_once_become_one() {
        let mut m = Memory::default();
        assert_eq!(plan(&mut m, &done(1), &out(0.0, Some(1))).unwrap().note.title, "끝났어요");
        plan(&mut m, &done(2), &out(30.0, Some(2))).unwrap();
        let l = plan(&mut m, &done(3), &out(60.0, Some(3))).unwrap();
        assert_eq!((l.note.title.as_str(), l.note.body.as_str()), ("끝난 일 3개", "일 1 · 일 2 · 일 3"));
        assert_eq!((l.note.collapse.as_deref(), &l.note.data["open"], l.note.data.get("jobID")), (Some("done-batch"), &json!("thread:3"), None));
    }

    #[test]
    fn a_name_that_cannot_be_a_header_is_changed_to_letters() {
        assert_eq!(tag("s:x", "done-7"), "done-7");
        assert_eq!(tag("t:3", "done-7"), "t:3");
        let t = tag("s:x", "done-아침 정리");
        assert!(t.is_ascii() && t.len() == 32);
    }

    #[test]
    fn settings_choose_what_rings_and_sounds() {
        let with = |f: fn(&mut Prefs)| {
            let mut a = out(0.0, None);
            f(&mut a.prefs);
            a
        };
        assert_eq!(why(&mut Memory::default(), &done(1), &with(|p| p.done = "off".into())), "설정에서 끔");
        let e = ev("msg", "Codex", "끝", json!({"level": 4, "agent": "codex", "id": 1}));
        assert_eq!(why(&mut Memory::default(), &e, &with(|p| p.outside = false)), "밖 AI 알림 끔");
        assert_eq!(why(&mut Memory::default(), &e, &out(0.0, None)), "보냄");
        let quiet = plan(&mut Memory::default(), &done(1), &with(|p| p.sound = "ask".into())).unwrap();
        assert_eq!(quiet.note.data.get("sound"), None);
    }

    #[test]
    fn a_checked_alert_is_cleared_on_the_phone_too() {
        let l = plan(&mut Memory::default(), &ev("clear", "", "", json!({"nids": ["done-1"]})), &out(0.0, None)).unwrap();
        assert!(l.note.silent);
        assert_eq!(Value::Object(l.note.data), json!({"clear": ["done-1"]}));
        assert_eq!(why(&mut Memory::default(), &ev("clear", "", "", json!({})), &out(0.0, None)), "지울 것 없음");
    }
}

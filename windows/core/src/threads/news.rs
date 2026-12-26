//! 끝남·멈춤·물음 알림을 스레드에 하나로(server/flow.py wrap_notify, _decide_done).
//!
//! 끝났다고 바로 알리면 이어지는 걸음마다 울린다. 잠깐 기다렸다가 스레드가 내 차례인지 끝났는지 보고 알맞은 것 하나만 보낸다.
//! 눌렀을 때 그 스레드가 열리게 갈 곳(open)과 묶는 이름(nid)도 여기서 정한다.
use super::flow::{phase, Phase};
use super::page::Page;
use super::text::plain;
use super::{card, inbox, of};
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Duration;

/// 확인 카드나 이어 하기가 곧 붙을 수 있어 이만큼 기다린다
const WAIT: Duration = Duration::from_millis(3500);

/// 스레드마다 마지막으로 온 알림의 순번. 그사이 새것이 오면 앞의 것은 보내지 않는다.
#[derive(Default)]
struct Waiting(Mutex<HashMap<i64, u64>>);

impl Waiting {
    fn take_turn(&self, thread: i64) -> u64 {
        let mut all = self.0.lock();
        let n = all.entry(thread).or_default();
        *n += 1;
        *n
    }
}

/// 보낼 알림 하나.
struct Notice {
    kind: String,
    title: String,
    text: String,
    extra: Value,
}

/// 스레드에 든 일의 알림이면 맡아 두고 true. 맡지 않은 것은 부른 쪽이 그대로 보낸다.
pub fn hold(app: &A, kind: &str, title: &str, text: &str, extra: &Value) -> bool {
    if truthy(&extra["flow"]) || truthy(&extra["quick"]) || !["done", "failed", "ask"].contains(&kind) {
        return false;
    }
    let s = &app.store;
    let id = int(&extra["id"]);
    let job = match kind {
        "ask" => s.one("SELECT job_id FROM asks WHERE id=?", [id]).and_then(|a| a.oi("job_id")),
        _ => (id > 0).then_some(id),
    };
    let Some(thread) = job.and_then(|j| thread_of(s, j)) else { return false };
    let turn = app.of::<Waiting>().take_turn(thread);
    let note = Notice { kind: kind.into(), title: title.into(), text: text.into(), extra: extra.clone() };
    let app2 = app.clone();
    // 저장소가 자물쇠를 쥔 채 알리기도 하므로 스레드의 상태는 따로 읽는다
    App::thread("notice", move || {
        if note.kind != "ask" {
            std::thread::sleep(WAIT);
            if app2.of::<Waiting>().0.lock().get(&thread) != Some(&turn) {
                return;
            }
        }
        if let Some(n) = settle(&app2.store, thread, note) {
            app2.store.notify(&n.kind, &n.title, &n.text, n.extra);
        }
    });
    true
}

/// 미션은 프로젝트의 스레드에서 알린다.
fn thread_of(s: &Store, job: i64) -> Option<i64> {
    of(s, "job", job).or_else(|| of(s, "job", s.job(job)?.oi("parent")?))
}

/// 지금 스레드의 상태로 무엇을 보낼지. 보낼 것이 없으면 None.
fn settle(s: &Store, thread: i64, n: Notice) -> Option<Notice> {
    let mut n = n;
    n.extra["flow"] = json!(true);
    let Some(t) = card::row(s, thread) else { return Some(n) };
    n.extra["thread"] = json!(thread);
    let p = phase(s, &Page::read(s, &[thread]), &t);
    inbox::add_news(s, thread);
    let (said, name) = (plain(st(&p.need["text"]), None), plain(t.s("title"), Some(60)));
    let kind = st(&p.need["kind"]);
    let my_turn = |mut n: Notice| {
        n.extra["level"] = json!(1);
        n.extra["open"] = json!(format!("thread:{thread}"));
        n.extra["nid"] = json!(format!("turn-{thread}"));
        Notice { kind: "turn".into(), text: said.clone(), ..n }
    };
    if n.kind == "ask" {
        if p.need.is_null() {
            return Some(n);
        }
        n.extra["say"] = json!(said);
    }
    if n.kind == "failed" && kind != "stuck" {
        return Some(n);
    }
    if !name.is_empty() {
        n.title = name;
    }
    match (n.kind.as_str(), p.name) {
        ("ask", _) => Some(n),
        ("failed", "me") => Some(my_turn(n)),
        ("failed", _) => Some(n),
        (_, "run") => None,                                             // 스레드가 이어지는 가운데 걸음은 화면에만 보인다
        (_, "me") if ["ask", "ship", "choose"].contains(&kind) => None, // 물음이 이미 따로 갔다
        (_, "me") => Some(my_turn(n)),
        _ => Some(finished(n, &p)),
    }
}

fn finished(mut n: Notice, p: &Phase) -> Notice {
    if !p.result.is_empty() {
        n.text = p.result.clone();
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::threads::{attach, open};

    fn note(kind: &str, id: i64) -> Notice {
        Notice {
            kind: kind.into(),
            title: "일".into(),
            text: "끝났어요".into(),
            extra: json!({"id": id, "level": 4, "open": format!("done:{id}"), "nid": format!("done-{id}")}),
        }
    }

    fn job(s: &Store, thread: i64, status: &str) -> i64 {
        let id = s.ins(
            "INSERT INTO jobs(title,raw,status,created,started,finished,summary,error,plan,notes) VALUES('표','표',?,?,?,?,'표를 만들었어요.',NULL,'[]','[]')",
            (status, now() - 9.0, now() - 8.0, (status == "done").then(now)),
        );
        attach(s, "job", id, thread);
        if status == "done" {
            s.x("INSERT INTO done(job_id,title,cat,at,summary,fresh) VALUES(?,'표','작업실',?,'표를 만들었어요.',1)", (id, now()));
        }
        id
    }

    #[test]
    fn a_step_in_the_middle_stays_quiet() {
        let s = memory_store();
        let t = open(&s, None, "여행 표");
        let first = job(&s, t, "done");
        job(&s, t, "running");
        assert!(settle(&s, t, note("done", first)).is_none());
    }

    #[test]
    fn the_end_is_told_with_the_name_of_the_thread() {
        let s = memory_store();
        let t = open(&s, None, "여행 표");
        let id = job(&s, t, "done");
        let n = settle(&s, t, note("done", id)).unwrap();
        assert_eq!((n.kind.as_str(), n.title.as_str(), &n.extra["thread"]), ("done", "여행 표", &json!(t)));
    }

    #[test]
    fn something_to_look_at_does_not_become_my_turn() {
        let s = memory_store();
        let t = open(&s, None, "여행 표");
        let id = job(&s, t, "done");
        let detail = json!({"text": "표가 맞는지 봐 주세요.", "show": [], "where": {"how": "첫 장을 봐 주세요"}}).to_string();
        s.x("INSERT INTO mine(title,status,kind,detail,created,job_id) VALUES('표','open','check',?,?,?)", (detail, now() + 1.0, id));
        let n = settle(&s, t, note("done", id)).unwrap();
        assert_eq!((n.kind.as_str(), &n.extra["open"], &n.extra["nid"]), ("done", &json!(format!("done:{id}")), &json!(format!("done-{id}"))));
    }

    #[test]
    fn a_held_notice_goes_out_only_once() {
        let s = memory_store();
        let out = std::sync::Arc::new(Mutex::new(vec![]));
        let heard = out.clone();
        s.notify_fns.write().push(std::sync::Arc::new(move |kind, _, _, _| heard.lock().push(kind.to_string())));
        *s.notify_hold.write() = Some(std::sync::Arc::new(|_, _, _, extra| !truthy(&extra["flow"])));
        s.notify("done", "", "", json!({"id": 1}));
        s.notify("turn", "", "", json!({"id": 1, "flow": true}));
        assert_eq!(*out.lock(), ["turn"]);
    }
}

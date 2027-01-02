//! 뒤에 온 말이 앞 일을 바꾸거나 바로잡을 때와, 급한 일을 앞으로 옮기기(server/worker.py _amend, _redirect, _reorder).
use super::{about, ATT_MARK};
use crate::permissions::levels;
use crate::prelude::*;
use crate::{threads, work};

const BEFORE: &str = "\n\n[앞서 맡긴 말 - 위 말로 바로잡았다. 바로잡은 점을 따르고 나머지 뜻은 살린다]\n";

/// 나누는 AI 가 본 뒤 일(new)과 앞 일(old)의 사이.
pub(super) struct Amend {
    pub old: i64,
    pub new: i64,
    pub text: String,
    /// 같은 일을 다시 맡겼다
    pub same: bool,
    /// 앞 일을 잘못 알아들었다고 바로잡았다
    pub correct: bool,
    /// 끝난 결과가 모자라 다시 해 달라고 했다
    pub redo: bool,
}

pub(super) fn apply(app: &A, a: &Amend) {
    let s = &app.store;
    let (Some(old), Some(new)) = (s.job(a.old), s.job(a.new)) else { return };
    let live = ["planning", "queued", "running"].contains(&old.s("status"));
    let moved = new.b("topic") && old.s("topic") != new.s("topic");
    let once = once(s, &new);
    match () {
        _ if a.correct && moved => redirect(app, &old, &new),
        _ if about::leaves(app, &old, &crate::workfolders::saved(s, &new)) || a.same && crate::kin::turns::apart(s, &old, &new) => {
            crate::drafts::passed(s, a.old)
        }
        _ if a.same && live => {
            once.change(s, &old);
            let how = if old.s("status") == "running" { "하는 중인" } else { "기다리는" };
            fold(app, &old, &new, "뒤에 들어온 같은 일을 이 일에 합쳤어요.", "같은 일에 합쳤어요.");
            super::tell(
                app,
                a.old,
                &format!("「{}」는 이미 {how} 「{}」와 같은 일이라 따로 하지 않고 그 일에 합쳤어요.", new.s("title"), old.s("title")),
                threads::changed(a.old),
            );
        }
        _ if a.same && !a.redo && old.s("status") == "done" => {
            fold(app, &old, &new, "뒤에 들어온 같은 요청은 이미 처리된 일이라 새로 진행하지 않았어요.", "이미 끝난 일에서 처리했어요.");
            let sum = head(&one_line(old.s("summary")), 120);
            let sum = if sum.is_empty() { sum } else { format!(" ({sum})") };
            super::tell(
                app,
                a.old,
                &format!("「{}」는 이미 끝낸 「{}」에서 처리된 내용이라 새로 진행하지 않았어요.{sum}", new.s("title"), old.s("title")),
                Value::Null,
            );
        }
        _ => {
            if work::amend(app, a.old, &a.text, &once).is_err() {
                return; // 고칠 수 없는 일이면 뒤 일을 따로 한다
            }
            if a.redo {
                s.mark_job(a.old, "redo", None);
            }
            fold(app, &old, &new, "뒤에 들어온 요청에 맞게 고쳐서 진행해요.", "앞 일에 반영했어요.");
            if answered(s, a.old, a.new) {
                return;
            }
            super::tell(
                app,
                a.old,
                &format!("「{}」는 앞서 맡긴 「{}」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요.", new.s("title"), old.s("title")),
                threads::changed(a.old),
            );
        }
    }
}

/// 그 스레드에서 이미 답한 말이면("두 줄로 줄일게요") 그 답이 앞 일을 가리키게 한다. 어떻게 처리했는지는 덧붙여 말하지 않는다.
fn answered(s: &Store, old: i64, new: i64) -> bool {
    let Some(thread) = threads::of(s, "job", old) else { return false };
    let near = s.q(
        "SELECT t.id, t.extra FROM talk t JOIN thread_items i ON i.kind='talk' AND i.ref=t.id \
         WHERE i.thread=? AND t.role!='me' AND t.extra LIKE '%\"then\"%' ORDER BY t.id DESC LIMIT 5",
        [thread],
    );
    let mine = |r: &&Row| r.json("extra")["then"]["jobs"].as_array().into_iter().flatten().any(|j| *j == new || j["id"] == new);
    let Some(r) = near.iter().find(mine) else { return false };
    let mut extra = r.json("extra");
    let changed = threads::changed(old);
    (extra["then"], extra["amends"], extra["amended"]) = (json!({"jobs": []}), changed["amends"].clone(), changed["amended"].clone());
    s.x("UPDATE talk SET extra=? WHERE id=?", (extra.to_string(), r.i("id")));
    true
}

/// 뒤 일을 맡길 때 고른 것. 앞 일에 합쳐지면 앞 일이 이것을 따른다.
fn once<'a>(s: &Store, new: &'a Row) -> work::Once<'a> {
    let level = levels::picked(&s.get(&format!("reqperm:job:{}", new.i("id"))));
    work::Once {
        want: new.os("want"),
        effort: new.os("effort"),
        level,
        by_job: truthy(&s.get(&format!("reqcap:entry:{}", new.i("entry_id")))),
        ..Default::default()
    }
}

/// 뒤 일을 거두고 앞 일에 까닭을 남긴다. 뒤 일을 기다리던 대화 줄은 앞 일을 기다린다.
fn fold(app: &A, old: &Row, new: &Row, note: &str, why: &str) {
    let s = &app.store;
    s.note_quiet(old.i("id"), note);
    s.update_job_quiet(new.i("id"), json!({"status": "canceled", "finished": now(), "error": why}));
    if let Some(line) = super::route_line::line_of(s, new.i("id")) {
        super::route_line::swap(s, line, new.i("id"), old);
        if let Some(t) = threads::of(s, "job", old.i("id")) {
            super::plan::attach_talk(s, old.i("id"), t);
        }
    }
    s.changed();
    work::kick(app);
}

/// 프로젝트가 달라진 바로잡기: 앞 일은 멈추고 새 일이 이어받는다. 새 일의 글에 앞서 맡긴 말과 붙은 것을 함께 둔다.
fn redirect(app: &A, old: &Row, new: &Row) {
    let s = &app.store;
    let whole = old.oi("entry_id").and_then(|e| s.entry(e)).unwrap_or_default();
    let files = whole.s("text").split_once(ATT_MARK).map(|(_, f)| format!("{ATT_MARK}{f}")).unwrap_or_default();
    let before = old.os("raw").unwrap_or(old.s("title")).split(ATT_MARK).next().unwrap_or("").trim();
    s.update_job_quiet(new.i("id"), json!({"raw": format!("{}{BEFORE}{before}{files}", new.s("raw").trim())}));
    crate::drafts::passed(s, old.i("id")); // 멈추면 앞 시안이 되살아나므로 그 앞에
    if work::cancel(app, old.i("id")) {
        s.update_job_quiet(old.i("id"), json!({"error": "바로잡은 말에 따라 뒤 일이 이어서 해요."}));
    }
    s.note_quiet(new.i("id"), &format!("앞서 맡긴 「{}」을 바로잡은 말이라, 그 일 대신 이 일로 이어서 해요.", old.s("title")));
    if let Some(t) = threads::place::redirect(s, old.i("id"), new.i("id")) {
        super::plan::keep_seat(s, new.i("id"), t);
    }
    let place = new.os("topic").map(|t| format!("{t} 쪽에서 ")).unwrap_or_default();
    super::tell(
        app,
        new.i("id"),
        &format!("「{}」는 앞서 맡긴 「{}」를 바로잡는 말로 알아들었어요. 그 일은 멈추고 {place}이어서 해요.", new.s("title"), old.s("title")),
        Value::Null,
    );
}

/// 줄의 어디에 설까.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Order {
    First,
    Last,
    Before(i64),
}

impl Order {
    /// 나누는 AI 가 적은 값. 앞 일의 번호는 보여 준 것만 믿는다.
    pub fn read(v: &Value, known: &[i64]) -> Option<Order> {
        match v {
            Value::String(s) if s == "first" => Some(Order::First),
            Value::String(s) if s == "last" => Some(Order::Last),
            v => v.as_i64().filter(|n| known.contains(n)).map(Order::Before),
        }
    }
}

/// 기다리는 줄에서 이 일을 옮기고 까닭을 남긴다. 같은 스레드의 앞 일보다 앞서지는 않는다(뒤 일이 앞 결과를 이어받는다).
pub(super) fn reorder(app: &A, job: i64, to: Order, why: &str) {
    let s = &app.store;
    let line: Vec<i64> = s.q("SELECT id FROM jobs WHERE status IN ('planning','queued') ORDER BY pos, id", []).iter().map(|r| r.i("id")).collect();
    let Some(new) = moved(&line, job, to, |id| threads::of(s, "job", id)) else { return };
    s.reorder(&new);
    let how = match to {
        Order::First => "다른 일보다 먼저 하게 줄 앞으로 옮겼어요".to_string(),
        Order::Last => "급하지 않아 줄 뒤로 옮겼어요".to_string(),
        Order::Before(n) => format!("「{}」보다 먼저 하게 그 앞으로 옮겼어요", s.job(n).unwrap_or_default().s("title")),
    };
    let why = if why.is_empty() { ".".to_string() } else { format!(" · {why}") };
    s.note_quiet(job, &format!("줄 순서를 바꿨어요: {how}{why}"));
}

/// 옮긴 뒤의 줄. 달라지지 않으면 None.
fn moved(line: &[i64], job: i64, to: Order, thread: impl Fn(i64) -> Option<i64>) -> Option<Vec<i64>> {
    let was = line.iter().position(|i| *i == job)?;
    let rest: Vec<i64> = line.iter().copied().filter(|i| *i != job).collect();
    let mut at = match to {
        Order::First => 0,
        Order::Last => rest.len(),
        Order::Before(n) => rest.iter().position(|i| *i == n)?,
    };
    if let Some(t) = thread(job) {
        let same = |i: &i64| thread(*i) == Some(t);
        let after = line[..was].iter().filter(|i| same(i)).filter_map(|i| rest.iter().position(|x| x == i)).max();
        let before = line[was + 1..].iter().filter(|i| same(i)).filter_map(|i| rest.iter().position(|x| x == i)).min();
        at = at.max(after.map_or(0, |i| i + 1)).min(before.unwrap_or(rest.len()));
    }
    let mut new = rest;
    new.insert(at, job);
    (new != line).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_urgent_job_goes_ahead_but_not_past_its_own_thread() {
        let none = |_: i64| None;
        assert_eq!(moved(&[1, 2, 3], 3, Order::First, none), Some(vec![3, 1, 2]));
        assert_eq!(moved(&[1, 2, 3], 1, Order::Last, none), Some(vec![2, 3, 1]));
        assert_eq!(moved(&[1, 2, 3], 3, Order::Before(2), none), Some(vec![1, 3, 2]));
        assert_eq!(moved(&[1, 2, 3], 1, Order::First, none), None);
        assert_eq!(moved(&[1, 2, 3], 9, Order::First, none), None);
        let t = |i: i64| (i != 2).then_some(7);
        assert_eq!(moved(&[1, 2, 3], 3, Order::First, t), Some(vec![1, 3, 2]));
        assert_eq!(Order::read(&json!(5), &[4]), None);
        assert_eq!(Order::read(&json!("last"), &[]), Some(Order::Last));
    }
}

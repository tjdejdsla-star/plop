//! 이미 보낸 말 하나를 다룬다: 답을 멈추고, 보낸 말을 거두고, 다른 스레드로 옮긴다. 번호는 내 말이나 그 답의 것 가운데 아무것이나 받는다.
use super::{route_line, Talks};
use crate::prelude::*;
use crate::{threads, work};

const STOPPED: &str = "멈췄어요.";
/// 한 말에서 나온 줄은 바로 뒤에 붙는다. 오래된 기록까지 훑지 않는다
const NEAR: i64 = 400;

/// 내 말 하나와 거기서 나온 것.
struct Said {
    me: Row,
    /// 답과, 어디로 갔는지 적은 줄
    hub: Vec<Row>,
}

/// 어느 말의 답인지 적히지 않은 줄 가운데 바로 앞 말의 답으로 칠 것. 있었던 일을 알리는 줄은 아니다.
fn own(r: &Row) -> bool {
    let ex = r.json("extra");
    ex["job"].is_null() && ex["note"].is_null()
}

impl Said {
    fn find(s: &Store, id: i64) -> Result<Said, Bad> {
        let row = |id: i64| s.one("SELECT id, role, text, done, extra FROM talk WHERE id=?", [id]);
        let hit = row(id).ok_or(Bad::new(404, "그 말을 찾지 못했어요."))?;
        let me = match hit.s("role") {
            "me" => Some(hit),
            _ => match hit.json("extra")["reply_to"].as_i64() {
                Some(me) => row(me),
                None if own(&hit) => s.one("SELECT id, role, text, done, extra FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", [id]),
                None => None,
            },
        };
        let me = me.ok_or(Bad::new(409, "내가 한 말에서 나온 것이 아니에요."))?;
        let near = s.q("SELECT id, role, text, done, extra FROM talk WHERE id>? AND id<? ORDER BY id", [me.i("id"), me.i("id") + NEAR]);
        let next = near.iter().find(|r| r.s("role") == "me").map_or(i64::MAX, |r| r.i("id"));
        let of = |r: &Row| match r.json("extra")["reply_to"].as_i64() {
            Some(to) => to == me.i("id"),
            None => r.i("id") < next && own(r),
        };
        let hub = near.into_iter().filter(|r| r.s("role") != "me" && of(r)).collect();
        Ok(Said { me, hub })
    }

    /// 이 말에서 나온 일.
    fn jobs(&self, s: &Store) -> Vec<Row> {
        let id = |j: &Value| j.as_i64().or(j["id"].as_i64());
        let of = |r: &Row| {
            let ex = r.json("extra");
            ["trace", "moved", "then"]
                .iter()
                .flat_map(|k| ex[*k]["jobs"].as_array().into_iter().flatten().filter_map(id).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        let mut ids: Vec<i64> = self.hub.iter().flat_map(of).collect();
        ids.dedup();
        ids.into_iter().filter_map(|id| s.job(id)).collect()
    }

    fn lines(&self) -> impl Iterator<Item = i64> + '_ {
        std::iter::once(self.me.i("id")).chain(self.hub.iter().map(|r| r.i("id")))
    }

    fn answering(&self) -> impl Iterator<Item = i64> + '_ {
        self.hub.iter().filter(|r| !r.b("done")).map(|r| r.i("id"))
    }
}

/// 답하는 AI 를 멈춘다. 차례를 기다리던 답이면 시작하지 않게 한다.
fn halt(app: &A, reply: i64) {
    let t = app.of::<Talks>();
    if let Some(stop) = t.runs.lock().get(&reply) {
        return stop.now(); // 그때까지 쓴 글은 남고 "멈췄어요"가 붙는다
    }
    route_line::put(app, reply, STOPPED, true, false, None);
    route_line::shut(app, reply);
}

/// 답을 멈춘다. 답의 번호를 주면 그것만, 내 말의 번호를 주면 나란히 답하던 것을 모두.
pub(super) fn stop(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let said = Said::find(&app.store, id)?;
    let going: Vec<i64> = said.answering().filter(|r| id == said.me.i("id") || *r == id).collect();
    if going.is_empty() {
        return bad(409, "이미 답했어요.");
    }
    going.iter().for_each(|r| halt(app, *r));
    Ok(json!({"ok": true, "stopped": going}).into())
}

/// 보낸 말을 거둔다. 아직 시작하지 않은 일은 그만두고 말과 답을 지운다. 다시 고쳐 쓸 수 있게 글을 돌려준다.
pub(super) fn undo(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let Some(id) = rq.json()?["id"].as_i64() else { return bad(400, "거둘 말의 번호(id)를 주세요.") };
    let said = Said::find(s, id)?;
    let jobs = said.jobs(s);
    if jobs.iter().any(|j| !["planning", "queued", "canceled"].contains(&j.s("status"))) {
        return bad(409, "이미 시작한 일이라 말을 거둘 수 없어요. 그 일에서 멈춰 주세요.");
    }
    jobs.iter().for_each(|j| {
        work::cancel(app, j.i("id"));
    });
    said.answering().for_each(|r| {
        route_line::shut(app, r);
        halt(app, r);
    });
    let thread = threads::of(s, "talk", said.me.i("id"));
    let text = said.me.s("text").to_string();
    let lines: Vec<i64> = said.lines().collect();
    for line in &lines {
        s.x("DELETE FROM talk WHERE id=?", [line]);
        s.x("DELETE FROM thread_items WHERE kind='talk' AND ref=?", [line]);
    }
    // 이 말로 처음 생긴 스레드라면 빈 채로 남기지 않는다
    if let Some(t) = thread {
        jobs.iter().filter(|j| s.job(j.i("id")).is_some_and(|j| j.s("status") == "canceled")).for_each(|j| {
            s.x("DELETE FROM thread_items WHERE kind='job' AND ref=? AND thread=?", (j.i("id"), t));
        });
        threads::drop_empty(s, t);
    }
    s.changed();
    Ok(json!({"ok": true, "text": text, "gone": lines, "thread": thread}).into())
}

/// 말과 답, 거기서 나온 일을 다른 스레드로 옮긴다. {thread: 번호} 또는 {new: true}.
pub(super) fn shift(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let said = Said::find(s, rq.n(0))?;
    if said.answering().next().is_some() {
        return bad(409, "답이 끝나면 옮길 수 있어요.");
    }
    let from = threads::of(s, "talk", said.me.i("id"));
    let to = match d["thread"].as_i64() {
        Some(t) if s.one("SELECT id FROM threads WHERE id=? AND deleted_at IS NULL", [t]).is_some() => t,
        Some(_) => return bad(404, "그 스레드가 없어요."),
        None if d["new"] == true => {
            let project = from.and_then(|t| s.one("SELECT project FROM threads WHERE id=?", [t])).and_then(|r| r.os("project").map(String::from));
            threads::open(s, project.as_deref(), &title(said.me.s("text")))
        }
        None => return bad(400, "옮길 스레드(thread)나 new 를 주세요."),
    };
    if from == Some(to) {
        return bad(409, "이미 그 스레드에 있어요.");
    }
    said.lines().for_each(|id| threads::attach(s, "talk", id, to));
    // 앞서 맡긴 일에 이어 시킨 말이면 그 일은 제 스레드에 둔다
    let jobs: Vec<i64> = said.jobs(s).iter().filter(|j| j.of("created").is_some_and(|at| at >= said.at(s))).map(|j| j.i("id")).collect();
    jobs.iter().for_each(|id| threads::attach(s, "job", *id, to));
    if let Some(t) = from {
        threads::drop_empty(s, t);
    }
    s.changed();
    Ok(json!({"ok": true, "thread": to, "from": from, "moved": said.lines().collect::<Vec<_>>(), "jobs": jobs}).into())
}

impl Said {
    fn at(&self, s: &Store) -> f64 {
        s.one("SELECT at FROM talk WHERE id=?", [self.me.i("id")]).map_or(0.0, |r| r.f("at") - 5.0)
    }
}

/// 새 스레드에서 한 말의 이름.
pub(super) fn title(text: &str) -> String {
    let bare = crate::rules::strip_tag(text.split(super::ATT_MARK).next().unwrap_or("")).0;
    cut(&one_line(bare), 40)
}

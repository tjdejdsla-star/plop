//! 맡긴 일을 사람이 손본다: 시작 전에 글 고치기, 맨 앞으로 옮기기, 하던 일 바꾸기, 모두 그만두기, 하던 대화를 터미널에서 이어 열기
//! (server/compose.py 의 edit_job·run_now·terminal, server/jobctl.py 의 change·stop_all).
use super::desk::desk;
use super::followup::{self, AMEND_HEAD};
use super::queue;
use super::routes::find;
use crate::prelude::*;
use crate::{engines, rules, term, threads};

const TEXT_MAX: usize = 20_000;

/// 아직 시작하지 않은 일의 글을 고친다. 앞서 정리한 지시는 옛 글의 것이라 버리고, 뒤에 들어온 말은 남긴다.
pub fn edit(app: &A, rq: &Rq) -> Res {
    let (s, j) = (&app.store, find(app, rq)?);
    if !["queued", "planning"].contains(&j.s("status")) || j.b("started") {
        return bad(400, "시작한 일은 고칠 수 없어요. 이어서 말하기로 알려 주세요.");
    }
    let text = head(st(&rq.json()?["text"]).trim(), TEXT_MAX);
    if text.is_empty() {
        return bad(400, "글이 비어 있어요.");
    }
    let id = j.i("id");
    let title = rules::tidy(text.lines().next().unwrap_or(""));
    let later = j.s("body").find(AMEND_HEAD).map(|at| &j.s("body")[at..]).unwrap_or("");
    let fields = json!({"raw": text, "title": title, "body": format!("{text}{later}")});
    if !s.update_job_if(id, j.s("status"), fields) {
        return bad(409, "그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.");
    }
    s.del(&format!("drafts:want:{id}")); // 옛 글을 보고 정한 시안의 수
    mend_entry(s, &j, &text);
    s.changed();
    Ok(json!({"ok": true, "id": id, "title": title}).into())
}

/// 받은 글도 고친 대로. 한 글에서 나온 다른 일의 말과 붙은 것은 그대로 둔다.
fn mend_entry(s: &Store, j: &Row, new: &str) {
    let Some(e) = j.oi("entry_id").and_then(|e| s.entry(e)) else { return };
    const MARK: &str = "\n\n[첨부]";
    let (said, att) = e.s("text").split_once(MARK).map_or((e.s("text"), String::new()), |(a, b)| (a, format!("{MARK}{b}")));
    let alone = s.n("SELECT COUNT(*) FROM jobs WHERE entry_id=? AND status!='canceled'", [e.i("id")]) < 2;
    let was = j.s("raw");
    let said = match () {
        _ if alone => new.to_string(),
        _ if !was.is_empty() && said.contains(was) => said.replacen(was, new, 1),
        _ => format!("{said}\n{new}"),
    };
    s.x("UPDATE entries SET text=? WHERE id=?", (said + &att, e.i("id")));
}

pub fn first(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    if j.s("status") != "queued" {
        return bad(400, "기다리는 일만 앞으로 옮길 수 있어요.");
    }
    app.store.reorder(&[j.i("id")]);
    desk(app).ring();
    Ok(json!({"ok": true, "id": j.i("id")}).into())
}

/// 하는 중이면 멈추고 바뀐 말대로 이어서, 시작 전이면 지시에 보태고, 끝났으면 이어서 다시 한다.
pub fn change(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let (id, text) = (j.i("id"), head(&one_line(st(&rq.json()?["text"])), 2000));
    if text.chars().count() < 2 {
        return bad(400, "바꿀 말(text)이 비어 있어요.");
    }
    let seated = desk(app).at(id, |_| ()).is_some();
    let (how, say) = match j.s("status") {
        "planning" | "queued" => ("queued", followup::put_words(app, &j, &text)),
        "running" if j.s("kind") == "project" => ("running", "지금 하는 것을 끝낸 뒤 이어서 할게요."),
        "running" if !seated => return bad(400, "지금 막 끝나고 있어요. 끝난 뒤 이어 하기로 바꿔 주세요."),
        "running" => ("running", "하던 것을 멈추고, 멈춘 자리에서 바뀐 말대로 이어 해요."),
        "done" => ("done", "끝난 일이라 바뀐 말로 이어서 다시 해요."),
        _ => return bad(400, "멈춘 일은 다시 하기로 시작해 주세요."),
    };
    if how != "queued" {
        followup::amend(app, id, &text, &followup::Once { by_job: crate::guard::sent_by_job(app, rq), ..Default::default() })
            .map_err(|why| Bad::new(409, why))?;
    }
    app.store.note(id, &format!("바꿔 달라는 말: {}", head(&text, 200)));
    in_thread(&app.store, id, &text, say);
    Ok(json!({"ok": true, "how": how, "say": say}).into())
}

/// 한 말과 답을 그 일의 스레드에 남긴다. 하신 말이 사라지지 않게.
fn in_thread(s: &Store, job: i64, text: &str, say: &str) {
    let Some(t) = threads::of(s, "job", job) else { return };
    let me = s.add_talk("me", text, true, Value::Null);
    let mut extra = threads::changed(job);
    extra["reply_to"] = json!(me);
    let reply = s.add_talk("hub", say, true, extra);
    for line in [me, reply] {
        threads::attach(s, "talk", line, t);
    }
}

/// 그 일의 AI 와 하던 대화를 그 일의 폴더에서 연 plop 터미널로 이어 연다.
pub fn terminal(app: &A, rq: &Rq) -> Res {
    let j = find(app, rq)?;
    let session = j.s("session_id");
    if !(8..=80).contains(&session.len()) || !session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return bad(400, "이 일에는 이어 열 세션이 없어요.");
    }
    let Some(cmd) = engines::resume(j.s("engine"), session) else { return bad(400, "이 AI 는 터미널에서 이어 열 수 없어요.") };
    let id = term::run(app, &format!("site:{}", j.i("id")), j.s("title"), &cmd)?;
    Ok(json!({"ok": true, "cmd": cmd, "term": id}).into())
}

/// 지금 모두 그만두면 무엇이 멈추는지.
pub fn all_info(app: &A) -> Value {
    let ids = |of: &str| app.store.q(&format!("SELECT id FROM jobs WHERE status IN ({of}) ORDER BY pos, id"), []).iter().map(|r| r.i("id")).collect::<Vec<_>>();
    let (run, wait) = (ids("'running'"), ids("'queued','planning'"));
    let more = if wait.is_empty() { String::new() } else { format!(" · 기다리는 {}개", wait.len()) };
    let say = if run.is_empty() && wait.is_empty() {
        "하는 일이 없어요. 바로 꺼도 돼요.".to_string()
    } else {
        format!("하는 중 {}개{more}를 그만두고 plop 을 꺼요.", run.len())
    };
    let ids = [run.as_slice(), wait.as_slice()].concat();
    json!({"running": run.len(), "queued": wait.len(), "ids": ids, "say": say})
}

/// 새 일이 시작하지 않게 먼저 멈추고, 하던 것과 기다리던 것을 모두 그만둔다.
pub fn stop_all(app: &A) -> Value {
    let ids: Vec<i64> = all_info(app)["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    queue::pause(app, true);
    let n = ids.into_iter().filter(|id| super::cancel(app, *id)).count();
    let say = if n > 0 { format!("{n}개를 그만두고 일꾼을 멈췄어요.") } else { "일꾼을 멈췄어요.".into() };
    json!({"ok": true, "stopped": n, "paused": true, "say": say, "worker": queue::word(app)})
}

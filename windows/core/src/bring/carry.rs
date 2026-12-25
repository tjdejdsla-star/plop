//! 밖에서 하던 대화를 plop 의 일로 가져와 잇는다(server/chats.py 의 carry, aiops.py 의 import_session).
//!
//! 끝난 일 하나로 적어 두면 이어 시키기가 그 대화를 잇는다. 처음 이을 때 갈래를 내므로(work/turn.rs 의 fork) 밖의 대화에는 아무것도 더해지지 않는다.
use super::chats::{clean, Chat};
use super::record::Record;
use crate::prelude::*;
use crate::project::rules;
use crate::store::NewJob;
use crate::{threads, work, workfolders};
use std::path::Path;

/// 이어받을 AI 에게 남길 마지막 이야기
const LAST: usize = 12;
const ONE: usize = 600;
const ALL: usize = 4000;

/// 가져온 대화.
pub struct Brought {
    pub job: i64,
    pub thread: i64,
    /// 이어 시키면 하던 대화 그대로 이어지나. 아니면 마지막 이야기만 들고 새로 시작한다
    pub resume: bool,
}

pub fn bring(app: &A, chat: &Chat, title: &str) -> Brought {
    let s = &app.store;
    // 하던 폴더에서 이어 일한다. Claude Code 는 그 폴더에서만 하던 대화를 찾는다
    let folder = workfolders::row(Path::new(&chat.folder));
    let resume = match chat.ai {
        "claude" => folder.is_some() || conf::work_dir() == Path::new(&chat.folder),
        ai => ai == "codex",
    };
    let place = if chat.folder.is_empty() { "-" } else { &chat.folder };
    let raw = format!("{} 에서 하던 대화를 plop 에서 이어 가요. ({place} · {})", chat.app(), chat.id);
    let job = s.add_job(NewJob {
        entry: Some(s.add_entry(&raw, "hub", None)),
        raw,
        title: head(title, 80),
        cat: st(&conf::get()["default_cat"]).into(),
        plan: json!([{"t": "가져온 대화", "s": "d"}]),
        status: "done".into(),
        ..Default::default()
    });
    let said: Vec<String> =
        Record::back(chat.ai, &chat.path, LAST).iter().map(|t| format!("{}: {}", if t.me { "사람" } else { "AI" }, cut(&clean(&t.text), ONE))).collect();
    let last = said.last().cloned().unwrap_or_else(|| chat.title());
    s.update_job_quiet(
        job,
        json!({"engine": chat.ai, "session_id": resume.then_some(&chat.id), "summary": cut(&last, 300), "result_text": tail(&said.join("\n"), ALL),
            "finished": now(), "step": 4}),
    );
    if let Some(f) = folder {
        s.set(&format!("folder:job:{job}"), json!({"path": f["path"], "stamp": f["stamp"], "refs": []}));
    }
    let project = Some(Path::new(&chat.folder)).filter(|_| !chat.folder.is_empty()).and_then(|dir| rules::owner(s, dir));
    let thread = threads::open(s, project.as_deref(), title);
    threads::attach(s, "job", job, thread);
    let how = if resume {
        "이어 시키면 같은 대화를 이어 가요."
    } else {
        "이어 시키면 마지막에 나눈 이야기를 들고 새로 이어 가요."
    };
    s.note_quiet(job, &format!("밖 대화를 가져왔어요. {how}"));
    s.changed();
    Brought { job, thread, resume }
}

/// 가져와서 바로 이어 맡긴다 → 맡긴 말의 답과 같은 모양.
pub fn go_on(app: &A, chat: &Chat, text: &str) -> Result<Value, Bad> {
    let b = bring(app, chat, &chat.title());
    let ask = if text.trim().is_empty() { "이어서 해 줘" } else { text.trim() };
    work::say(app, b.job, ask).map_err(|why| Bad::new(409, why))?;
    let j = app.store.job(b.job).unwrap_or_default();
    Ok(json!({"ok": true, "thread": b.thread, "parts": [{"id": b.job, "raw": ask, "title": j.s("title"), "cat": j.s("cat")}]}))
}

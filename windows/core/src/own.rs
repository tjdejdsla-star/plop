//! plop 자신을 고치는 일. 본체의 원본이 든 폴더를 알려 둔 사람에게만 켜진다(kv `own:src`). 모르면 고쳐 달라는 말은 피드백으로 모은다.
//!
//! 고치는 것은 여느 코드 일과 같다: 각자 자리에서 하고, 검토를 거쳐 원본에 합치고, 되돌릴 수 있다.
//! 여기서는 그 일을 알아보고, 지시문(own.md)을 붙이고, 원본이 바뀌면 함께 알려 둔 명령으로 새로 짓게 한다.
use crate::http::Peer;
use crate::prelude::*;
use crate::site::git::git;
use crate::store::FIX_TOPIC;
use crate::{os::proc, prompts, work};
use std::path::PathBuf;
use std::process::Command;

/// 고치기 일의 표시. 넘기는 줄과 지시(body)의 첫머리에 둔다.
pub const TAG: &str = "[플롭 고치기] ";
/// {dir: 원본, after: 새로 짓는 명령}
const SRC: &str = "own:src";
/// {at: 넣은 커밋, when: 넣은 때, going: 짓기 시작한 때}
const BUILT: &str = "own:built";
/// 짓는 명령에 띄울 때마다 새로 주는 열쇠(PLOP_OWN_KEY)
const KEY: &str = "own:key";
/// 짓는 명령이 답 없이 사라졌다고 볼 때
const LOST: f64 = 3.0 * 3600.0;
/// 짓지 못했을 때 같은 일에 다시 시키는 횟수
const AGAIN: i64 = 2;

/// 원본이 든 폴더. 알려 두지 않았으면 None.
pub fn folder(s: &Store) -> Option<PathBuf> {
    Some(PathBuf::from(st(&s.get(SRC)["dir"]))).filter(|d| d.is_dir())
}

pub fn on(s: &Store) -> bool {
    folder(s).is_some()
}

/// 표시가 붙은 일인가. 예전에 하던 고치기 일은 프로젝트 이름으로 안다.
pub fn marked(j: &Row) -> bool {
    j.s("body").starts_with(TAG) || j.s("topic") == FIX_TOPIC
}

/// 이 일(또는 이 일을 낳은 일)이 설 원본 폴더.
pub fn home(s: &Store, j: &Row) -> Option<PathBuf> {
    let ours = marked(j) || j.oi("parent").and_then(|p| s.job(p)).is_some_and(|p| marked(&p));
    folder(s).filter(|_| ours)
}

/// 고쳐 달라는 말로 올린 일에 표시를 붙인다.
pub fn mark(s: &Store, id: i64) {
    let Some(j) = s.job(id).filter(|j| !marked(j)) else { return };
    let said = ["body", "raw", "title"].iter().find_map(|k| j.os(k).filter(|v| !v.trim().is_empty())).unwrap_or("");
    s.update_job_quiet(id, json!({"body": format!("{TAG}{said}"), "topic": j.os("topic").map_or_else(|| usual(s), String::from)}));
}

/// 고치기 일이 모이는 프로젝트. 앞서 하던 것이 있으면 그 이름을 잇는다.
fn usual(s: &Store) -> String {
    let last = s.one("SELECT topic FROM jobs WHERE body LIKE ? AND COALESCE(topic,'')!='' ORDER BY id DESC LIMIT 1", [format!("{TAG}%")]);
    last.map_or_else(|| FIX_TOPIC.into(), |j| j.s("topic").into())
}

/// 일 AI 에게 붙이는 안내. 자료 폴더의 prompts/own.md 는 이 컴퓨터에서만 맞는 말을 보탠다.
pub fn guide(s: &Store, j: &Row) -> String {
    if home(s, j).is_none() {
        return String::new();
    }
    format!("\n\n{}\n{}", include_str!("own.md").trim(), prompts::read("own.md").trim()).trim_end().to_string()
}

/// 원본이 바뀌었으면(합쳤거나 되돌렸다) 새로 짓게 한다. 처음 알려 둔 때의 모습은 이미 돌고 있는 것이다.
pub fn watch(app: &A) {
    let s = &app.store;
    let Some(dir) = folder(s) else { return };
    let Some(head) = git(&dir).word(&["rev-parse", "HEAD"]) else { return };
    let was = s.get(BUILT);
    let (at, going) = (st(&was["at"]), num(&was["going"]));
    if at.is_empty() {
        return s.set(BUILT, json!({"at": head, "when": now()}));
    }
    let after = st(&s.get(SRC)["after"]).to_string();
    if at == head || after.is_empty() || now() - going < LOST {
        return;
    }
    let key = token(32);
    s.set(KEY, key.as_str());
    // 다시 켜져도 이어지게 plop 에서 떼어 띄운다. 다 지었거나 못 지었으면 /own/built 로 알려 온다
    match proc::leave(Command::new(&after).args([at, &head]).env("PLOP_OWN_KEY", &key).current_dir(&dir)) {
        Ok(_) => s.set(BUILT, json!({"at": head, "when": was["when"], "going": now()})),
        Err(e) => note!("plop 을 새로 짓지 못했어요: {e}"),
    }
}

/// 마지막으로 넣은 뒤에 끝난 고치기 일들. 새것이 앞에 온다.
fn fixes(s: &Store, since: f64) -> Vec<Row> {
    s.q(
        "SELECT * FROM jobs WHERE parent IS NULL AND status='done' AND finished>? AND (body LIKE ? OR topic=?) ORDER BY finished DESC LIMIT 3",
        (since, format!("{TAG}%"), FIX_TOPIC),
    )
}

/// 짓는 명령이 알려 오는 것. {restart} 는 새것을 넣었으니 다시 켜 달라, {ok, why} 는 끝. 못 지었으면 고친 일에 까닭을 주고 마저 고치게 한다.
/// plop 이 띄운 것은 plop 을 바꾸는 다른 주소를 쓰지 못하므로(guard) 여기로 오고, 띄울 때 준 열쇠로 알아본다.
fn built(app: &A, rq: &Rq) -> Res {
    let (s, body) = (&app.store, rq.body()?);
    let was = s.get(BUILT);
    if !truthy(&was["going"]) {
        return bad(409, "짓고 있던 것이 없어요.");
    }
    if body.get("key") != Some(&s.get(KEY)) {
        return bad(403, "plop 을 짓던 명령만 알릴 수 있어요.");
    }
    if body.get("restart") == Some(&json!(true)) {
        return work::again::ask(app).map(|()| json!({"ok": true}).into());
    }
    s.set(BUILT, json!({"at": was["at"], "when": now()}));
    let jobs = fixes(s, num(&was["when"]));
    let names: String = jobs.iter().rev().map(|j| format!("「{}」", j.s("title"))).collect();
    let say = if body.get("ok") == Some(&json!(true)) {
        jobs.iter().for_each(|j| s.note_quiet(j.i("id"), "고친 것을 넣고 plop 을 다시 켰어요."));
        "고친 것을 넣고 plop 을 다시 켰어요."
    } else if jobs.first().is_some_and(|j| again(app, j, body.get("why").map_or("", st))) {
        "고친 것이 들어가지 않아 고치기 전 모습으로 돌고 있어요. 까닭을 보고 마저 고칠게요."
    } else {
        "고친 것이 들어가지 않아 고치기 전 모습으로 돌고 있어요."
    };
    s.add_talk("hub", format!("{names}\n{say}").trim(), true, json!({}));
    s.changed();
    Ok(json!({"ok": true}).into())
}

fn again(app: &A, j: &Row, why: &str) -> bool {
    let key = format!("own:again:{}", j.i("id"));
    let n = int(&app.store.get(&key));
    let text = format!("[plop 고치기] 고친 것이 원본에는 합쳐졌지만 새로 짓거나 켜는 데서 멈췄다. 까닭을 고치고 같은 형식으로 끝맺어라.\n{}", tail(why, 3000));
    let hit = n < AGAIN && work::carry_on(app, j, &text, "들어가지 않은 까닭 고치기");
    if hit {
        app.store.set(&key, n + 1);
    }
    hit
}

/// 원본의 자리를 알려 둔다. 여기 적은 명령을 plop 이 돌리므로 이 컴퓨터에서만 받는다.
fn know(app: &A, rq: &Rq) -> Res {
    if !matches!(rq.from, Peer::Local(_)) {
        return bad(403, "이 컴퓨터에서만 정할 수 있어요.");
    }
    let body = rq.body()?;
    app.store.set(SRC, json!({"dir": body.get("dir"), "after": body.get("after")}));
    app.store.del(BUILT);
    watch(app);
    look(app, rq)
}

fn look(app: &A, _: &Rq) -> Res {
    Ok(json!({"on": on(&app.store), "src": app.store.get(SRC), "built": app.store.get(BUILT)}).into())
}

pub const PIECE: Piece = Piece {
    name: "own",
    routes: |r| {
        r.get("/own", look);
        r.post("/own", know);
        r.post("/own/built", built);
    },
    every: 20,
    tick: watch,
    ..Piece::NONE
};

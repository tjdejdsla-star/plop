//! 다른 곳에서 하던 것을 가져온다(server/chats.py, aiops.py 의 세션 가져오기, bridges.py 의 가져오기).
//!
//!   record  다른 AI 앱의 대화 기록 파일 하나 읽기
//!   chats   이 PC 의 Claude Code, Codex, Gemini CLI 대화 찾기
//!   carry   그 대화를 plop 의 일로 이어 가기
//!   moving  다른 AI 에게 적어 둔 지시와 이 PC 의 되풀이를 기억과 예약으로 옮기기
//!   timers  작업 스케줄러, launchd, crontab 읽기
mod carry;
pub mod chats;
mod moving;
mod record;
#[cfg(test)]
mod tests;
mod timers;
use crate::prelude::*;
use chats::Chat;

const SHOWN: usize = 30;

fn list(app: &A, rq: &Rq) -> Res {
    let q = rq.q("q").unwrap_or_default().to_lowercase();
    let all = chats::recent(app, rq.q_on("fresh"));
    let hit = |c: &&Chat| q.is_empty() || c.first.to_lowercase().contains(&q) || c.folder.to_lowercase().contains(&q);
    Ok(json!({"items": all.iter().filter(hit).map(Chat::card).collect::<Vec<_>>()}).into())
}

fn chat(app: &A, rq: &Rq) -> Result<Chat, Bad> {
    chats::find(&app.store, rq.s(0), rq.s(1)).ok_or_else(|| Bad::new(404, "그 대화를 찾지 못했어요."))
}

fn show(app: &A, rq: &Rq) -> Res {
    let c = chat(app, rq)?;
    let who = |me: bool| if me { "me" } else { "ai" };
    let last = record::Record::back(c.ai, &c.path, 6);
    let mut out = c.card();
    out["tail"] = last.iter().map(|t| json!({"who": who(t.me), "text": head(&chats::clean(&t.text), 300)})).collect();
    Ok(out.into())
}

fn go_on(app: &A, rq: &Rq) -> Res {
    let (c, d) = (chat(app, rq)?, rq.json()?);
    Ok(carry::go_on(app, &c, st(&d["text"]))?.into())
}

fn sessions(app: &A, _: &Rq) -> Res {
    let all = chats::recent(app, false);
    let row = |c: &Chat| json!({"engine": c.ai, "id": c.id, "title": c.title(), "at": (c.at * 10.0).round() / 10.0, "folder": c.folder});
    Ok(json!({"sessions": all.iter().take(SHOWN).map(row).collect::<Vec<_>>()}).into())
}

fn bring(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (ai, id) = (st(&d["engine"]), st(&d["id"]));
    if !["claude", "codex", "gemini"].contains(&ai) || id.is_empty() {
        return bad(400, "engine(claude·codex·gemini)과 id 를 주세요.");
    }
    let Some(c) = chats::find(&app.store, ai, id) else { return bad(404, pc!("이 PC 의 최근 대화에서 그 id 를 찾지 못했어요.")) };
    let b = carry::bring(app, &c, &format!("가져온 대화: {}", c.title()));
    Ok(json!({"job": b.job, "thread": b.thread, "resume": b.resume}).into())
}

fn routes(r: &mut Router) {
    r.get("/chats", list);
    r.get("/chats/{claude|codex|gemini}/{s}", show);
    r.post("/chats/{claude|codex|gemini}/{s}/continue", go_on);
    r.get("/import/sessions", sessions);
    r.post("/import/session", bring);
    r.post("/import", moving::start);
    r.get("/import/{s}", moving::show);
    r.post("/import/{s}/apply", moving::apply);
}

pub const PIECE: Piece = Piece { name: "chats", routes, ..Piece::NONE };

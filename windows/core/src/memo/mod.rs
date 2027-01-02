//! 메모(server/memo.py, server/linkmemo.py, server/keep.py 의 메모 쪽): 링크나 글을 조용히 담고, 읽고 따져 보고, 때가 되면 꺼내 묻고, 고르면 일로 넘긴다.
//!
//!   say      대화와 잇는 자리: 링크만 보낸 말, "메모: …", 답에 적힌 [링크메모]
//!   save     담기. 같은 링크는 하나로 모은다(words: 말 알아보기, link: 주소, offers: 적용 제안)
//!   desk     담은 것을 하나씩 본다: open(링크 열기) → think(AI 가 따져 보기, thought) → ask(꺼내 묻기)
//!   answer   나눈 대화: 메모에 대고 묻거나 시킨 말에 바로 답한다
//!   net      바깥 글을 받아 오는 손. 안쪽 주소로는 가지 않는다(read·html: 받은 쪽에서 제목·설명·그림 뽑기)
//!   acts     적용, 나중에, 보관, 덧붙이기, 고치기(bin: 지우기와 되살리기, remind: 내일 알려 주기)
//!   card     화면에 줄 모양(files: 붙인 것과 대표 그림, table: 표와 기록)
pub mod acts;
mod answer;
mod ask;
pub mod bin;
mod card;
mod desk;
mod files;
mod offers;
mod open;
mod remind;
mod save;
mod say;
mod table;
#[cfg(test)]
mod tests;
mod think;
mod thought;
mod words;
use crate::prelude::*;
use crate::store::Finish;
use crate::{rules, talk};
use regex::Regex;
use std::sync::LazyLock;

pub use crate::reading::link::look as link_of;
pub use ask::{need, threads_out};
pub use card::public;
pub use desk::busy;
pub use save::{adopt, fill, put_back};
pub use say::{learn, noted, put, take};
pub use table::{row, tables, talk, unfolded, State};
pub use thought::{button, points, questions};
pub use words::wants_keep;

/// 같은 얘기끼리 묶은 이름(kv)
const GROUPS: &str = "memo_groups";
const GONE: &str = "그런 메모는 없어요.";

// ---------------------------------------------------------------- 주소
/// 보낸 파일을 대화와 같은 자리에 두고 메모에 둘 목록으로 만든다.
pub fn saved(sent: &Value) -> Result<Vec<Value>, Bad> {
    Ok(files::from_att(&talk::save_files(sent)?.0, sent))
}

/// 공유 창에 적은 말이 담는 까닭이 아니라 답을 바라는 물음이나 부탁인가.
pub fn asks(why: &str) -> bool {
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[은는던]가|[한된간될]가|나|까|냐|니|궁금\S*)[\s.!~]*$").unwrap());
    !why.is_empty() && (rules::kind(why) != rules::Kind::Unsure || END.is_match(why))
}

/// 공유 창이 보낸 것(POST /capture {"memo": {"why": …}}): 링크나 붙인 것과 '왜 담는지' 한 줄.
pub fn shared(app: &A, text: &str, d: &Value) -> Result<Value, Bad> {
    Ok(say::shared(app, text, st(&d["memo"]["why"]), saved(&d["files"])?))
}

fn list(app: &A, rq: &Rq) -> Res {
    let q = |k: &str| rq.q(k).unwrap_or("");
    let state = if rq.q_on("archived") { "folded" } else { q("state") };
    let mut d = card::list(&app.store, &card::Pick { q: q("q"), state, kind: q("kind") });
    let c = desk::conf();
    let hour = app.store.n("SELECT COUNT(*) FROM runs WHERE kind='memo' AND started>?", [now() - 3600.0]);
    d["info"] = json!({"on": c.on, "quiet": c.quiet, "busy": desk::busy(app), "strict": ask::strict(&app.store), "calm": ask::calm(&app.store), "runs_hour": hour, "seg": d["seg"]});
    Ok(d.into())
}

fn one(app: &A, rq: &Rq) -> Res {
    let m = acts::need(&app.store, rq.n(0))?;
    Ok(json!({"item": card::public(&app.store, &m, true)}).into())
}

/// 화면에서 바로 담는다: {"text": …, "url"?: …, "files"?: […]}
fn add(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let text = head(&format!("{} {}", st(&d["url"]).trim(), st(&d["text"]).trim()), 4000);
    let new = saved(&d["files"])?;
    if text.trim().chars().count() < 2 && new.is_empty() {
        return bad(400, "저장할 글이나 주소를 보내 주세요.");
    }
    let s = &app.store;
    let got = save::capture(s, save::New { text: &text, files: new, ..Default::default() }).map_err(|why| Bad::new(400, why))?;
    desk::poke(app);
    let items: Vec<Value> = got.ids.iter().filter_map(|id| table::row(s, *id)).map(|m| card::public(s, &m, false)).collect();
    Ok(json!({"ok": true, "item": items[0], "items": items, "say": got.say, "again": got.again}).into())
}

fn file(app: &A, rq: &Rq) -> Res {
    let m = acts::need(&app.store, rq.n(0))?;
    files::send(&m, rq.n(1).max(0) as usize, rq.q_on("small"))
}

fn act(app: &A, rq: &Rq) -> Res {
    let (id, d) = (rq.n(0), rq.json().unwrap_or(Value::Null));
    let out = match rq.s(1) {
        "apply" => acts::apply(app, id, &d),
        "later" => acts::later(app, id),
        "fold" | "archive" => acts::fold(app, id, true),
        "unfold" | "restore" => acts::fold(app, id, false),
        "note" => acts::note(app, id, st(&d["text"]), &saved(&d["files"])?),
        "seen" => acts::seen(app, id),
        "relook" => acts::relook(app, id),
        "edit" => acts::edit(app, id, &d),
        "unapply" => acts::unapply(app, id),
        "unremind" => remind::clear(app, id),
        "delete" => bin::delete(app, id),
        "undelete" => bin::undelete(app, id),
        _ => bad(404, GONE),
    };
    Ok(out?.into())
}

fn routes(r: &mut Router) {
    r.get("/memos", list);
    r.post("/memos", add);
    r.post("/memos/clear", |app, rq| Ok(bin::clear(app, st(&rq.json()?["state"]))?.into()));
    r.get("/memos/{n}", one);
    r.post("/memos/{n}", |app, rq| Ok(acts::patch(app, rq.n(0), &rq.json()?)?.into()));
    r.get("/memos/{n}/files/{n}", file);
    r.post("/memos/{n}/{apply|later|fold|unfold|archive|restore|note|seen|relook|edit|unapply|unremind|delete|undelete}", act);
}

// ---------------------------------------------------------------- 본체에 끼우기
fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("memos".into(), card::brief(&app.store));
}

fn tick(app: &A) {
    bin::sweep(&app.store);
    answer::left(app);
    desk::poke(app);
}

/// 일의 결과 글에 적힌 표시는 메모로 남기고, 글에서는 뺀다.
fn finishing(app: &A, job: &Row, fin: &mut Finish) {
    if let Some(shown) = fin.text.as_deref().and_then(|t| say::from_result(app, job, t)) {
        fin.text = Some(shown);
    }
}

/// 아이폰 앱은 memo_why 가 있을 때만 공유 창에서 까닭을 묻는다.
const NAMES: &[(&str, u8)] = &[("memo", 1), ("memo_why", 1)];
pub const PIECE: Piece = Piece { name: "memos", also: NAMES, routes, state, start: |app| tables(&app.store), every: 120, tick, finishing, ..Piece::NONE };

//! 앱이나 웹의 화면을 고친 일이 전후 사진 없이 끝나려 하면 찍게 한다(server/worker.py 의 _shot_missing).
use super::turn::Call;
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{conf, toolkit};
use std::time::UNIX_EPOCH;

pub const ASK: &str = "[전후 화면] 앱이나 웹의 화면을 고쳤는데 고친 뒤 실제 화면 사진이 없다. 지시문의 '앱 화면 전후' 대로 지금 찍어라. 전 사진이 없으면 고치기 전 코드(원본·사본·git 의 앞 판)로 다시 열어 찍고, 되돌릴 수 없으면 후만 찍는다. 코드는 더 고치지 않는다. 찍은 사진을 Read 로 열어 바뀐 곳이 보이는지 확인한다. 끝맺는 줄(요약: 등)은 다시 쓰지 않는다. 화면 모습이 바뀌지 않는 고침이었으면 '화면 바뀜 없음' 한 줄만 답한다. 찍을 수 없었으면 '못 한 것: 전후 화면 (까닭, 쉬운 말)' 한 줄만 답한다.";

// 새로 쓰는 도구(Write)는 결과물일 때가 많아 세지 않는다
rx!(EDIT, r"(?i)edit|replace|patch");
rx!(SCREEN, r"(?i)\.(?:swift|storyboard|xib|metal|html?|css|scss|vue|svelte|jsx|tsx)$");
rx!(NOT_APP, r"[\\/](?:drafts|_정리대기|tests?|reports|notes)[\\/]");

/// 그때 뒤로 화면을 마지막으로 고친 때. 고친 적이 없으면 None.
fn edited(s: &Store, jid: i64, since: f64) -> Option<f64> {
    let ui = |c: &Value| {
        let p = st(&c["file_path"]);
        num(&c["started"]) >= since && EDIT.is_match(st(&c["tool"])) && SCREEN.is_match(p) && !NOT_APP.is_match(p)
    };
    s.tool_calls(jid, 1000).iter().filter(|c| ui(c)).map(|c| num(&c["started"])).max_by(f64::total_cmp)
}

/// 화면을 고쳤는데 그 뒤로 찍은 "후" 사진이 없나.
pub fn missing(s: &Store, jid: i64, since: f64) -> bool {
    let Some(at) = edited(s, jid, since).filter(|_| toolkit::shoots()) else { return false };
    let mine = format!("플롭-{jid}-후");
    let shot = |e: std::fs::DirEntry| {
        let made = e.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
        (nfc(&e.file_name().to_string_lossy()).starts_with(&mine) && made >= at - 2.0).then_some(())
    };
    !std::fs::read_dir(conf::drafts_dir()).into_iter().flatten().flatten().any(|e| shot(e).is_some())
}

/// 방금 끝난 차례에 사진이 빠졌으면 같은 대화에서 찍게 한다. 찍지 못한 까닭만 결과 끝에 남긴다.
pub fn fill(call: &Call<'_>, text: &mut String) {
    let (s, jid) = (&call.app.store, call.j.i("id"));
    if ["quick", "review"].contains(&call.j.s("kind")) || !missing(s, jid, call.began) {
        return;
    }
    let Some(session) = s.job(jid).and_then(|j| j.os("session_id").map(String::from)) else { return };
    super::early::now(s, jid, text, super::early::CHECK);
    s.note_quiet(jid, "화면을 고쳤는데 전후 사진이 없어서 찍게 했어요.");
    let said = call.go(ASK.into(), Some(session), "followup").out;
    if let Some(why) = super::handoff::lines_of(&said.text, "못 한 것", 1).pop() {
        *text += &format!("\n못 한 것: {why}");
    }
}

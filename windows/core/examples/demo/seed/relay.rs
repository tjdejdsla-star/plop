//! 다른 스레드에서 온 말: 맡긴 일 하나와 물음 하나. 어디에서 왔고, 무엇을, 왜 보냈는지가 화면에 어떻게 보이는지 본다.
use crate::world::{Task, World, SONNET, TRIP};
use plop_core::prelude::*;
use plop_core::threads;

pub fn fill(w: &World) {
    let Some(from) = w.job_named(w.t("동선에 맞는 숙소 찾기", "Places to stay along the way")) else { return };
    let title = w.t("숙소 취소 규정 알아보기", "Check the cancellation rules");
    let t = w.thread(9.0, Some(TRIP), title);
    let asked = w.t(
        "숙소 두 곳의 취소 규정을 찾아 줘.\n며칠 전까지 돈을 모두 돌려받는지, 날짜를 바꿀 수 있는지 알려 줘",
        "Look up the cancellation rules of the two places.\nTell me how late we get a full refund and whether the dates can change",
    );
    let text = format!("{asked}\n(맡긴 곳: plop 일 #{from})");
    let why = w.t("취소가 되는 곳만 남기려고", "to keep only places we can cancel");
    came(w, 9.0, t, &text, from, why);
    let steps = [w.t("두 곳의 규정 찾기", "Find both rules")];
    let id = w.job(t, Task { ago: 8.98, text: &text, title, steps: &steps, need: "research", by: SONNET, ..Task::default() });
    w.s().set(&format!("plop_job:{id}"), json!({"parent": from, "why": why}));
    w.done(id, 7.0, SONNET, w.t(
        "두 곳 모두 사흘 전까지는 돈을 모두 돌려받아요. 날짜는 한 번 바꿀 수 있어요.\n\n요약: 두 곳 모두 사흘 전까지 무료로 취소돼요.\n바뀐 것: 없음\n파일: 없음",
        "Both give a full refund until three days before. The dates can change once.\n\n요약: Both are free to cancel until three days before.\n바뀐 것: 없음\n파일: 없음",
    ));
    let text = format!("[plop 일 #{from} 이 묻는 말] {}", w.t("늦게 도착해도 들어갈 수 있나요?", "Can we check in late?"));
    let said = came(w, 5.0, t, &text, from, w.t("첫날 저녁에 등대를 보고 가려고", "to see the lighthouse first"));
    let answer = w.t("네, 두 곳 모두 밤 11시까지 들어갈 수 있어요.", "Yes, both let you in until 11 pm.");
    w.plop(4.9, Some(t), answer, json!({"reply_to": said}));
}

/// 다른 일이 보낸 말 한 줄.
fn came(w: &World, ago: f64, thread: i64, text: &str, from: i64, why: &str) -> i64 {
    w.at(ago);
    let id = w.s().add_talk("me", text, true, json!({"handed": {"job": from, "why": why}}));
    threads::attach(w.s(), "talk", id, thread);
    id
}

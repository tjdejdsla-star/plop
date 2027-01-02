//! 합치지 못하고 자리에 두었을 때 묻는 카드. 답하지 않아도 고친 것은 자리에 그대로 있다.
use super::{clash, merge, routes, settle, stale};
use crate::app::{App, A};
use crate::store::NewAsk;
use crate::util::*;
use serde_json::{json, Value};

pub const KIND: &str = "합치기";
const WAIT_SEC: f64 = 7.0 * 86400.0;
const FILES_SHOWN: usize = 6;

/// 카드를 낸다. files 는 걸린 파일.
pub fn ask(app: &A, job: i64, why: &str, files: &[String]) {
    let Some(j) = app.store.job(job) else { return };
    withdraw(app, job);
    let shown = files.iter().take(FILES_SHOWN).cloned().collect::<Vec<_>>();
    let clash = why == settle::TWICE;
    let yes = if clash {
        "최신 원본을 가져와 충돌을 다시 해결하고 합쳐요. 결과 화면에서는 어느 쪽 내용을 쓸지 고를 수도 있어요."
    } else if why == merge::DIRTY {
        "원본에서 고치던 내용은 남겨 둔 채 그 위에 합쳐요. 같은 줄을 고쳤으면 합치지 않고 그대로 둬요."
    } else if why == stale::WHY {
        "지금 내용 그대로 원본에 합쳐요. 다른 작업이 바꾼 내용은 예전으로 돌아가요. 나중에 되돌릴 수 있어요."
    } else {
        "원본에 다시 합쳐요. 나중에 되돌릴 수 있어요."
    };
    app.store.add_ask(NewAsk {
        kind: KIND.into(),
        title: format!("'{}' {}", head(j.s("title"), 40), if clash { "충돌을 다시 해결할까요?" } else { "원본에 합칠까요?" }),
        what: shown.join("\n"),
        from: j.s("title").into(),
        job: Some(job),
        blocking: false,
        timeout: Some(WAIT_SEC),
        why: Some(format!("{why}.")),
        more: json!({
            "say": "변경 내용을 아직 원본에 합치지 않았어요.",
            "does": shown,
            "stamp": super::preview::saved(&app.store, job)["stamp"],
            "if_yes": yes,
            "if_no": "변경 내용은 그대로 보관하고, 결과 화면에서 언제든 합치거나 버릴 수 있어요.",
            "yes_label": if clash { "다시 해결하기" } else { "그래도 합치기" }, "no_label": "나중에", "brief": true, "stay": true, "redo": clash,
        }),
        ..Default::default()
    });
}

/// 자리의 모습이 달라져 물을 것이 없어졌다.
pub fn withdraw(app: &A, job: i64) {
    for a in app.store.q("SELECT id FROM asks WHERE status='pending' AND kind=? AND job_id=?", (KIND, job)) {
        app.store.expire_ask(a.i("id"));
    }
}

/// 카드에 답하면 그 카드의 알림을 지우라는 말이 온다. 허용한 것이면 합치고, 나중에 하기로 한 것이면 내 차례에서도 뺀다.
pub fn answered(app: &A, kind: &str, _: &str, _: &str, extra: &Value) {
    if kind != "clear" {
        return;
    }
    let ids = extra["nids"].as_array().into_iter().flatten().filter_map(|n| st(n).strip_prefix("ask-")?.parse::<i64>().ok());
    for a in ids.filter_map(|id| app.store.ask(id)).filter(|a| a.s("kind") == KIND) {
        if a.s("status") == "denied" {
            crate::turn::close::set(&app.store, &format!("site:{}", a.i("job_id")), true);
        }
        if a.s("status") != "allowed" {
            continue;
        }
        let (app, job, redo) = (app.clone(), a.i("job_id"), a.json("more")["redo"] == true);
        App::thread("합치기", move || {
            if !redo {
                if let Err(e) = super::preview::approve(&app, job, st(&a.json("more")["stamp"]), || Ok(routes::merge(&app, job))) {
                    app.store.note(job, &e.msg);
                }
            } else if let Err(why) = clash::redo(&app, job) {
                app.store.note(job, &why);
            }
        });
    }
}

//! PR 마다 사람이 켜 두는 것: 검사를 통과하면 합치기, 실패하면 고치기. 처음에는 둘 다 꺼져 있다.
//! 고친 것을 저절로 올리지는 않는다. 올리는 것은 늘 사람이 누른다.
use super::{act, fix, sites, tip, watch, write};
use crate::prelude::*;
use crate::site::rec::Site;

pub fn state(s: &Site) -> Value {
    json!({"merge": s.pr_own["merge"] == true, "fix": s.pr_own["fix"] == true})
}

/// 자리의 기록에 하나 적는다. 적힌 것이 없던 자리면 새로 만든다.
pub fn note(app: &A, job: i64, s: &Site, key: &str, v: Value) {
    write(app, job, s, |s| {
        if !s.pr_own.is_object() {
            s.pr_own = json!({});
        }
        s.pr_own[key] = v;
    });
}

/// POST /site/N/pr/auto {merge?, fix?}
pub fn set(app: &A, job: i64, d: &Value) -> Res {
    let given: Vec<(&str, bool)> = ["merge", "fix"].into_iter().filter_map(|k| Some((k, d[k].as_bool()?))).collect();
    if given.is_empty() {
        return bad(400, "merge 나 fix 를 주세요.");
    }
    for s in sites(app, job)? {
        for (k, on) in &given {
            note(app, job, &s, k, json!(on));
        }
    }
    app.store.changed();
    let now = sites(app, job)?.last().map(state);
    Ok(json!({"ok": true, "auto": now}).into())
}

/// 새로 보고 온 것에 맞춰 켜 둔 것을 한다.
pub fn run(app: &A, job: i64, s: &Site, v: &Value) {
    if v["state"] != "open" {
        return;
    }
    let n = s.pr_number.unwrap_or(0);
    // 같은 커밋의 실패는 한 번만 고치러 보낸다. 지금 하고 있어서 못 보낸 것은 다음에 다시 본다
    if s.pr_own["fix"] == true && v["checks"] == "fail" && s.pr_own["fixed"] != v["head"] && matches!(fix::start(app, job), Ok(Reply::Json(_))) {
        note(app, job, s, "fixed", v["head"].clone());
        watch::tell(app, job, &format!("실패한 검사를 고치고 있어요 · PR #{n}"));
    }
    let ready = v["checks"] == "pass" && v["review"] != "changes" && v["mergeable"] == true && tip(s) == s.pr_tip;
    if s.pr_own["merge"] != true || !ready {
        return;
    }
    let line = match act::merge(app, job, s, &json!({})) {
        Ok(Ok(())) => format!("검사를 통과해서 합쳤어요 · PR #{n}"),
        Ok(Err(_)) | Err(_) => {
            note(app, job, s, "merge", json!(false));
            format!("검사는 통과했지만 자동으로 합치지 못했어요 · PR #{n}")
        }
    };
    app.store.note_quiet(job, &line);
    watch::tell(app, job, &line);
}

//! 시안을 내고 고른 안으로 마무리하는 일을 가짜 AI 로 끝까지 돌려 본다(drafts).
use super::fake::done;
use super::tests::{open, Desk};
use crate::{drafts, result};
use serde_json::json;
use std::sync::Arc;

/// 켤 때 조각을 저장소에 붙이는 것 가운데 이 시험에 드는 것만.
fn hook(d: &Desk) {
    let (pre, post) = (Arc::downgrade(&d.app), Arc::downgrade(&d.app));
    d.app.store.finish_pre.write().push(Arc::new(move |s, id, fin| {
        if let (Some(a), Some(j)) = (pre.upgrade(), s.job(id)) {
            (drafts::PIECE.finishing)(&a, &j, fin);
        }
    }));
    d.app.store.finish_post.write().push(Arc::new(move |s, id, fin| {
        if let (Some(a), Some(j)) = (post.upgrade(), s.job(id)) {
            for p in [result::PIECE, drafts::PIECE] {
                (p.finished)(&a, &j, fin);
            }
        }
    }));
}

#[test]
fn a_picked_draft_is_carried_to_the_end() {
    let d = open(json!({"work_dir": crate::temp::folder("drafts").to_string_lossy()})); // 자료 폴더 안의 파일은 결과로 내주지 않는다
    hook(&d);
    d.fakes.add("claude", |req, _, _| {
        let dir = crate::conf::drafts_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let made = |name: &str| std::fs::write(dir.join(name), format!("<p>{name}</p>")).unwrap();
        if req.prompt.contains("[시안 고름]") {
            assert!(!req.prompt.contains("[앞서 끝낸 결과") && !req.prompt.contains("개로 만들기]"), "{}", req.prompt);
            made("최종.html");
            return done(&format!("요약: B안으로 마무리했어요\n파일: {}/최종.html", crate::conf::drafts()));
        }
        assert!(req.prompt.contains("[시안 2개로 만들기]"), "{}", req.prompt);
        made("a.html");
        made("b.html");
        let at = crate::conf::drafts();
        done(&format!("시안: A | 굵은 | 굵다 | {at}/a.html\n시안: B | 가는 | 가늘다 | {at}/b.html\n확인할 것: 시안 고르기 | {at}/a.html | | 골라 주세요\n요약: 시안을 만들었어요\n파일: {at}/a.html"))
    });
    let id = d.add("포스터 시안 두 개 만들어 줘");
    d.start();
    d.until(id, "done");
    let open_ones = || d.app.store.q("SELECT title FROM mine WHERE status='open'", []);
    assert_eq!(open_ones().len(), 1, "고르기는 한 줄만 남는다");
    let (code, out) = d.ask("POST", &format!("/jobs/{id}/followup"), json!({"text": "B안으로 해 줘"}));
    assert_eq!((code, &out["picked"]), (200, &json!("B")));
    let end = d.app.store.wait_for(10.0, || d.app.store.job(id).filter(|j| j.s("status") == "done" && j.s("path").ends_with("최종.html")));
    assert!(end.is_some_and(|j| j.s("summary").contains("B안으로 마무리")) && open_ones().is_empty());
}

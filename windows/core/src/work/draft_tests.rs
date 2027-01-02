//! 시안을 내고 고른 안으로 마무리하는 일을 가짜 AI 로 끝까지 돌려 본다(drafts).
use super::fake::{done, hold};
use super::tests::{open, Desk};
use crate::http::{Reply, Rq};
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

#[test]
fn asking_for_two_more_like_a_does_not_finish_with_a() {
    let d = open(json!({"work_dir": crate::temp::folder("drafts").to_string_lossy()}));
    hook(&d);
    const MORE: &str = "A안 느낌으로 새 시안 두 개 더 추가해 줘";
    d.fakes.add("claude", |req, _, stop| {
        let dir = crate::conf::drafts_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let more = req.prompt.contains(MORE);
        let pair = if more { ["C", "D"] } else { ["A", "B"] };
        let mut text = String::new();
        for k in pair {
            std::fs::write(dir.join(format!("{k}.html")), format!("<p>{k}</p>")).unwrap();
            text.push_str(&format!("시안: {k} | {k}안 | 설명 | {}/{k}.html\n", crate::conf::drafts()));
        }
        text.push_str("요약: 시안 두 개를 만들었어요\n파일: 없음");
        if more {
            assert!(!req.prompt.contains("[시안 고름]"));
            assert!(req.prompt.contains("[시안 2개로 만들기]"));
            return hold(stop, 0.5, &text);
        }
        done(&text)
    });
    let id = d.add("포스터 시안 두 개 만들어 줘");
    let t = crate::threads::place(&d.app.store, id, &json!({}));
    let thread = || d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), json!(null)).1;
    let keys = || thread()["need"]["picks"].as_array().into_iter().flatten().map(|p| p["id"].clone()).collect::<Vec<_>>();
    d.start();
    d.until(id, "done");
    assert_eq!(keys(), [json!("A"), json!("B")]);
    let (code, out) = d.ask("POST", &format!("/jobs/{id}/followup"), json!({"text": MORE}));
    assert!(code == 200 && out["picked"].is_null(), "{out}");
    assert!(keys().is_empty());
    d.until(id, "done");
    assert_eq!(keys(), [json!("C"), json!("D")]);
    let old = thread()["items"].to_string();
    for k in ["A", "B"] {
        assert!(old.contains(&format!("/jobs/{id}/draft/{k}")));
    }
}

#[test]
fn drafts_asked_to_change_in_words_give_way_to_the_new_ones() {
    let d = open(json!({"work_dir": crate::temp::folder("drafts").to_string_lossy()}));
    hook(&d);
    d.fakes.add("claude", |req, _, stop| {
        let dir = crate::conf::drafts_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let at = crate::conf::drafts();
        let two = |a: &str, b: &str| {
            for k in [a, b] {
                std::fs::write(dir.join(format!("{k}.html")), format!("<p>{k}</p>")).unwrap();
            }
            format!("시안: {a} | {a}안 | 하나 | {at}/{a}.html\n시안: {b} | {b}안 | 둘 | {at}/{b}.html\n요약: {a}, {b} 를 냈어요\n파일: {at}/{a}.html")
        };
        if req.prompt.contains("[앞 시안을 고치는 차례]") {
            if req.prompt.contains("1번으로 하되") {
                // 첫 시안만 같은 이름으로 고치고, 안 바꾼 둘째도 답에 다시 썼다.
                std::fs::write(dir.join("C.html"), "<p>새</p>").unwrap();
                return hold(stop, 0.5, &format!("시안: C | 고친 안 | 하나 | {at}/C.html\n시안: D | D안 | 둘 | {at}/D.html\n요약: 다듬었어요\n파일: 없음"));
            }
            return hold(stop, 0.5, &two("C", "D"));
        }
        done(&two("A", "B"))
    });
    let id = d.add("포스터 시안 두 개 만들어 줘");
    let t = crate::threads::place(&d.app.store, id, &json!({}));
    d.start();
    d.until(id, "done");
    let need = || d.ask("GET", &format!("/threads/{t}"), json!(null)).1["need"].clone();
    let keys = || need()["picks"].as_array().into_iter().flatten().map(|p| p["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let lines = || d.app.store.q("SELECT id FROM mine WHERE status='open'", []).len();
    assert_eq!((keys(), lines()), (vec!["A".into(), "B".into()], 1));
    assert_eq!(d.ask("POST", &format!("/jobs/{id}/followup"), json!({"text": "제목을 더 크게 고쳐 줘"})).0, 200);
    assert_eq!((keys(), lines()), (vec![], 0), "말하자마자 내려간다");
    d.app.store.wait_for(10.0, || d.app.store.job(id).filter(|j| j.s("status") == "done" && j.s("summary").contains("C, D"))).expect("새 시안을 내지 않았다");
    assert_eq!((keys(), lines()), (vec!["C".into(), "D".into()], 1));
    let whole = d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), json!(null)).1["items"].to_string();
    assert!(whole.contains(&format!("/jobs/{id}/draft/A")), "앞 시안은 스레드의 지난 차례에 남는다");
    let page = Rq::new("GET", &format!("/jobs/{id}/draft/A"), Default::default(), "".into(), crate::http::Peer::Phone("t".into()));
    let page = crate::http::handle(&d.app, page);
    assert!(!matches!(page, Reply::Code(..) | Reply::Json(_)), "앞 시안 파일도 그대로 열린다");

    // 그 뒤 다른 일이 끝났다. 화면이 마지막 일 번호를 보내도 시안만 바뀌어야 한다.
    let s = &d.app.store;
    let later = s.add_job(crate::store::NewJob { title: "안내문".into(), raw: "안내문 써 줘".into(), status: "done".into(), ..Default::default() });
    s.update_job_quiet(later, json!({"summary":"썼어요", "finished":crate::util::now()}));
    crate::threads::attach(s, "job", later, t);
    let (code, out) = d.ask("POST", "/capture", json!({"thread":t,"about":later,"mode":"task","text":"1번으로 하되 더 다듬자"}));
    assert_eq!((code, &out["parts"][0]["id"]), (200, &json!(id)), "{out}");
    assert_eq!((keys(), lines()), (vec![], 0));
    d.until(id, "done");
    assert_eq!((keys(), lines()), (vec!["E".into()], 1));
    assert_eq!(d.status(later), "done");
    let read = |key: &str| {
        let rq = Rq::new("GET", &format!("/jobs/{id}/draft/{key}"), Default::default(), "".into(), crate::http::Peer::Phone("t".into()));
        match crate::http::handle(&d.app, rq) {
            Reply::File(f) => std::fs::read_to_string(f.path).unwrap(),
            Reply::Bytes(b) => String::from_utf8(b.body.to_vec()).unwrap(),
            _ => panic!("{key} 시안이 열리지 않았다"),
        }
    };
    assert_eq!(read("2-C"), "<p>C</p>");
    assert_eq!(read("C"), "<p>C</p>");
    assert_eq!(read("E"), "<p>새</p>");
}

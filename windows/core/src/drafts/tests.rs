//! 시안을 읽고, 고르고, 화면에 싣는 것을 끝난 일 하나로 본다.
use super::*;
use crate::result::files::tests::{room, Room};
use crate::store::{Finish, NewJob};
use crate::testing::without_english;

fn write(work: &Room, name: &str) -> String {
    std::fs::write(work.join("작업실/drafts").join(name), format!("<h1>{name}</h1>")).unwrap();
    format!("작업실/drafts/{name}")
}

/// 시안 둘을 낸 일.
fn job(app: &A, work: &Room) -> i64 {
    let id = app
        .store
        .add_job(NewJob { title: "포스터 만들기".into(), raw: "포스터 만들어 줘".into(), status: "running".into(), ..Default::default() });
    let (a, b) = (write(work, "플롭-1-시안A-굵은.html"), write(work, "플롭-1-시안B-가는.html"));
    let text = format!("만들었어요.\n시안: A | 굵은 글씨 | 멀리서도 읽혀요 | {a}\n시안: b | {b} | 가는 선\n시안: C | 없는 것 | 파일이 없다 | drafts/x.html\n요약: 만들었어요\n파일: {b}");
    end(app, id, &text);
    id
}

fn end(app: &A, id: i64, text: &str) {
    let j = app.store.job(id).unwrap();
    let mut fin = Finish { summary: Some("만들었어요.".into()), path: crate::result::digest(&j, text).fin.path, text: Some(text.into()) };
    read::finishing(app, &j, &mut fin);
    app.store.finish_job(id, fin.clone());
    read::finished(app, &j, &fin);
}

fn seen(app: &A) -> Map<String, Value> {
    let mut out = crate::state::full(app);
    view::state(app, &mut out);
    out
}

fn call(app: &A, id: i64, body: Value) -> Result<Value, (u16, String)> {
    let rq = Rq::new("POST", &format!("/jobs/{id}/pick"), Default::default(), body.to_string().into(), crate::http::Peer::Phone("t".into()));
    match crate::http::handle(app, rq) {
        Reply::Json(v) => Ok(v),
        Reply::Code(c, v) => Err((c, st(&v["error"]).into())),
        _ => panic!("JSON 이 아닌 답"),
    }
}

#[test]
fn drafts_are_shown_side_by_side_and_one_is_picked() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    let out = seen(&app);
    let d = &out["done"][0]["drafts"];
    assert_eq!((&d["state"], &d["round"], d["items"].as_array().unwrap().len()), (&json!("open"), &json!(1), 2));
    let mut first = d["items"][0].clone();
    first.as_object_mut().unwrap().remove("thumb"); // 첫 모습은 그릴 수 있는 컴퓨터에만 있다
    assert_eq!(
        first,
        json!({"key": "A", "name": "굵은 글씨", "desc": "멀리서도 읽혀요", "file": {"url": format!("/jobs/{id}/draft/A"), "kind": "html", "name": "플롭-1-시안A-굵은.html"}})
    );
    assert_eq!((&d["items"][1]["name"], &d["items"][1]["desc"]), (&json!("가는 선"), &Value::Null), "자리를 바꿔 적어도 읽는다");
    assert_eq!((&out["mine"][0]["title"], &out["mine"][0]["drafts"]), (&json!("시안 고르기"), &json!(true)));

    assert_eq!(call(&app, id, json!({"key": "Z"})), Err((400, "그런 시안이 없어요.".into())));
    assert_eq!(call(&app, id, json!({"key": "a", "note": "글씨를 더 크게"})).unwrap(), json!({"ok": true, "picked": "A", "name": "굵은 글씨", "job": id}));
    let j = app.store.job(id).unwrap();
    assert!(
        j.s("followup").starts_with("[시안 고름]\n")
            && j.s("followup").contains("A 「굵은 글씨」\n덧붙인 말: 글씨를 더 크게")
            && !j.s("followup").contains('{')
    );
    assert_eq!(j.v("plan").as_array().unwrap().last().unwrap()["t"], "A안으로 마무리");
    assert_eq!(call(&app, id, json!({"key": "B"})), Err((409, "이미 A안으로 이어서 하고 있어요.".into())));
    let out = seen(&app);
    assert_eq!((&out["done"][0]["drafts"]["live"], &out["done"][0]["drafts"]["picked"], &out["mine"][0]["done"]), (&json!(false), &json!("A"), &json!(true)));

    let last = write(&work, "플롭-1-최종.html");
    app.store.update_job(id, json!({"status": "running"}));
    end(&app, id, &format!("요약: A안으로 마무리했어요\n파일: {last}"));
    let out = seen(&app);
    assert_eq!(out["done"][0]["from_drafts"], json!({"key": "A", "name": "굵은 글씨", "n": 2}));
    assert_eq!(out["done"][1]["drafts"]["live"], false);
}

#[test]
fn asking_for_new_ones_keeps_the_old_until_new_ones_come() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    assert_eq!(call(&app, id, json!({"again": true})).unwrap(), json!({"ok": true, "again": true, "job": id}));
    let said = app.store.job(id).unwrap().s("followup").to_string();
    assert!(said.contains("앞 시안(A, B)") && said.contains("글자는 C, D 를 쓴다"), "{said}");
    app.store.update_job(id, json!({"status": "running"}));
    end(&app, id, "요약: 새로 만들지 못했어요");
    assert_eq!(seen(&app)["mine"][0]["done"], false, "만들지 못했으면 앞 시안에서 다시 고른다");
    call(&app, id, json!({"again": true})).unwrap();
    app.store.update_job(id, json!({"status": "running"}));
    let (c, d) = (write(&work, "플롭-1-시안C-둥근.html"), write(&work, "플롭-1-시안D-네모.html"));
    end(&app, id, &format!("시안: C | 둥근 | 둥글다 | {c}\n시안: D | 네모 | 각지다 | {d}\n요약: 다시 만들었어요"));
    let out = seen(&app);
    assert_eq!((&out["done"][0]["drafts"]["round"], &out["done"][0]["drafts"]["items"][0]["key"]), (&json!(2), &json!("C")));
    let get = |x: &str| {
        crate::http::handle(
            &app,
            Rq::new("GET", &format!("/jobs/{id}/draft/{x}"), Default::default(), Default::default(), crate::http::Peer::Phone("t".into())),
        )
    };
    assert!(matches!(get("a"), Reply::File(f) if f.path.ends_with("플롭-1-시안A-굵은.html")), "앞 판의 시안도 열린다");
    assert!(matches!(get("Q"), Reply::Code(404, _)));
}

#[test]
fn a_dropped_pick_can_be_made_again() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    assert_eq!(heard(&app, id, "2번 줄을 고쳐 줘"), None);
    assert_eq!(heard(&app, id, "B안으로 해 줘").as_deref(), Some("B"));
    assert!(crate::work::cancel(&app, id));
    assert_eq!(app.store.job(id).unwrap().s("status"), "done");
    assert_eq!(seen(&app)["done"][0]["drafts"]["state"], "open");
    assert!(call(&app, id, json!({"key": "A"})).is_ok());
}

#[test]
fn only_a_job_that_makes_something_is_told_to_draft() {
    let work = room();
    let app = work.app();
    let add = |raw: &str, kind: Option<&str>| {
        let id = app.store.add_job(NewJob { title: raw.into(), raw: raw.into(), kind: kind.map(String::from), ..Default::default() });
        app.store.job(id).unwrap()
    };
    let j = add("가게 로고 만들어 줘", None);
    let said = guide(&app.store, &j, false);
    assert!(said.contains("[시안 3개로 만들기]") && said.contains("A, B, C 를 차례로") && !said.contains("{k0}"), "{said}");
    plan(&app.store, j.i("id"), "가게 로고 만들어 줘", &json!(0));
    assert_eq!(guide(&app.store, &j, false), "");
    assert_eq!(guide(&app.store, &add("로고 만들어 줘", Some("review")), false), "");
}

#[test]
fn one_deliverable_never_forces_a_choice_even_with_stray_markers() {
    let work = room();
    let app = work.app();
    let raw = "눌러 보는 손그림 페이지 한 장으로 만들어 줘";
    let id = app.store.add_job(NewJob { title: "시안 여러 개".into(), raw: raw.into(), status: "running".into(), ..Default::default() });
    plan(&app.store, id, raw, &json!(3));
    let j = app.store.job(id).unwrap();
    assert!(guide(&app.store, &j, false).is_empty());
    let (a, b) = (write(&work, "첫째.html"), write(&work, "둘째.html"));
    end(&app, id, &format!("시안: A | 예상 | {a}\n시안: B | 의도 | {b}\n요약: 다 만들었어요.\n파일: {b}"));
    assert!(Rec::of(&app.store, id).is_none());
    assert!(!seen(&app)["mine"].as_array().is_some_and(|v| v.iter().any(|m| m["job"] == id)));
}

#[test]
fn a_remake_can_change_quantity_or_finish_without_another_request() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    let rec = Rec::of(&app.store, id).unwrap();
    assert!(words::again(id, &rec, "이번에는 시안 네 개").contains("새 시안 4개"));
    call(&app, id, json!({"again":true,"note":"소리만 비교하는 HTML 한 장으로 만들어 줘"})).unwrap();
    assert!(!app.store.job(id).unwrap().s("followup").contains("시안마다 따로"));
    let path = write(&work, "대조.html");
    app.store.update_job(id, json!({"status":"running"}));
    let j = app.store.job(id).unwrap();
    let mut fin = Finish { text: Some("완료".into()), path: Some(path), ..Default::default() };
    read::finishing(&app, &j, &mut fin);
    let rec = Rec::of(&app.store, id).unwrap();
    assert!(!rec.open("done"));
    assert_eq!(rec.items.len(), 2);
}

#[test]
fn closing_a_draft_turn_card_drops_its_mine_line_and_undo_brings_it_back() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    let t = crate::threads::open(&app.store, Some("플롭"), "포스터 만들기");
    crate::threads::attach(&app.store, "job", id, t);

    let post = |path: &str, body: Value| {
        crate::http::handle(&app, Rq::new("POST", path, Default::default(), body.to_string().into(), crate::http::Peer::Phone("t".into())))
    };
    let close_path = format!("/threads/{t}/need/close");
    assert!(matches!(post(&close_path, json!({"ref": format!("job:{id}")})), Reply::Json(v) if v["ok"] == true));
    let out = seen(&app);
    assert!(out["mine"].as_array().unwrap().is_empty(), "내 차례에서 뺀 시안 고르기 줄은 mine 목록에 남지 않는다");
    assert_eq!(out["done"][0]["drafts"]["state"], "closed");
    assert_eq!(out["done"][0]["drafts"]["live"], false);

    assert!(matches!(post(&close_path, json!({"ref": format!("job:{id}"), "undo": true})), Reply::Json(v) if v["ok"] == true));
    let out = seen(&app);
    assert_eq!(out["mine"].as_array().unwrap().len(), 1);
    assert_eq!(out["mine"][0]["done"], false);
    assert_eq!(out["done"][0]["drafts"]["state"], "open");
}

#[test]
fn tidy_clears_dismissed_and_orphaned_draft_lines_without_touching_others() {
    let work = room();
    let app = work.app();
    let stale_id = job(&app, &work);
    let keep_id = job(&app, &work);
    let t_stale = crate::threads::open(&app.store, Some("플롭"), "옛 시안");
    crate::threads::attach(&app.store, "job", stale_id, t_stale);
    let t_keep = crate::threads::open(&app.store, Some("플롭"), "남길 시안");
    crate::threads::attach(&app.store, "job", keep_id, t_keep);
    // 옛 판이 need_closed 에만 적고 mine 을 열어 둔 상태를 재현한다
    crate::turn::close::set(&app.store, &format!("job:{stale_id}"), true);
    let orphan_mine = app.store.add_mine(PICK_TITLE, Some("지워진 일"), Some(99999), None);
    let plain_mine = app.store.add_mine("직접 확인할 것", Some("다른 일"), None, None);
    let other_mine = app.store.add_mine("폰에서 보기", Some("지워진 일"), Some(99999), None);

    tidy(&app.store);

    let open: Vec<i64> = app.store.q("SELECT id FROM mine WHERE status='open' ORDER BY id", []).iter().map(|r| r.i("id")).collect();
    let keep_mine = Rec::of(&app.store, keep_id).unwrap().mine.unwrap();
    assert_eq!(open, vec![keep_mine, plain_mine, other_mine]);
    assert_eq!(app.store.one("SELECT status FROM mine WHERE id=?", [orphan_mine]).unwrap().s("status"), "dropped");
    assert!(crate::threads::card::row(&app.store, t_stale).is_some(), "스레드 자체는 건드리지 않는다");
    assert!(crate::threads::card::row(&app.store, t_keep).is_some());
}

#[test]
fn dropping_a_draft_mine_line_also_closes_its_thread_card() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    let t = crate::threads::open(&app.store, Some("플롭"), "포스터 만들기");
    crate::threads::attach(&app.store, "job", id, t);
    let mid = Rec::of(&app.store, id).unwrap().mine.unwrap();

    let drop_res =
        crate::http::handle(&app, Rq::new("POST", &format!("/mine/m{mid}/drop"), Default::default(), "{}".into(), crate::http::Peer::Phone("t".into())));
    assert!(matches!(drop_res, Reply::Json(v) if v["ok"] == true));
    let out = seen(&app);
    assert!(out["mine"].as_array().unwrap().is_empty());
    assert_eq!(out["done"][0]["drafts"]["state"], "closed");
}

#[test]
fn skipping_a_draft_via_pick_closes_and_restores_both_card_and_mine() {
    let work = room();
    let app = work.app();
    let id = job(&app, &work);
    let t = crate::threads::open(&app.store, Some("플롭"), "포스터 만들기");
    crate::threads::attach(&app.store, "job", id, t);

    assert!(call(&app, id, json!({"skip":true, "round":99})).is_err());
    let res = call(&app, id, json!({"skip": true, "round":1})).unwrap();
    assert_eq!(res["skipped"], true);
    let out = seen(&app);
    assert!(out["mine"].as_array().unwrap().is_empty());
    assert_eq!(out["done"][0]["drafts"]["state"], "closed");
    assert_eq!(out["done"][0]["drafts"]["live"], false);

    let undo = call(&app, id, json!({"skip": false})).unwrap();
    assert_eq!(undo["skipped"], false);
    let out = seen(&app);
    assert_eq!(out["mine"].as_array().unwrap().len(), 1);
    assert_eq!(out["done"][0]["drafts"]["state"], "open");
}

#[test]
fn what_people_see_has_english() {
    let texts = [
        "시안 3개를 나란히 보고 마음에 드는 하나를 눌러 주세요. 고르면 그 안으로 이어서 마무리해요.",
        "시안 3개를 만들었어요. 고르면 그 안으로 이어서 마무리해요.",
        "새 시안을 만들지 못했어요. 앞 시안에서 고를 수 있어요.",
        "고를 시안이 없어요.",
        "이미 A안으로 이어서 하고 있어요.",
        "이미 다시 만들고 있어요.",
        "이 일은 아직 하는 중이에요.",
        "그런 시안이 없어요.",
        "그 시안 파일을 찾지 못했어요.",
        "시안 다시 만들기",
        "A안으로 마무리",
        "시안을 다시 만들어요.",
    ];
    assert_eq!(without_english(texts), [""; 0]);
}

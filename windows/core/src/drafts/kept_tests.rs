//! 시안을 여러 번 만든 일에서 지난 판이 그때 모습으로 남는지 본다.
use super::*;
use crate::result::files::tests::{room, Room};
use crate::store::{Finish, NewJob};

/// 같은 이름의 파일에 이 판의 시안을 덮어쓴다.
fn round(app: &A, work: &Room, id: i64, say: &str) {
    let line = |k: &str| {
        let path = format!("작업실/drafts/{k}.html");
        std::fs::write(work.join(&path), format!("<h1>{say} {k}</h1>")).unwrap();
        format!("시안: {k} | {say} {k} | 설명 | {path}\n")
    };
    end(app, id, &format!("{}{}요약: {say} 시안을 만들었어요.", line("A"), line("B")));
}

fn end(app: &A, id: i64, text: &str) {
    let j = app.store.job(id).unwrap();
    let mut fin = Finish { summary: Some("만들었어요.".into()), path: crate::result::digest(&j, text).fin.path, text: Some(text.into()) };
    read::finishing(app, &j, &mut fin);
    app.store.finish_job(id, fin);
}

/// 이어 시키고, 그 앞 차례의 카드로 남은 것을 돌려준다.
fn go_on(app: &A, id: i64) -> Value {
    let s = &app.store;
    let done = s.one("SELECT id FROM done WHERE job_id=? ORDER BY id DESC LIMIT 1", [id]).unwrap().i("id");
    assert!(s.requeue_followup(&s.job(id).unwrap(), "다시 만들어 줘", None, json!({})));
    s.update_job(id, json!({"status": "running"}));
    s.get(&format!("roundlog:{done}"))
}

fn new_job(app: &A) -> i64 {
    app.store.add_job(NewJob { title: "포스터".into(), raw: "포스터 시안 두 개".into(), status: "running".into(), ..Default::default() })
}

fn open(app: &A, url: &Value) -> Option<String> {
    let rq = Rq::new("GET", st(url), Default::default(), Default::default(), crate::http::Peer::Phone("t".into()));
    match crate::http::handle(app, rq) {
        Reply::File(f) => std::fs::read_to_string(f.path).ok(),
        Reply::Bytes(b) => String::from_utf8(b.body.to_vec()).ok(),
        _ => None,
    }
}

fn card(app: &A, id: i64) -> Map<String, Value> {
    let (mut card, mut list) = (Map::new(), vec![]);
    attach(&app.store, &app.store.job(id).unwrap(), &mut card, &mut list);
    card
}

#[test]
fn earlier_rounds_still_open_after_their_files_are_overwritten() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    round(&app, &work, id, "처음");
    assert!(card(&app, id).get("past_drafts").is_none(), "한 번만 만들었으면 지난 판이 없다");
    for say in ["둘째", "셋째"] {
        go_on(&app, id);
        round(&app, &work, id, say);
    }
    let card = card(&app, id);
    assert_eq!(open(&app, &card["drafts"]["items"][0]["file"]["url"]).unwrap(), "<h1>셋째 A</h1>");
    let past = card["past_drafts"].as_array().unwrap();
    assert_eq!(past.iter().map(|r| int(&r["round"])).collect::<Vec<_>>(), [2, 1], "새 판부터, 지금 판은 빼고");
    for (r, say) in past.iter().zip(["둘째", "처음"]) {
        for (it, k) in r["items"].as_array().unwrap().iter().zip(["A", "B"]) {
            assert_eq!(open(&app, &it["file"]["url"]).unwrap(), format!("<h1>{say} {k}</h1>"));
            assert_eq!(it["name"], format!("{say} {k}"));
        }
    }
    assert_eq!(open(&app, &json!(format!("/jobs/{id}/draft/9-A"))), None, "없는 판 대신 다른 판을 열지 않는다");
    std::fs::rename(work.join("작업실/drafts/A.html"), work.join("작업실/옮김.html")).unwrap();
    assert_eq!(open(&app, &json!(format!("/jobs/{id}/draft/A"))).unwrap(), "<h1>셋째 A</h1>", "원본이 없어져도 열린다");
}

#[test]
fn only_the_new_round_waits_for_a_choice() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    round(&app, &work, id, "처음");
    go_on(&app, id);
    round(&app, &work, id, "둘째");
    let open = app.store.q("SELECT id FROM mine WHERE job_id=? AND status='open'", [id]);
    assert_eq!(open.len(), 1);
    let picks = picks(id, &app.store.get(&key(id)));
    assert_eq!(picks.iter().map(|p| st(&p["label"])).collect::<Vec<_>>(), ["둘째 A", "둘째 B"]);
}

#[test]
fn a_past_turn_opens_what_it_showed_then() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    round(&app, &work, id, "처음");
    let snap = go_on(&app, id);
    round(&app, &work, id, "둘째");
    for url in [&snap["drafts"]["items"][0]["file"]["url"], &snap["files"][0]["url"]] {
        assert_eq!(open(&app, url).unwrap(), "<h1>처음 A</h1>");
    }
    // 시안 줄 없이 결과로만 보여 준 차례도 같다
    let page = work.join("작업실/drafts/모음.html");
    let shown = |say: &str| {
        std::fs::write(&page, format!("<h1>{say}</h1>")).unwrap();
        end(&app, id, &format!("요약: 모았어요.\n파일: 작업실/drafts/모음.html"));
    };
    go_on(&app, id);
    shown("앞 모음");
    let snap = go_on(&app, id);
    shown("새 모음");
    assert_eq!(open(&app, &snap["show"][0]["url"]).unwrap(), "<h1>앞 모음</h1>");
    assert_eq!(open(&app, &json!(format!("/jobs/{id}/file"))).unwrap(), "<h1>새 모음</h1>");
    let past = card(&app, id)["past_drafts"].clone();
    assert_eq!(past.as_array().unwrap().len(), 2, "새 결과에 시안이 없으면 낸 판을 모두 다시 연다");
}

#[test]
fn an_overwritten_round_without_a_copy_is_not_passed_off_as_the_old_one() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    round(&app, &work, id, "처음");
    std::fs::rename(conf::data().join("versions"), conf::data().join("없음")).unwrap(); // 사본을 남기기 전의 일
    let mut rec = Rec::of(&app.store, id).unwrap();
    rec.history = vec![Old { round: 1, path: rec.path.clone(), items: rec.items.clone() }];
    rec.round = 2;
    rec.save(&app.store, id);
    assert!(card(&app, id).get("past_drafts").is_none());
    rec.history[0].items.iter_mut().for_each(|i| i.path = "작업실/drafts/처음.html".into());
    std::fs::write(work.join("작업실/drafts/처음.html"), "<h1>처음</h1>").unwrap();
    rec.save(&app.store, id);
    let past = card(&app, id)["past_drafts"].clone();
    assert_eq!(open(&app, &past[0]["items"][0]["file"]["url"]).unwrap(), "<h1>처음</h1>");
}

#[test]
fn an_old_card_is_pinned_to_its_own_round() {
    let mut card = json!({
        "drafts": {"job": 7, "round": 2, "items": [{"file": {"url": "/jobs/7/draft/A"}, "thumb": "/jobs/7/draft/A/thumb"}]},
        "files": [{"url": "/jobs/7/draft/report-2"}, {"url": "/jobs/7/draft/B"}, {"url": "/jobs/7/draft/A-3"}],
    });
    pin(&mut card);
    assert_eq!(card["drafts"]["items"][0], json!({"file": {"url": "/jobs/7/draft/2-A"}, "thumb": "/jobs/7/draft/2-A/thumb"}));
    assert_eq!(card["files"], json!([{"url": "/jobs/7/draft/report-2"}, {"url": "/jobs/7/draft/2-B"}, {"url": "/jobs/7/draft/A-3"}]));
    assert!(card.get("show").is_none());
    card["drafts"]["main_is_draft"] = json!(true);
    card["drafts"]["state"] = json!("closed");
    card["show"] = json!([{"kind":"pair","after":"/done/7/shots/0/after"},{"kind":"pair","after":"/jobs/7/draft/turn-8-2"},{"kind":"image","url":"/other"}]);
    pin(&mut card);
    assert_eq!(card["show"], json!([{"kind":"image","url":"/other"}]));
}

#[test]
fn report_drafts_do_not_keep_unversioned_shots_on_past_cards() {
    let mut card = json!({
        "drafts":{"job":7,"round":3,"main_is_draft":false,"state":"closed"},
        "show":[{"kind":"pair","name":"처음","after":"/done/7/shot/0a?v=123"},
                {"kind":"pair","after":"/jobs/7/draft/turn-8-1"},
                {"kind":"page","url":"/other","thumb":"/done/7/shot/0a?v=123"}]
    });
    pin(&mut card);
    assert_eq!(card["show"], json!([{"kind":"pair","after":"/jobs/7/draft/turn-8-1"},{"kind":"page","url":"/other"}]));
}

#[test]
fn drafts_alone_hide_even_screens_taken_after_the_new_turn_started() {
    let work = room();
    let app = work.app();
    let s = &app.store;
    let id = new_job(&app);
    let thread = crate::threads::place(s, id, &json!({}));
    round(&app, &work, id, "첫");
    go_on(&app, id);
    for side in ["전", "후"] {
        let file = work.join(format!("작업실/drafts/플롭-{id}-{side}-맡긴 말.png"));
        image::RgbImage::new(50, 80).save(file).unwrap();
    }
    round(&app, &work, id, "새");
    let (_, cards) = told(&app, thread);
    let current = cards.last().unwrap();
    assert_eq!(current["drafts"]["round"], 2);
    assert_eq!(current["drafts"]["main_is_draft"], true);
    assert!(!current["show"].as_array().into_iter().flatten().any(|x| x["kind"] == "pair"));
    assert!(crate::result::show::screens(s, &s.job(id).unwrap()).is_empty());
    assert!(!crate::result::shots::current(s, &[id]).contains_key(&id));
    let path = format!("작업실/drafts/플롭-{id}-후-맡긴 말.png");
    let report = crate::result::digest(&s.job(id).unwrap(), &format!("보여 줄 것: {path} | 직접 고른 사진")).report;
    s.update_job(id, json!({"report": report}));
    let (_, cards) = told(&app, thread);
    let shown = cards.last().unwrap()["show"].as_array().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["kind"], "image");
    assert_eq!(shown[0]["caption"], "직접 고른 사진");
    let snap = go_on(&app, id);
    assert_eq!(snap["show"].as_array().unwrap().len(), 1);
    assert_eq!(snap["show"][0]["kind"], "image");
}

#[test]
fn report_drafts_only_show_this_turns_shots_and_keep_the_old_bytes() {
    let work = room();
    let app = work.app();
    let s = &app.store;
    let id = new_job(&app);
    let thread = crate::threads::place(s, id, &json!({}));
    let dir = work.join("작업실/drafts");
    for name in ["안내.md", "A.html", "B.html"] {
        std::fs::write(dir.join(name), "예시").unwrap();
    }
    let report = || {
        end(
            &app,
            id,
            "시안: A | 하나 | 설명 | 작업실/drafts/A.html\n시안: B | 둘 | 설명 | 작업실/drafts/B.html\n파일: 작업실/drafts/안내.md\n요약: 만들었어요.",
        )
    };
    let path = |side: &str| dir.join(format!("플롭-{id}-{side}-설정.png"));
    for side in ["전", "후"] {
        image::RgbImage::new(40, 80).save(path(side)).unwrap();
    }
    let first = std::fs::read(path("후")).unwrap();
    report();
    assert_eq!(card(&app, id)["drafts"]["main_is_draft"], false);
    let snap = go_on(&app, id);
    report();
    let (_, cards) = told(&app, thread);
    let current = cards.last().unwrap();
    assert_eq!(current["drafts"]["round"], 2);
    assert!(!current["show"].as_array().into_iter().flatten().any(|x| x["kind"] == "pair"));
    assert!(crate::result::show::screens(s, &s.job(id).unwrap()).is_empty());
    go_on(&app, id);
    image::RgbImage::new(100, 80).save(path("후")).unwrap();
    report();
    assert_eq!(card(&app, id)["drafts"]["main_is_draft"], false);
    let (_, cards) = told(&app, thread);
    let pair = cards.last().unwrap()["show"].as_array().unwrap().iter().find(|x| x["kind"] == "pair").unwrap();
    assert!(pair["before"].is_null(), "전 사진은 앞 차례의 것");
    let mut old = snap;
    pin(&mut old);
    let saved = old["show"].as_array().unwrap().iter().find(|x| x["kind"] == "pair").unwrap();
    for side in ["before", "after"] {
        let url = st(&saved[side]).split('?').next().unwrap();
        let slot = url.strip_prefix(&format!("/jobs/{id}/draft/")).unwrap();
        assert_eq!(std::fs::read(kept::get(id, slot).unwrap().path).unwrap(), first);
    }
}

#[test]
fn only_known_names_reach_the_copies() {
    for (at, slot) in [("a", "A"), ("2-b", "2-B"), ("a-17", "A-17"), ("report-3", "report-3"), ("turn-17-0", "turn-17-0")] {
        assert_eq!(kept::slot(at).as_deref(), Some(slot));
    }
    for at in ["", "..", "1-..", "turn-1", "turn-1-../a", "-A", "A-", "AB-1", "1-AB", "가", "report-", "1-2"] {
        assert_eq!(kept::slot(at), None, "{at}");
    }
}

#[test]
fn copies_go_away_with_the_job() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    round(&app, &work, id, "처음");
    let at = conf::data().join("versions").join(id.to_string());
    assert!(at.is_dir());
    drop_all(&[id, 999]);
    assert!(!at.exists() && work.join("작업실/drafts/A.html").is_file(), "만든 파일은 그대로 둔다");
}

/// 대화에 보이는 내 말, 고른 것, 결과 카드의 시안 판을 차례대로.
fn conversation(app: &A, thread: i64) -> Value {
    let rq = Rq::new("GET", &format!("/threads/{thread}?steps=3&cards=3"), Default::default(), Default::default(), crate::http::Peer::Phone("t".into()));
    let Reply::Json(v) = crate::http::handle(app, rq) else { panic!("대화를 읽지 못했다") };
    v
}

#[test]
fn new_drafts_do_not_inherit_job_screens_or_ask_to_merge_first() {
    let work = room();
    let app = work.app();
    let s = &app.store;
    let id = new_job(&app);
    let thread = crate::threads::place(s, id, &json!({}));
    for side in ["전", "후"] {
        image::RgbImage::new(40, 80).save(work.join(format!("작업실/drafts/플롭-{id}-{side}-설정.png"))).unwrap();
    }
    round(&app, &work, id, "첫");
    wait(&app, id);
    go_on(&app, id);
    round(&app, &work, id, "새");
    assert_eq!(crate::result::shots::of(s, &[id])[&id].len(), 1);
    let more = json!({"last":[{"id":format!("m:{id}:sample")}],"stay":true});
    let ask = s.add_ask(crate::store::NewAsk { job: Some(id), kind: crate::lastask::KIND.into(), blocking: false, more, ..Default::default() });
    s.set(&format!("landed:{id}"), json!({"state":"held","code":"last"}));
    let v = conversation(&app, thread);
    assert_eq!(v["need"]["ref"], format!("job:{id}"));
    assert_eq!(v["need"]["picks"].as_array().unwrap().len(), 2);
    let (_, cards) = told(&app, thread);
    let current = cards.last().unwrap();
    assert_eq!(current["drafts"]["round"], 2);
    assert!(!current["show"].as_array().into_iter().flatten().any(|x| x["kind"] == "pair"));
    assert!(!current["blocks"].as_array().into_iter().flatten().any(|x| x["t"] == "pics"));
    assert!(!current["lines"].to_string().contains("아래 카드"));
    let mut d = json!({"explain":format!("/done/{id}/shots"),"shots":[{}],"show":[{"kind":"pair"},{"kind":"image","url":"/other"}]});
    for_job(&app, &s.job(id).unwrap(), &mut d);
    assert!(d["shots"].is_null() && d["explain"].is_null());
    assert_eq!(d["show"], json!([{"kind":"image","url":"/other"}]));
    assert_eq!(s.ask(ask).unwrap().s("status"), "pending");
    let listed = || crate::state::full(&app)["asks"].as_array().unwrap().iter().any(|a| a["id"] == ask);
    assert!(!listed());
    crate::turn::close::set(s, &format!("job:{id}"), true);
    assert!(listed());
    assert_eq!(conversation(&app, thread)["need"]["ref"], format!("ask:{ask}"));
    crate::turn::close::set(s, &format!("job:{id}"), false);
    s.x("UPDATE asks SET more=? WHERE id=?", (json!({"last":[{"id":format!("m:{id}:sample")},{"id":"a1"}],"out":true}).to_string(), ask));
    assert!(listed());
    assert_eq!(conversation(&app, thread)["need"]["ref"], format!("ask:{ask}"));
}

fn told(app: &A, thread: i64) -> (Vec<String>, Vec<Value>) {
    let v = conversation(app, thread);
    let items = v["items"].as_array().unwrap().iter();
    let line = |it: &Value| match st(&it["kind"]) {
        "result" => format!("판 {}", it["drafts"]["round"]),
        "answer" => st(&it["pick"]).into(),
        "step" => "하는 중".into(),
        _ if it["who"] == "plop" => "plop 의 대답".into(),
        _ => st(&it["text"]).into(),
    };
    (items.clone().map(line).collect(), items.filter(|it| it["kind"] == "result").cloned().collect())
}

/// 지금까지의 일을 100초 앞으로 민다. 2초 안에 이어진 일은 대화에서 한자리로 친다.
fn wait(app: &A, id: i64) {
    let s = &app.store;
    for sql in ["done SET at=at-100", "jobs SET created=created-100, finished=finished-100", "thread_items SET at=at-100", "talk SET at=at-100"] {
        s.x(&format!("UPDATE {sql}"), []);
    }
    let mut all = s.get(crate::state::ROUNDS);
    all.get_mut(id.to_string()).and_then(Value::as_array_mut).into_iter().flatten().for_each(|r| r["at"] = json!(num(&r["at"]) - 100.0));
    s.set(crate::state::ROUNDS, all);
    if let Some(mut rec) = Rec::of(s, id) {
        (rec.at, rec.picked_at) = (rec.at - 100.0, rec.picked_at.map(|at| at - 100.0));
        rec.save(s, id);
    }
}

fn press(app: &A, id: i64, body: Value) {
    wait(app, id);
    let rq = Rq::new("POST", &format!("/jobs/{id}/pick"), Default::default(), body.to_string().into(), crate::http::Peer::Phone("t".into()));
    assert!(matches!(crate::http::handle(app, rq), Reply::Json(_)));
    app.store.update_job(id, json!({"status": "running"}));
}

#[test]
fn drafts_made_again_with_the_button_leave_the_old_card_in_the_talk() {
    let work = room();
    let app = work.app();
    let id = new_job(&app);
    let thread = crate::threads::place(&app.store, id, &json!({}));
    wait(&app, id);
    round(&app, &work, id, "처음");
    press(&app, id, json!({"again": true, "note": "더 밝게"}));
    assert_eq!(told(&app, thread).0, ["포스터 시안 두 개", "판 1", "시안 다시 만들기\n더 밝게", "plop 의 대답", "하는 중"], "누른 말이 먼저 온다");
    wait(&app, id);
    round(&app, &work, id, "둘째");
    press(&app, id, json!({"key": "B"}));
    assert_eq!(told(&app, thread).0[4..], ["판 2", "B안 할게요", "plop 의 대답", "하는 중"], "고른 것은 한 번만 적는다");
    wait(&app, id);
    end(&app, id, "요약: B안으로 마무리했어요.");
    assert_eq!(told(&app, thread).0[4..], ["판 2", "B안 할게요", "plop 의 대답", "판 null"]);
    wait(&app, id);
    go_on(&app, id);
    wait(&app, id);
    round(&app, &work, id, "셋째");
    let (lines, cards) = told(&app, thread);
    assert_eq!(
        lines[1..],
        ["판 1", "시안 다시 만들기\n더 밝게", "plop 의 대답", "판 2", "B안으로 마무리", "plop 의 대답", "판 null", "다시 만들어 줘", "판 3"],
        "뒤에 또 만들어도 앞 카드가 남는다"
    );
    for (card, say) in [(&cards[0], "처음"), (&cards[1], "둘째"), (&cards[3], "셋째")] {
        let it = &card["drafts"]["items"][0];
        assert!(st(&it["file"]["url"]).starts_with(&format!("/jobs/{id}/draft/A")));
        assert_eq!(open(&app, &it["file"]["url"]).unwrap(), format!("<h1>{say} A</h1>"));
    }
}

#[test]
fn a_button_is_told_in_my_words() {
    let topics = "[시안 고름]\n주제마다 고른 시안과 덧붙인 말을 모두 반영한다.\n색 · B안 「파랑」 · b.html\n덧붙인 말: 진하게";
    for (told, say) in [
        ("[시안 다시]\n사용자가 앞 시안(A, B) 모두 마음에 들지 않는다고 했다.\n앞 시안과", Some("시안 다시 만들기")),
        ("[시안 고름]\n사용자가 고른 시안: B 「파랑」\n덧붙인 말: 진하게\n이 안을", Some("B안으로 마무리\n진하게")),
        (topics, Some("고른 시안으로 마무리")),
        ("[이어서]\n덧붙인 말: 진하게", None),
        ("시안 다시 만들어 줘", None),
    ] {
        assert_eq!(pressed(told).as_deref(), say);
    }
}

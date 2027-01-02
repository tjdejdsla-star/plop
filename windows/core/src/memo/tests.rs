//! 담기부터 읽기, 적용, 보관, 지우기까지 돌려 본다. 바깥은 가짜 웹 서버가 대신하고 AI 는 부르지 않는다.
use super::save::{self, New};
use super::table::{self, State};
use super::*;
use crate::reading::net::{Miss, Web, PICTURE, TEXT};
use crate::reading::site::{answer, go, page, png, Site};
use crate::store::memory_store;
use crate::threads;
use std::time::Duration;

// ---------------------------------------------------------------- 저장소
fn store() -> Store {
    let s = memory_store();
    table::tables(&s);
    s
}

fn keep(s: &Store, text: &str) -> save::Kept {
    save::capture(s, New { text, ..Default::default() }).unwrap()
}

fn memo(s: &Store, id: i64) -> Row {
    table::row(s, id).unwrap()
}

/// 다 읽은 메모 하나를 바로 만든다.
fn kept(s: &Store, text: &str) -> i64 {
    let id = keep(s, text).ids[0];
    table::set(s, id, json!({"state": "kept"}));
    id
}

// ---------------------------------------------------------------- 받아 오기
#[test]
fn a_link_gets_its_title_words_and_picture() {
    crate::engines::test_app(); // 그림을 둘 작업 폴더
    let site = Site::new(|_, path| match path {
        "/spring" => go("/spring/1"),
        "/spring/1" => page(
            r#"<title>탭 제목</title><meta property="og:title" content="봄에 걷기 좋은 길"><meta name="description" content="강을 따라 걷는 길 여섯 곳"><meta property="og:image" content="/cover.png">"#,
        ),
        "/cover.png" => answer("200 OK", "Content-Type: image/png", &png(60)),
        _ => answer("404 Not Found", "Content-Type: text/html", b""),
    });
    let s = store();
    let id = keep(&s, "https://walk.example/spring").ids[0];
    open::look(&s, &site.web(), &open::next(&s).unwrap());
    let m = memo(&s, id);
    assert_eq!((m.s("title"), m.s("summary"), m.s("source")), ("봄에 걷기 좋은 길", "강을 따라 걷는 길 여섯 곳", "walk.example"));
    let files = card::public(&s, &m, false)["files"].clone();
    assert_eq!((files[0]["cover"].clone(), files[0]["view"].clone()), (json!(true), json!("image")));
    assert!(open::next(&s).is_none(), "한 번 연 링크는 다시 열지 않는다");
}

#[test]
fn a_link_that_cannot_be_read_says_so() {
    let site = Site::new(|_, _| answer("404 Not Found", "Content-Type: text/html", b""));
    let s = store();
    let id = keep(&s, "https://gone.example/a").ids[0];
    open::look(&s, &site.web(), &memo(&s, id));
    assert_eq!(memo(&s, id).s("lack"), "이 주소를 읽지 못했어요: 열리지 않음 (404)");
    assert!(open::next(&s).is_none());
    assert!(keep(&s, "https://gone.example/a").again);
    assert!(open::next(&s).is_some(), "다시 보내면 다시 열어 본다");
}

#[test]
fn being_sent_inside_is_refused_at_every_step() {
    let site = Site::new(|host, path| match (host, path) {
        ("a.example", "/one") => go("https://b.example/two"),
        ("b.example", "/two") => go("http://169.254.169.254/latest/meta-data"),
        ("a.example", "/file") => go("file:///etc/passwd"),
        ("a.example", "/round") => go("/round"),
        _ => page("비밀"),
    });
    for path in ["one", "file", "round"] {
        let got = site.web().get(&format!("https://a.example/{path}"), &TEXT);
        assert_eq!(got.map(|g| g.url), Err(Miss::Astray), "{path}");
    }
}

#[test]
fn size_kind_and_time_have_an_end() {
    let site = Site::new(|_, path| match path {
        "/long" => page(&"가".repeat(700_000)),
        "/film" => answer("200 OK", "Content-Type: video/mp4", b"...."),
        "/big.png" => answer("200 OK", "Content-Type: image/png", &vec![0; 9 * 1024 * 1024]),
        _ => {
            std::thread::sleep(Duration::from_millis(900));
            page("늦은 답")
        }
    });
    let web = site.web();
    assert_eq!(web.get("http://a.example/long", &TEXT).unwrap().body.len(), 1536 * 1024, "긴 글은 앞부분만");
    let miss = |web: &Web, path: &str, want| web.get(&format!("http://a.example/{path}"), want).map(|g| g.url).unwrap_err();
    assert_eq!(miss(&web, "film", &TEXT), Miss::Kind("video/mp4".into()));
    assert_eq!(miss(&web, "big.png", &PICTURE), Miss::Big);
    assert_eq!(miss(&site.web().within(Duration::from_millis(200)), "slow", &TEXT), Miss::Slow);
}

// ---------------------------------------------------------------- 담기
#[test]
fn the_same_link_is_kept_once() {
    let s = store();
    let first = keep(&s, "https://a.example/p?utm_source=x");
    assert_eq!((first.say, first.again), ("저장했어요.", false));
    let again = keep(&s, "http://www.a.example/p/ 주말에 볼 것");
    assert_eq!((again.ids.clone(), again.say), (first.ids.clone(), "전에 저장한 거예요. 다시 볼게요."));
    let m = memo(&s, first.ids[0]);
    assert_eq!((m.s("body"), m.i("redo")), ("주말에 볼 것", 1));
    assert_eq!(keep(&s, "https://a.example/1 https://a.example/2").ids.len(), 2, "링크마다 하나");
}

#[test]
fn a_title_someone_wrote_stays_when_the_memo_is_read_again() {
    let (app, link) = (crate::engines::test_app(), "https://a.example/title");
    let (s, said) = (&app.store, r#"{"title": "봄에 걷는 길", "line": "주말에 좋아요"}"#);
    table::tables(s);
    let read = || thought::read(&crate::engines::Outcome { text: said.into(), ..Default::default() }).unwrap();
    let shown = |id| (memo(s, id).s("title").to_string(), memo(s, id).json("think")["title"].clone());
    let id = keep(s, link).ids[0];
    table::set(s, id, json!({"title": "Spring walks", "state": "kept"}));
    think::write(s, &memo(s, id), read(), now());
    assert_eq!(shown(id), ("Spring walks".into(), json!("봄에 걷는 길")), "쉬운 제목은 plop 이 붙인다");
    let before = memo(s, id);
    acts::edit(app, id, &json!({"title": "토요일에 걷기"})).unwrap();
    for seen in [before, memo(s, id)] {
        think::write(s, &seen, read(), now());
        assert_eq!(shown(id), ("토요일에 걷기".into(), json!("토요일에 걷기")), "읽는 사이에 고쳤어도, 그 뒤에 다시 읽어도");
    }
}

#[test]
fn a_secret_is_not_kept() {
    let s = store();
    let secret = format!("비밀번호는 {}", "abcd1234");
    assert_eq!(save::capture(&s, New { text: &secret, ..Default::default() }).unwrap_err(), save::NO_SECRET);
    assert_eq!(s.n("SELECT COUNT(*) FROM memos", []), 0);
}

#[test]
fn what_is_shared_with_a_reason_is_a_memo_and_not_work() {
    let (app, s) = (app(), &app().store);
    let share = |text: &str, why: &str| shared(app, text, &json!({"memo": {"why": why}})).unwrap();
    let out = share("https://share.example/a", "표지  글꼴로 써 보고 싶어");
    let id = int(&out["memo_id"]);
    let m = memo(s, id);
    assert_eq!((out["memo"].clone(), out["parts"].clone(), out["say"].clone()), (json!("keep"), json!([]), json!("저장했어요.")));
    assert_eq!((m.s("body"), m.s("reason")), ("표지 글꼴로 써 보고 싶어", "표지 글꼴로 써 보고 싶어"));
    assert_eq!(s.one("SELECT text FROM talk WHERE id=?", [int(&out["talk"]["id"])]).unwrap().s("text"), "https://share.example/a\n표지 글꼴로 써 보고 싶어");
    let out = share("https://share.example/a", "색도 볼 것");
    let m = memo(s, id);
    assert_eq!((out["memo_ids"].clone(), out["say"].clone()), (json!([id]), json!("전에 저장한 거예요. 다시 볼게요.")));
    assert_eq!((m.s("body"), m.s("reason")), ("표지 글꼴로 써 보고 싶어 색도 볼 것", "색도 볼 것"));
}

// ---------------------------------------------------------------- 메모에 하는 일
fn app() -> &'static A {
    let app = crate::engines::test_app();
    table::tables(&app.store);
    crate::schedule::row::table(&app.store);
    app
}

#[test]
fn work_started_by_a_signal_leaves_no_memo() {
    let app = app();
    let end = "고쳤어요.\n[링크메모] 메모 | 실패한 확인 | 살펴보려고 | 없음 | 없음 | 확인";
    let told = |src: &str| {
        let text = &format!("실패했어요 https://a.example/run/{src}");
        let entry = app.store.add_entry(text, src, None);
        let id = app.store.add_job(crate::store::NewJob { entry: Some(entry), raw: text.into(), ..Default::default() });
        say::from_result(app, &app.store.job(id).unwrap(), end)
    };
    let memos = |src: &str| app.store.n("SELECT COUNT(*) FROM memos WHERE url LIKE ?", [format!("%/run/{src}")]);
    assert_eq!((told("signal").as_deref(), memos("signal")), (Some("고쳤어요."), 0), "표시는 떼고 담지는 않는다");
    assert_eq!((told("hub").as_deref(), memos("hub")), (Some("고쳤어요."), 1));
}

#[test]
fn a_saved_find_without_a_plan_only_sends_a_read_only_example() {
    let (app, s) = (app(), &app().store);
    let url = "https://saved.example/idea";
    let it = json!({"url": url, "source":"예시", "title":"색 고르기", "sum": "두 색으로 만드는 자료", "key": link_of(url).unwrap().key});
    let id = adopt(s, &it).unwrap();
    let m = memo(s, id);
    let d = json!({"to":"task"});
    let done = acts::hand(app, &m, &d).unwrap();
    let job = int(&done["jobs"][0]);
    assert_eq!(s.get(&format!("reqperm:job:{job}")), "read");
    assert!(s.job(job).unwrap().s("raw").starts_with(acts::EXAMPLE));
    assert_eq!(acts::hand(app, &m, &d).unwrap_err().code, 400);
}

#[test]
fn a_memo_is_handed_over_only_once_and_can_be_taken_back() {
    let (app, s) = (app(), &app().store);
    let id = kept(s, "https://once.example/a 표지에 써 보기");
    let m = memo(s, id);
    let done = acts::hand(app, &m, &json!({"line": "표지 색 바꾸기", "program": "소식지"})).unwrap();
    let job = s.job(int(&done["jobs"][0])).unwrap();
    assert!(job.s("raw").starts_with("소식지에 적용: 표지 색 바꾸기\n[참고 메모 #"), "{}", job.s("raw"));
    assert_eq!((done["jobs"].as_array().unwrap().len(), done["item"]["state"].clone()), (1, json!("applied")));
    assert_eq!(acts::hand(app, &m, &json!({})).unwrap_err().code, 400, "두 번 눌러도 한 번만");
    let back = acts::unapply(app, id).unwrap();
    assert_eq!(back["item"]["state"], "kept");
    assert!(back["item"]["applied"].is_null());
}

#[test]
fn what_was_read_and_promised_goes_with_the_work() {
    let (app, s) = (app(), &app().store);
    let think = json!({"gist": "두 색으로 표지를 만드는 법이에요.", "points": [{"t": "지금은", "d": "색이 여섯이에요"}], "step": "표지를 두 색으로 바꿔 보기", "gets": "두 색 표지를 만들어 와요"});
    let raw = |url: &str, line: &str| {
        let id = kept(s, url);
        table::set(s, id, json!({"think": think.to_string()}));
        let done = acts::hand(app, &memo(s, id), &json!({"line": line})).unwrap();
        s.job(int(&done["jobs"][0])).unwrap().s("raw").to_string()
    };
    let own = raw("https://promised.example/a", "");
    for word in ["핵심 내용: 두 색으로 표지를", "알아 둔 것: 지금은: 색이 여섯이에요", "보고 싶은 것: 두 색 표지를"] {
        assert!(own.contains(word), "{own}");
    }
    assert!(!own.contains("이 프로젝트의 폴더"), "폴더를 모르면 적지 않는다: {own}");
    let other = raw("https://promised.example/b", "글꼴만 바꿔 보기");
    assert!(other.contains("핵심 내용") && !other.contains("보고 싶은 것"), "다른 일을 시켰으면 권한 일의 결과를 바라지 않는다: {other}");
}

#[test]
fn the_chosen_number_is_the_one_on_the_screen() {
    let (app, s) = (app(), &app().store);
    let id = kept(s, "https://order.example/a");
    let offers = json!([{"program": "소식지", "idea": "표지 색 바꾸기"}, {"program": "여행", "idea": "지도에 넣기"}]);
    table::set(s, id, json!({"think": json!({"step": "표지 색 바꾸기."}).to_string(), "proposals": offers.to_string()}));
    let shown = card::public(s, &memo(s, id), true)["proposals"].clone();
    assert_eq!((shown.as_array().unwrap().len(), &shown[0]["idea"]), (1, &json!("지도에 넣기")), "'해 본다면'과 같은 말은 또 보이지 않는다");
    let done = acts::hand(app, &memo(s, id), &json!({"proposal_index": 0})).unwrap();
    let job = s.job(int(&done["jobs"][0])).unwrap();
    assert!(job.s("raw").starts_with("여행에 적용: 지도에 넣기"), "{}", job.s("raw"));
}

#[test]
fn a_step_can_be_told_later_and_called_off() {
    let (app, s) = (app(), &app().store);
    let id = kept(s, "꽃집에 들러 보기");
    let done = acts::apply(app, id, &json!({"to": "remind"})).unwrap();
    let r = done["item"]["remind"].clone();
    assert_eq!((done["to"].clone(), done["item"]["state"].clone()), (json!("remind"), json!("kept")));
    assert_eq!((r["line"].clone(), r["day"].clone()), (json!("꽃집에 들러 보기"), json!(day(now() + 86400.0))));
    assert!(crate::schedule::waits(s, int(&r["sched"])));
    assert_eq!(acts::apply(app, id, &json!({"to": "remind"})).unwrap_err().code, 400, "두 번 눌러도 알림은 하나");
    let moved = acts::apply(app, id, &json!({"to": "remind", "when": "다음 주 월요일 아침 8시"})).unwrap()["item"]["remind"].clone();
    assert!(!crate::schedule::waits(s, int(&r["sched"])) && crate::schedule::waits(s, int(&moved["sched"])), "때를 다시 고르면 옮겨진다");
    assert_eq!(acts::apply(app, id, &json!({"to": "remind", "when": "아무 때나"})).unwrap_err().code, 400);
    let r = memo(s, id).json("remind");
    assert!(r["sched"] == moved["sched"] && crate::schedule::waits(s, int(&r["sched"])), "못 옮기면 걸어 둔 것이 그대로 남는다");
    let off = remind::clear(app, id).unwrap();
    assert!(off["item"]["remind"].is_null() && !crate::schedule::waits(s, int(&r["sched"])));
    assert_eq!(remind::clear(app, id).unwrap_err().code, 400);
    for at in ["아무 때나", "2020-01-01"] {
        let no = acts::apply(app, id, &json!({"to": "remind", "when": at})).unwrap_err();
        assert!(no.code == 400 && no.msg.starts_with("언제 알릴지"), "{at}: {}", no.msg);
    }
    let later = day(now() + 5.0 * 86400.0);
    let done = acts::apply(app, id, &json!({"to": "remind", "when": format!("{later} 09:00")})).unwrap();
    assert_eq!(done["item"]["remind"]["day"], later.as_str());
    assert!(st(&done["say"]).contains("오전 9시에 알려 드릴게요."), "{}", done["say"]);
    let sched = int(&memo(s, id).json("remind")["sched"]);
    bin::delete(app, id).unwrap();
    assert!(!crate::schedule::waits(s, sched), "메모를 지우면 알림도 거둔다");
}

#[test]
fn a_memo_is_folded_and_comes_back() {
    let (app, s) = (app(), &app().store);
    let id = kept(s, "메모: 접었다 펴는 메모");
    assert_eq!(acts::fold(app, id, true).unwrap()["item"]["state"], "folded");
    assert_eq!(acts::fold(app, id, false).unwrap()["item"]["state"], "kept");
    let log: Vec<String> = memo(s, id).json("log").as_array().unwrap().iter().map(|l| st(&l["text"]).to_string()).collect();
    assert_eq!(log, ["저장했어요.", "보관하셨어요.", "다시 저장했어요."]);
}

#[test]
fn a_deleted_memo_comes_back_with_its_words() {
    let (app, s) = (app(), &app().store);
    let id = kept(s, "지웠다가 되살릴 메모");
    acts::note(app, id, "한마디 더", &[]).unwrap();
    bin::delete(app, id).unwrap();
    assert!(table::row(s, id).is_none());
    let back = bin::undelete(app, id).unwrap();
    assert_eq!((back["id"].clone(), back["item"]["talk"][0]["me"].clone()), (json!(id), json!("한마디 더")));
    assert_eq!(bin::undelete(app, id).unwrap_err().code, 404);
}

// ---------------------------------------------------------------- 꺼내 묻기
/// 지금 꺼낼 만한 메모와, 요즘 움직인 스레드가 있는 프로젝트.
fn ripe(s: &Store, project: &str) -> i64 {
    let id = kept(s, &format!("https://ripe.example/{project}"));
    s.x("INSERT OR IGNORE INTO projects(name,state,created) VALUES(?,'on',?)", (project, now()));
    threads::open(s, Some(project), "하던 일");
    let think = json!({"read": "full", "project": project, "small": true, "safe": true, "step": "색 견본 만들기", "ask": "색 견본을 만들어 볼까요?", "act": "만들기", "fit": 90});
    table::set(s, id, json!({"think": think.to_string(), "ponder_n": 1, "created": now() - 4.0 * 3600.0}));
    id
}

#[test]
fn a_ripe_memo_is_asked_about_in_its_project() {
    let s = store();
    let id = ripe(&s, "봄 소식지");
    assert_eq!(ask::pick(&s).map(|(m, why)| (m.i("id"), why)), Some((id, "관련 스레드에 최근 활동이 있어요".into())));
    table::set(&s, id, json!({"later_at": now(), "later_sig": "{}"}));
    assert!(ask::pick(&s).is_none(), "나중에를 고르면 사정이 바뀔 때까지 묻지 않는다");
}

#[test]
fn a_memo_that_is_big_or_risky_is_never_brought_up() {
    let s = store();
    let id = ripe(&s, "가을 소식지");
    let with = |k: &str, v: Value| {
        let mut t = memo(&s, id).json("think");
        t[k] = v;
        t.to_string()
    };
    for (k, v) in [("small", json!(false)), ("needs", json!(["money"])), ("fit", json!(40)), ("step", json!("전체 메일로 보내기")), ("project", json!(""))]
    {
        let was = memo(&s, id).s("think").to_string();
        table::set(&s, id, json!({"think": with(k, v.clone())}));
        assert!(ask::pick(&s).is_none(), "{k}: {v}");
        table::set(&s, id, json!({"think": was}));
    }
    assert!(ask::pick(&s).is_some());
    table::set(&s, id, json!({"created": now()}));
    assert!(ask::pick(&s).is_none(), "담자마자 묻지 않는다");
}

#[test]
fn asking_opens_a_thread_and_later_closes_it() {
    let (app, s) = (app(), &app().store);
    let id = ripe(s, "여름 소식지");
    let (m, why) = (memo(s, id), "날짜가 가까워요");
    let thread = ask::surface(app, &m, why);
    let card = need(s, thread).unwrap();
    assert_eq!((card["text"].clone(), card["sub"].clone(), card["acts"][0]["label"].clone()), (json!("색 견본을 만들어 볼까요?"), json!(why), json!("만들기")));
    let turn = |s: &Store| threads::inbox::brief(s).me.into_iter().find(|t| t["id"] == thread);
    assert_eq!(turn(s).unwrap()["need"]["memo"], id, "내 차례에 보인다");
    assert_eq!(ask::calm(s), Some("이미 확인을 요청한 메모가 있어요"));
    acts::later(app, id).unwrap();
    assert_eq!(State::of(&memo(s, id)), State::Kept);
    assert_eq!(s.one("SELECT state FROM threads WHERE id=?", [thread]).unwrap().s("state"), "hidden");
    assert!(turn(s).is_none() && need(s, thread).is_none());
}

#[test]
fn a_question_written_on_the_share_sheet_wants_an_answer() {
    for why in ["우리 가게에도 이거 가능한가", "이거 뭐가 좋은지 알려줘", "왜 유명한지 궁금", "우리도 쓸 수 있을까?"] {
        assert!(asks(why), "{why}");
    }
    for why in ["나중에 읽기", "디자인 참고", "선물 후보", ""] {
        assert!(!asks(why), "{why}");
    }
}

/// 아이폰·Mac·웹이 공통으로 받는 대화 차례를 검사한다.
fn memo_thread(app: &A, thread: i64) -> Vec<Value> {
    use crate::http::{self, Peer, Reply, Rq};
    let mut rq = Rq::new("GET", &format!("/threads/{thread}?steps=3&cards=3"), Default::default(), Default::default(), Peer::Phone("시험".into()));
    rq.headers.insert("host", "127.0.0.1".parse().unwrap());
    let Reply::Json(d) = http::handle(app, rq) else { panic!("메모 스레드를 읽지 못했다") };
    d["items"].as_array().unwrap().clone()
}

#[test]
fn a_surfaced_memo_replies_once_before_work_and_keeps_the_reply() {
    let app = app();
    let s = &app.store;
    let id = ripe(s, "한 줄 먼저");
    let thread = ask::surface(app, &memo(s, id), "먼저 확인");
    let m = memo(s, id);
    let ask = json!({"line":"색 견본 만들기"});
    let sent = acts::hand(app, &m, &ask).unwrap();
    let job = int(&sent["jobs"][0]);
    let reply = int(&memo(s, id).json("applied")["reply"]);
    let at = s.one("SELECT at FROM talk WHERE id=?", [reply]).unwrap().f("at");
    assert!(at <= s.job(job).unwrap().f("created"));
    assert_eq!(acts::hand(app, &m, &ask).unwrap_err().code, 400);
    let check = |kind: &str| {
        let items = memo_thread(app, thread);
        let i = items.iter().position(|v| v["who"] == "me").unwrap();
        assert_eq!(items.iter().filter(|v| v["text"] == acts::ACCEPTED).count(), 1);
        assert_eq!(items[i + 1]["id"], reply, "{items:#?}");
        assert_eq!(items.get(i + 2).map(|v| st(&v["kind"])), Some(kind), "{} → {kind}: {items:#?}", s.job(job).unwrap().s("status"));
        assert_eq!(items[i + 2]["job"], job);
    };
    check("step");
    // 이전 판은 작업 뒤에 답을 붙였다. 옛 기록의 연결 정보만으로도 같은 순서로 보인다.
    let late = now() + 0.1;
    s.x("UPDATE talk SET at=? WHERE id=?", (late, reply));
    s.x("UPDATE thread_items SET at=? WHERE kind='talk' AND ref=?", (late, reply));
    table::set(s, id, json!({"applied": json!({"jobs":[job]}).to_string()}));
    check("step");
    s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'색 견본',?,'색 견본을 그렸어요.')", (job, late + 1.0));
    s.x("UPDATE jobs SET status='done',summary='색 견본을 그렸어요.',finished=? WHERE id=?", (late + 1.0, job));
    check("result");
    assert_eq!(s.one("SELECT at FROM talk WHERE id=?", [reply]).unwrap().f("at"), late);
    // 글이 같아도 이 메모의 대답이 아닌 다른 말은 옮기지 않는다.
    let other = s.add_talk("hub", acts::ACCEPTED, true, json!({}));
    s.x("UPDATE talk SET at=? WHERE id=?", (late + 2.0, other));
    threads::attach(s, "talk", other, thread);
    assert_eq!(memo_thread(app, thread).last().unwrap()["id"], other);
}

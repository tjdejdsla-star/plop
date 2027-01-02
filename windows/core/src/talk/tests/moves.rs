//! 이미 보낸 말을 멈추고, 거두고, 옮기는 것과 새 스레드에서 한 말.
use super::*;
use crate::http::{self, Peer, Reply, Rq};
use crate::testing::without_english;

fn call(path: &str, body: Value) -> (u16, Value) {
    let mut heads = axum::http::HeaderMap::new();
    heads.insert("host", "127.0.0.1".parse().unwrap());
    heads.insert("content-type", "application/json".parse().unwrap());
    match http::handle(app(), Rq::new("POST", path, heads, body.to_string().into(), Peer::Phone("시험".into()))) {
        Reply::Json(v) => (200, v),
        Reply::Code(code, v) => (code, v),
        _ => (0, Value::Null),
    }
}

fn slow() -> Seat {
    seat(ai("slow", |_, on, stop| {
        on(Event::Delta("옛날 옛적에".into()));
        let end = Instant::now() + Duration::from_secs(5);
        while !stop.is() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        Outcome::failed(Fail::Stopped, "")
    }))
}

fn gone(id: i64) -> bool {
    app().store.one("SELECT id FROM talk WHERE id=?", [id]).is_none()
}

/// 답하는 사이에 path 를 부른다.
fn while_answering(t: &Turn, path: &str, body: Value) -> (u16, Value) {
    let (reply, path) = (t.reply, path.to_string());
    let caller = std::thread::spawn(move || {
        app().store.wait_for(5.0, || Some(line(reply)).filter(|r| !r.s("text").is_empty()));
        call(&path, body)
    });
    reply::answer(app(), t, vec![slow()]);
    caller.join().unwrap()
}

#[test]
fn stopping_keeps_what_was_written_and_is_not_a_failure() {
    let t = asked("멈출 이야기 해 줘");
    let got = while_answering(&t, &format!("/talk/{}/stop", t.me), json!({}));
    assert_eq!(got, (200, json!({"ok": true, "stopped": [t.reply]})));
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.b("done"), r.b("failed")), ("옛날 옛적에\n\n멈췄어요.", true, false));
    assert_eq!(call(&format!("/talk/{}/stop", t.reply), json!({})).0, 409, "이미 끝난 답");
}

#[test]
fn an_answer_that_has_not_started_never_starts() {
    let t = asked("줄에서 기다리는 질문");
    assert_eq!(call(&format!("/talk/{}/stop", t.reply), json!({})).0, 200);
    assert_eq!((line(t.reply).s("text"), route_line::moved(app(), t.reply)), ("멈췄어요.", true));
    reply::answer(app(), &t, vec![says("one", "늦은 답이에요.")]);
    assert_eq!(line(t.reply).s("text"), "멈췄어요.", "뒤늦게 온 답은 버린다");
}

#[test]
fn a_line_can_be_taken_back_with_its_words() {
    let s = &app().store;
    let t = asked("잘못 보낸 말");
    [t.me, t.reply].iter().for_each(|id| threads::attach(s, "talk", *id, t.here["thread"].as_i64().unwrap()));
    let got = while_answering(&t, "/capture/undo", json!({"id": t.me}));
    assert_eq!((got.0, &got.1["text"]), (200, &json!("잘못 보낸 말")));
    let thread = t.here["thread"].as_i64().unwrap();
    assert!(gone(t.me) && gone(t.reply));
    assert_eq!(s.n("SELECT COUNT(*) FROM threads WHERE id=?", [thread]), 0, "이 말로 생긴 스레드도 사라진다");
}

#[test]
fn a_job_that_has_not_started_is_taken_back_too() {
    let s = &app().store;
    let t = asked("표지 새로 만들어 줘요");
    reply::answer(app(), &t, vec![says("one", "[일로 넘김]")]);
    let job = jobs_of(&t)[0].i("id");
    s.update_job(job, json!({"status": "running"}));
    let undo = || call("/capture/undo", json!({"id": t.reply}));
    assert_eq!(undo().0, 409, "이미 시작한 일은 말로 거두지 않는다");
    s.update_job(job, json!({"status": "queued"}));
    assert_eq!(undo().0, 200);
    assert_eq!((s.job(job).unwrap().s("status"), gone(t.me)), ("canceled", true));
    assert_eq!(undo().0, 404);
}

#[test]
fn a_line_moves_to_another_thread_with_its_answer_and_job() {
    let s = &app().store;
    let (t, other) = (asked("차림표 표로 만들어 줘요"), threads::open(s, None, "다른 스레드"));
    reply::answer(app(), &t, vec![says("one", "좋아요.\n[일로 넘김] 차림표 만들기")]);
    let job = jobs_of(&t)[0].i("id");
    let lines = |id: i64| [("talk", t.me), ("talk", t.reply), ("job", job)].map(|(k, i)| threads::of(s, k, i) == Some(id));
    let go = |body: Value| call(&format!("/talk/{}/move", t.me), body);
    assert_eq!(go(json!({"thread": other})).0, 200);
    assert_eq!(lines(other), [true; 3]);
    assert_eq!((go(json!({"thread": other})).0, go(json!({"thread": 999_999})).0, go(json!({})).0), (409, 404, 400));
    let new = go(json!({"new": true})).1["thread"].as_i64().unwrap();
    assert_eq!(lines(new), [true; 3]);
    assert_eq!(s.one("SELECT title FROM threads WHERE id=?", [new]).unwrap().s("title"), "차림표 표로 만들어 줘요");
}

#[test]
fn an_answer_without_a_name_belongs_to_the_line_before_it() {
    let s = &app().store;
    let say = |role: &str, extra: Value| s.ins("INSERT INTO talk(role,text,done,at,extra) VALUES(?,'예전 말',1,?,?)", (role, now(), extra.to_string()));
    let (me, old) = (say("me", json!({})), say("hub", json!({})));
    let news = say("hub", json!({"note": true}));
    let next = say("me", json!({}));
    let answer = say("hub", json!({"reply_to": next}));
    assert_eq!(call(&format!("/talk/{news}/move"), json!({"new": true})).0, 409, "있었던 일을 알리는 줄");
    let new = call(&format!("/talk/{old}/move"), json!({"new": true})).1["thread"].as_i64();
    assert_eq!([me, old, news, next, answer].map(|id| new.is_some() && threads::of(s, "talk", id) == new), [true, true, false, false, false]);
}

#[test]
fn a_repeat_in_another_folder_is_not_folded_into_the_first_job() {
    let p = crate::testing::Plop::new();
    let s = &p.app.store;
    let add = |status: &str| {
        s.add_job(crate::store::NewJob { raw: "안내.md 고치기".into(), title: "안내문".into(), status: status.into(), ..Default::default() })
    };
    let (old, new) = (add("running"), add("planning"));
    let folder = |id: i64, dir: &str| s.set(&format!("folder:job:{id}"), json!({"path":crate::conf::work_dir().join(dir),"auto":"path"}));
    folder(old, "봄");
    folder(new, "가을");
    let same = amend::Amend { old, new, text: "안내.md 고치기".into(), same: true, correct: false, redo: false };
    amend::apply(&p.app, &same);
    assert_eq!(s.job(old).unwrap().s("status"), "running");
    assert_eq!(s.job(new).unwrap().s("status"), "planning");
    folder(new, "봄");
    amend::apply(&p.app, &same);
    assert_eq!(s.job(new).unwrap().s("status"), "canceled");
}

#[test]
fn words_that_change_a_job_are_answered_once() {
    let s = &app().store;
    let thread = threads::open(s, None, "소개 글");
    let job = |text: &str, status: &str| {
        let id = s.add_job(crate::store::NewJob { raw: text.into(), title: text.into(), status: status.into(), ..Default::default() });
        threads::attach(s, "job", id, thread);
        id
    };
    let (old, new) = (job("소개 글 써 줘", "queued"), job("두 줄로 줄여 줘", "planning"));
    let extra = json!({"then": {"jobs": [{"id": new, "title": "줄이기"}]}}).to_string();
    let said = s.ins("INSERT INTO talk(role,text,done,at,extra) VALUES('hub','두 줄로 줄일게요.',1,?,?)", (now(), extra));
    threads::attach(s, "talk", said, thread);
    let lines = || s.n("SELECT COUNT(*) FROM thread_items WHERE kind='talk' AND thread=?", [thread]);
    let before = lines();
    amend::apply(app(), &amend::Amend { old, new, text: "두 줄로 줄여 줘".into(), same: false, correct: false, redo: false });
    let extra = line(said).json("extra");
    assert_eq!((&extra["amends"], &extra["then"]["jobs"], lines()), (&json!(old), &json!([]), before), "이미 답했으니 덧붙여 말하지 않는다");
    assert!(s.job(old).unwrap().s("body").contains("두 줄로 줄여 줘") && s.job(new).unwrap().s("status") == "canceled");
}

/// 스레드 화면에 온 차례: 내 말은 그 글, 진행 줄과 결과는 종류와 일 번호.
fn order(thread: i64) -> Vec<String> {
    let mut rq = Rq::new("GET", &format!("/threads/{thread}?steps=3&cards=3"), Default::default(), Default::default(), Peer::Phone("시험".into()));
    rq.headers.insert("host", "127.0.0.1".parse().unwrap());
    let Reply::Json(d) = http::handle(app(), rq) else { panic!("스레드를 읽지 못했다") };
    let one = |it: &Value| match st(&it["kind"]) {
        "talk" if it["who"] == "me" => Some(st(&it["text"]).to_string()),
        k @ ("step" | "result") => Some(format!("{k} {} {}", it["job"], it["round"])),
        _ => None,
    };
    d["items"].as_array().unwrap().iter().filter_map(one).collect()
}

#[test]
fn a_job_shows_under_the_last_words_that_changed_it() {
    let s = &app().store;
    let thread = threads::open(s, None, "앱 설치");
    let me = |text: &str| threads::attach(s, "talk", s.add_talk("me", text, true, json!({})), thread);
    let job = |text: &str, status: &str| {
        let id = s.add_job(crate::store::NewJob { raw: text.into(), title: text.into(), status: status.into(), ..Default::default() });
        threads::attach(s, "job", id, thread);
        id
    };
    let pass = || std::thread::sleep(Duration::from_millis(20));
    let change = |old: i64, text: &str| {
        pass();
        me(text);
        let new = job(text, "planning");
        amend::apply(app(), &amend::Amend { old, new, text: text.into(), same: false, correct: false, redo: false });
        pass();
    };
    let finish = |id: i64, sum: &str| {
        s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'설치',?,?)", (id, now(), sum));
        s.update_job(id, json!({"status": "done", "finished": now(), "summary": sum}));
        pass();
    };
    me("앱 설치하기");
    let id = job("앱 설치하기", "queued");
    let [step, first, second] =
        ["step", "result", "result"].iter().zip([1, 1, 2]).map(|(k, r)| format!("{k} {id} {r}")).collect::<Vec<_>>().try_into().unwrap();
    change(id, "글꼴도 깔아 줘");
    assert_eq!(order(thread), ["앱 설치하기", "글꼴도 깔아 줘", &step]);
    change(id, "영어 글꼴은 빼 줘");
    assert_eq!(order(thread), ["앱 설치하기", "글꼴도 깔아 줘", "영어 글꼴은 빼 줘", &step], "여러 번 고치면 마지막 말 아래");
    finish(id, "글꼴까지 깔았어요");
    let done = ["앱 설치하기", "글꼴도 깔아 줘", "영어 글꼴은 빼 줘", &first];
    assert_eq!(order(thread), done);
    change(id, "바로 가기도 만들어 줘");
    let again = |last: &str| [&done[..], &["바로 가기도 만들어 줘", last]].concat().iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(order(thread), again(&format!("step {id} 2")), "앞 결과는 제자리에 남고 새로 하는 것만 새 말 아래로");
    finish(id, "바로 가기를 만들었어요");
    assert_eq!(order(thread), again(&second));
    // 표시 없이 글로만 남은 옛 스레드도 같다
    s.x(
        "UPDATE talk SET extra=NULL WHERE text LIKE '%앞 일을 고쳐서 진행해요.' AND id IN (SELECT ref FROM thread_items WHERE kind='talk' AND thread=?)",
        [thread],
    );
    assert_eq!(order(thread), again(&second));
}

#[test]
fn a_question_from_the_new_thread_screen_becomes_a_thread() {
    let s = &app().store;
    let (code, out) = call("/capture", json!({"text": "고래는 어디에서 자?", "mode": "ask", "new": true}));
    let thread = out["thread"].as_i64().unwrap();
    assert_eq!((code, threads::of(s, "talk", int(&out["talk"]["id"]))), (200, Some(thread)));
    assert_eq!(s.one("SELECT title FROM threads WHERE id=?", [thread]).unwrap().s("title"), "고래는 어디에서 자?");
    // 확인할 것으로 간 말도 어디로 갔는지가 그 스레드의 답으로 남는다
    let out = call("/capture", json!({"text": "할 일: 우유 사기", "new": true})).1;
    assert_eq!((&out["route"]["to"], threads::of(s, "talk", int(&out["talk"]["reply_id"]))), (&json!("pending"), out["thread"].as_i64()));
}

#[test]
fn what_is_said_has_english() {
    let says = [
        "그 말을 찾지 못했어요.",
        "내가 한 말에서 나온 것이 아니에요.",
        "이미 답했어요.",
        "거둘 말의 번호(id)를 주세요.",
        "이미 시작한 일이라 말을 거둘 수 없어요. 그 일에서 멈춰 주세요.",
        "답이 끝나면 옮길 수 있어요.",
        "그 스레드가 없어요.",
        "옮길 스레드(thread)나 new 를 주세요.",
        "이미 그 스레드에 있어요.",
        "멈췄어요.",
    ];
    assert_eq!(without_english(says), [""; 0]);
}

/// 이 스레드에 남긴 "다른 스레드로 갔다"는 안내들.
fn notes(thread: &Value) -> Vec<String> {
    let sql = "SELECT a.text FROM thread_items i JOIN talk a ON a.id=i.ref WHERE i.kind='talk' AND i.thread=? AND a.extra LIKE '%relocated%' ORDER BY a.id";
    app().store.q(sql, [thread.as_i64()]).iter().map(|r| r.s("text").to_string()).collect()
}

fn title_of(thread: &Value) -> String {
    app().store.one("SELECT title FROM threads WHERE id=?", [thread.as_i64()]).unwrap().s("title").into()
}

#[test]
fn work_that_builds_on_another_threads_job_waits_there() {
    let s = &app().store;
    let one = planned_as(&asked("가게 주문 쪽 만들어 줘요"), "hub", json!([{"title": "주문 쪽 만들기"}]))[0].i("id");
    let a = threads::of(s, "job", one).unwrap();
    s.update_job_quiet(one, json!({"status": "running"}));
    let b = asked("주문 쪽 다 되면 안내문 쓰고, 여름 노래 목록도 뽑아 줘요");
    let items = json!([{"title": "안내문 쓰기", "after": one, "line_title": "안내문"}, {"title": "노래 목록 뽑기", "line_title": "노래"}]);
    let [two, three] = <[Row; 2]>::try_from(planned_as(&b, "hub", items)).ok().unwrap();
    assert_eq!((two.s("after"), threads::of(s, "job", two.i("id"))), (one.to_string().as_str(), Some(a)));
    assert_eq!(s.get(&format!("carry:{}", two.i("id")))["job"], one, "앞 결과를 이어받는다");
    assert_eq!((three.s("after"), threads::of(s, "job", three.i("id"))), ("", b.here["thread"].as_i64()));
    assert_ne!(title_of(&json!(a)), "안내문", "앞 일의 스레드 이름은 그대로다");
    let told = notes(&b.here["thread"]);
    assert!(told[0].ends_with("에서 앞 일이 끝나면 시작해요."), "{told:?}");
    assert_eq!(without_english(["이 부탁은 'menu'에서 앞 일이 끝나면 시작해요."]), [""; 0]);
}

#[test]
fn work_sent_elsewhere_still_tells_where_it_waits() {
    let s = &app().store;
    let one = planned_as(&asked("빵 차림표 만들어 줘요"), "hub", json!([{"title": "차림표 만들기"}]))[0].i("id");
    let b = asked("차림표 다 되면 빵 설명도 붙여 줘요");
    let far = Turn { text: "차림표 다 되면 빵 설명을 붙인다".into(), here: split::away(&b), ..Default::default() };
    let two = planned_as(&far, "hub", json!([{"title": "빵 설명 붙이기", "after": one}]))[0].i("id");
    assert_eq!(threads::of(s, "job", two), threads::of(s, "job", one));
    let told = notes(&b.here["thread"]);
    assert!(told.first().expect("맡긴 스레드에 안내가 없다").ends_with("에서 앞 일이 끝나면 시작해요."), "{told:?}");
}

#[test]
fn the_first_words_of_a_thread_have_nothing_to_be_apart_from() {
    let s = &app().store;
    for (text, new, stays) in [("동아리 규칙을 정해 줘요", json!("opened"), true), ("동아리 이름을 정해 줘요", Value::Null, false)] {
        let mut t = asked(text);
        t.here["new"] = new;
        reply::answer(app(), &t, vec![says("one", "[일로 넘김] [따로] 동아리 일 정하기")]);
        assert_eq!(threads::of(s, "job", jobs_of(&t)[0].i("id")) == t.here["thread"].as_i64(), stays, "{text}");
    }
}

#[test]
fn work_that_ends_while_the_next_is_planned_is_still_followed_there() {
    let s = &app().store;
    let one = planned_as(&asked("꽃집 쪽 만들어 줘요"), "hub", json!([{"title": "꽃집 쪽 만들기"}]))[0].i("id");
    s.update_job_quiet(one, json!({"status": "running"}));
    let b = asked("꽃집 쪽 다 되면 꽃말 글도 써 줘요");
    let from = tasks::From { text: b.text.clone(), src: "hub", want: None, here: &b.here, handed: false };
    let new = tasks::add(app(), &from, std::slice::from_ref(&b.text));
    let planner = ai("planner", move |_, _, _| {
        app().store.update_job_quiet(one, json!({"status": "done", "finished": now() + 1.0}));
        Outcome { data: Some(json!({"items": [{"title": "꽃말 글 쓰기", "after": one}]})), ..Default::default() }
    });
    plan::run(app(), new.entry, vec![(planner, String::new())]);
    plan::line_up(app(), new.entry, &b.here);
    let two = jobs_of(&b)[0].i("id");
    assert_eq!(threads::of(s, "job", two), threads::of(s, "job", one));
    assert_eq!(s.get(&format!("carry:{two}"))["job"], one, "앞 결과를 이어받는다");
    assert_eq!(s.job(two).unwrap().s("status"), "queued", "기다릴 것 없이 줄에 선다");
    let told = notes(&b.here["thread"]);
    assert!(told[0].ends_with("에 이어지는 일이라 그 스레드로 옮겼어요."), "이미 끝난 일을 기다린다고 하지 않는다: {told:?}");
}

#[test]
fn work_on_the_same_place_waits_in_its_own_thread() {
    let s = &app().store;
    let one = planned_as(&asked("서점 첫 화면 단추 색 바꿔 줘요"), "hub", json!([{"title": "단추 색 바꾸기"}]))[0].i("id");
    s.update_job_quiet(one, json!({"status": "running"}));
    let b = asked("서점 첫 화면 단추가 두 번 눌려요, 그리고 겨울 노래도 뽑아 줘요");
    let items = json!([{"title": "단추 두 번 눌림 고치기", "overlaps": [one]}, {"title": "겨울 노래 뽑기", "overlaps": []}]);
    let [two, three] = <[Row; 2]>::try_from(planned_as(&b, "hub", items)).ok().unwrap();
    let ready = |id: i64| crate::work::missions::after_done(app(), &s.job(id).unwrap());
    assert_eq!((threads::of(s, "job", two.i("id")), ready(two.i("id"))), (b.here["thread"].as_i64(), false), "제 스레드에서 기다린다");
    assert!(ready(three.i("id")), "관계없는 일은 기다리지 않는다");
    s.update_job_quiet(one, json!({"status": "done", "finished": now()}));
    assert!(ready(two.i("id")));
}

#[test]
fn related_work_splits_in_the_new_thread_and_only_its_last_part_waits() {
    let s = &app().store;
    let first = planned_as(&asked("서점 단추 모양을 고쳐 줘요"), "hub", json!([{"title":"단추 모양 고치기"}]))[0].i("id");
    s.update_job_quiet(first, json!({"status":"running"}));
    let b = asked("같은 단추의 중복 클릭을 고쳐 줘요");
    let plan = json!([{"title":"중복 클릭 고치기","overlaps":[first],"checks":["단추가 한 번만 동작해요"],
        "parallel":{"theirs":"단추 모양", "mine":"중복 클릭 재현과 처리", "check":"새 모양으로 한 번만 눌리는지 확인"}}]);
    let lead = planned_as(&b, "hub", plan).remove(0);
    assert_eq!(threads::of(s, "job", lead.i("id")), b.here["thread"].as_i64());
    let parts = s.children(lead.i("id"));
    assert_eq!(parts.len(), 2);
    assert!(crate::work::missions::after_done(app(), &parts[0]));
    assert!(crate::kin::joint::wait(app(), &parts[0]).is_none());
    assert!(crate::kin::joint::wait(app(), &parts[1]).is_some());
    let own = crate::work::trial::job_note(s, &parts[0]);
    assert!(own.contains("중복 클릭 재현과 처리") && !own.contains("단추가 한 번만 동작해요"), "{own}");
    let final_check = crate::work::trial::job_note(s, &parts[1]);
    assert!(final_check.contains("단추가 한 번만 동작해요") && final_check.contains("새 모양으로 한 번만 눌리는지 확인"), "{final_check}");
    assert_eq!(crate::work::missions::before(&parts[1]), [parts[0].i("id")]);
    assert!(parts[1].s("body").contains("새 모양으로 한 번만 눌리는지 확인"));
    s.update_job_quiet(first, json!({"status":"done","finished":now()}));
    assert!(crate::kin::joint::wait(app(), &parts[1]).is_none());
}

#[test]
fn finished_or_unknown_work_is_not_waited_for() {
    let s = &app().store;
    let one = planned_as(&asked("봄 초대장 만들어 줘요"), "hub", json!([{"title": "초대장 만들기"}]))[0].i("id");
    s.update_job_quiet(one, json!({"status": "done", "finished": now()}));
    for (text, after) in [("초대장 봉투도 만들어 줘요", json!(one)), ("초대장 답장도 만들어 줘요", json!(999_999))] {
        let b = asked(text);
        let two = planned_as(&b, "hub", json!([{"title": "이어 만들기", "after": after}])).remove(0);
        assert_eq!((two.s("after"), threads::of(s, "job", two.i("id"))), ("", b.here["thread"].as_i64()));
    }
}

#[test]
fn a_big_job_does_not_send_its_missions_ahead() {
    let s = &app().store;
    let one = planned_as(&asked("책 소개 쪽 만들어 줘요"), "hub", json!([{"title": "소개 쪽 만들기"}]))[0].i("id");
    let items = json!([{"title": "홍보 묶음 만들기", "after": one, "size": "heavy", "missions": [{"title": "글 쓰기"}, {"title": "모으기", "after": [1]}]}]);
    let big = planned_as(&asked("소개 쪽 다 되면 홍보 묶음도 만들어 줘요"), "hub", items).remove(0);
    let kid = s.one("SELECT * FROM jobs WHERE parent=? ORDER BY id", [big.i("id")]).unwrap();
    assert_eq!((big.s("kind"), big.s("status")), ("project", "queued"));
    assert!(!crate::work::missions::after_done(app(), &kid));
    s.update_job_quiet(one, json!({"status": "done", "finished": now()}));
    assert!(crate::work::missions::after_done(app(), &kid));
}

#[test]
fn what_has_nothing_to_wait_for_stays_where_it_was_asked() {
    let s = &app().store;
    let one = planned_as(&asked("찻집 누리집 첫 쪽 만들어 줘요"), "hub", json!([{"title": "찻집 누리집 첫 쪽"}]))[0].i("id");
    let stay = json!({"title": "가을 노래 뽑기", "line_title": "가을 노래"});
    for (n, items) in
        [json!([{"title": "찻집 소개 쓰기", "after": one}, stay]), json!([stay, {"title": "찻집 소개 쓰기", "after": one}])].into_iter().enumerate()
    {
        let b = asked(&format!("찻집 누리집 첫 쪽 다 되면 소개 쓰고 노래도 {n}번 뽑아 줘요"));
        let there = &b.here["thread"];
        finished(there.as_i64().unwrap());
        // 이야기하던 것과 대상이 다른 두 가지를 함께 부탁했다
        let far = Turn { text: format!("찻집 누리집 첫 쪽에 소개 {n}, 가을 노래"), here: split::away(&b), ..Default::default() };
        let jobs = planned_as(&far, "hub", items);
        let of = |title: &str| jobs.iter().find(|j| j.s("title") == title).unwrap().i("id");
        assert_eq!(threads::of(s, "job", of("찻집 소개 쓰기")), threads::of(s, "job", one));
        assert_eq!(threads::of(s, "job", of("가을 노래 뽑기")), there.as_i64(), "{n}");
        assert_eq!(s.get(&format!("carry:{}", of("가을 노래 뽑기")))["job"], 0, "이 스레드의 앞 결과에서 잇는 일이 아니다");
        assert_eq!((title_of(there), notes(there).len()), (b.text, 1), "이름은 그대로 두고, 떠난 일만 알린다");
    }
}

#[test]
fn a_topic_guess_does_not_send_the_rest_to_a_third_thread() {
    let s = &app().store;
    let one = planned_as(&asked("전시장 배치도 그려 줘요"), "hub", json!([{"title": "전시장 배치도 그리기"}]))[0].i("id");
    s.update_job_quiet(one, json!({"status": "running"}));
    for apart in [true, false] {
        let mut b = asked(&format!("배치도 뒤에 동선도 그려 주고 산책 일정도 정리해 줘요 {apart}"));
        let there = b.here["thread"].clone();
        s.x("UPDATE threads SET project='동아리' WHERE id=?", [there.as_i64().unwrap()]);
        if apart {
            b.here = split::away(&b);
        }
        let items = json!([{"title": "동선 그리기", "after": one}, {"title": "산책 일정 정리하기", "topic": "산책"}]);
        let jobs = planned_as(&b, "hub", items);
        assert_eq!(threads::of(s, "job", jobs[0].i("id")), threads::of(s, "job", one));
        assert_eq!(threads::of(s, "job", jobs[1].i("id")), there.as_i64(), "따로 표시 {apart}");
        assert_eq!((jobs[1].s("topic"), notes(&there).len()), ("동아리", 1));
    }
}

#[test]
fn the_rest_stays_however_the_other_part_leaves() {
    let s = &app().store;
    for (thing, how) in [("도자기", "after"), ("사진", "line"), ("그림책", "amends")] {
        let one = planned_as(&asked(&format!("{thing} 전시 쪽 만들어 줘요")), "hub", json!([{"title": format!("{thing} 전시 쪽")}]))[0].i("id");
        let a = threads::of(s, "job", one).unwrap();
        let b = asked(&format!("{thing} 전시 쪽에 소개도 넣고 노래도 뽑아 줘요"));
        let [go, stay] = ["소개 쓰기", "노래 뽑기"].map(|what| format!("{thing} 전시 {what}"));
        let items = [json!({"title": go, how: if how == "line" { a } else { one }}), json!({"title": stay})];
        // 떠나는 일과 남는 일이 한 글이어도, 서로 다른 글로 나뉘어도 같다
        let parts = match how {
            "after" => vec![(b.here.clone(), vec![go.clone()]), (split::away(&b), vec![stay.clone()])],
            _ => vec![(split::away(&b), vec![go.clone(), stay.clone()])],
        };
        let add =
            |here: &Value, lines: &[String]| tasks::add(app(), &tasks::From { text: b.text.clone(), src: "hub", want: None, here, handed: true }, lines).entry;
        let plans: Vec<_> = parts.iter().map(|(here, lines)| (add(here, lines), here.clone())).collect();
        let first = go.clone();
        let planner = ai("planner", move |req, _, _| {
            let lines = req.prompt.rsplit("맡기기로 한 일]").next().unwrap();
            let mine: Vec<_> = items.iter().filter(|i| lines.contains(st(&i["title"]))).collect();
            if lines.contains(&first) {
                std::thread::sleep(Duration::from_millis(100)); // 떠날 일의 답이 늦어도 남을 일이 먼저 나가지 않는다
            }
            Outcome { data: Some(json!({"items": mine})), ..Default::default() }
        });
        plan::run_all(app(), &plans, &|| vec![(planner.clone(), String::new())]);
        let job = |title: &str| s.one("SELECT id,status FROM jobs WHERE title=?", [title]).unwrap();
        let at = |title: &str| threads::of(s, "job", job(title).i("id"));
        assert_eq!((job(&stay).s("status"), at(&stay)), ("queued", b.here["thread"].as_i64()), "{how}");
        match how {
            "amends" => assert_eq!(job(&go).s("status"), "canceled", "앞 일에 합쳤다"),
            _ => assert_eq!(at(&go), Some(a), "{how}"),
        }
    }
}

#[test]
fn work_unlike_the_thread_gets_its_own_when_no_part_has_a_place_to_go() {
    let b = asked("우산도 그리고 장화도 그려 줘요");
    let far = Turn { text: "우산 그림과 장화 그림".into(), here: split::away(&b), ..Default::default() };
    let jobs = planned_as(&far, "hub", json!([{"title": "우산 그리기"}, {"title": "장화 그리기"}]));
    let at: Vec<_> = jobs.iter().map(|j| threads::of(&app().store, "job", j.i("id"))).collect();
    assert!(at[0] != at[1] && !at.contains(&b.here["thread"].as_i64()), "{at:?}");
}

#[test]
fn work_left_unplanned_when_plop_closed_stays_in_its_thread() {
    let app = &super::own::quiet(false);
    let s = &app.store;
    let there = threads::open(s, None, "이야기하던 스레드");
    let left = |thread: Option<i64>| {
        let entry = Some(s.add_entry("나누다 꺼진 글", "hub", None));
        let id = s.add_job(crate::store::NewJob {
            entry, title: "표지".into(), raw: "표지 만들어 줘".into(), status: "planning".into(), ..Default::default()
        });
        thread.iter().for_each(|t| threads::attach(s, "job", id, *t));
        id
    };
    let (kept, apart) = (left(Some(there)), left(None));
    plan::recover(app);
    assert_eq!(threads::of(s, "job", kept), Some(there));
    assert!(threads::of(s, "job", apart).is_some_and(|t| t != there));
    assert_eq!([kept, apart].map(|id| s.job(id).unwrap().s("status") == "queued"), [true; 2]);
}

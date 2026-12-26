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
    let t = asked("줄에서 기다리는 물음");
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
    let (next, answer) = (say("me", json!({})), say("hub", json!({"reply_to": 1})));
    assert_eq!(call(&format!("/talk/{news}/move"), json!({"new": true})).0, 409, "있었던 일을 알리는 줄");
    let new = call(&format!("/talk/{old}/move"), json!({"new": true})).1["thread"].as_i64();
    assert_eq!([me, old, news, next, answer].map(|id| new.is_some() && threads::of(s, "talk", id) == new), [true, true, false, false, false]);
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
